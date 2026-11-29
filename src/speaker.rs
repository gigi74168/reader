//! Lecture en streaming : un thread synthétise les morceaux un par un pendant qu'un
//! second thread les joue. La voix démarre dès que le premier morceau est prêt.

use std::num::NonZero;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};

use crate::controller::SpeechOutput;
use crate::tts::{Audio, Engine, Voice};

/// Vrai pendant une lecture (consulté par la fenêtre de réglages via l'appli principale).
pub static SPEAKING: AtomicBool = AtomicBool::new(false);
/// Numéro de la lecture en cours, pour qu'une lecture interrompue ne remette pas
/// `SPEAKING` à faux pendant la suivante.
static SESSION: AtomicU64 = AtomicU64::new(0);

/// Une lecture en cours.
struct Session {
    cancel: Arc<AtomicBool>,
    finished: Arc<AtomicBool>,
}

/// Modèle chargé à la demande et partagé entre les lectures.
struct EngineCache {
    engine: Option<Arc<Engine>>,
    last_used: Instant,
}

pub struct Speaker {
    model_dir: Option<PathBuf>,
    cache: Arc<Mutex<EngineCache>>,
    session: Option<Session>,
}

impl Speaker {
    pub fn new(model_dir: Option<PathBuf>) -> Speaker {
        Speaker {
            model_dir,
            cache: Arc::new(Mutex::new(EngineCache { engine: None, last_used: Instant::now() })),
            session: None,
        }
    }

    /// Charge le modèle en arrière-plan pour que la première lecture soit rapide.
    pub fn preload(&self) {
        let cache = self.cache.clone();
        let dir = self.model_dir.clone();
        thread::spawn(move || {
            if let Err(e) = get_engine(&cache, dir.as_ref()) {
                log::error!("{e:#}");
            }
        });
    }

    /// Libère le modèle s'il n'a pas servi depuis `after` (économise ~150 Mo au repos).
    pub fn unload_if_idle(&self, after: Duration) {
        if self.is_speaking() {
            return;
        }
        let mut cache = self.cache.lock().unwrap();
        if cache.engine.is_some() && cache.last_used.elapsed() >= after {
            cache.engine = None;
            log::info!("Modèle vocal libéré de la mémoire (inactivité)");
        }
    }

    /// Arrête la lecture et attend la fin de la synthèse en cours, pour quitter proprement
    /// (onnxruntime n'aime pas être détruit au milieu d'un calcul).
    pub fn shutdown(&mut self) {
        self.stop();
        let engine = self.cache.lock().unwrap().engine.clone();
        if let Some(engine) = engine {
            std::thread::sleep(Duration::from_millis(20)); // laisse le thread prendre en compte l'annulation
            engine.wait_idle();
        }
    }

    /// Synthétise tout le texte d'un coup, sans carte son (pour `--speak-test` et les tests).
    pub fn synth_all(&self, chunks: &[String], voice: Voice) -> Result<Audio> {
        let engine = get_engine(&self.cache, self.model_dir.as_ref())?;
        let mut all = Audio { samples: Vec::new(), sample_rate: 0 };
        for chunk in chunks {
            let audio = engine.synth(chunk, voice)?;
            all.sample_rate = audio.sample_rate;
            all.samples.extend_from_slice(&audio.samples);
        }
        Ok(all)
    }
}

fn get_engine(cache: &Mutex<EngineCache>, dir: Option<&PathBuf>) -> Result<Arc<Engine>> {
    let mut c = cache.lock().unwrap();
    c.last_used = Instant::now();
    if let Some(e) = &c.engine {
        return Ok(e.clone());
    }
    let dir = dir.ok_or_else(|| anyhow!("modèle vocal introuvable (dossier voices/ absent)"))?;
    let t = Instant::now();
    let engine = Arc::new(Engine::load(dir)?);
    log::info!("Modèle vocal chargé en {:?}", t.elapsed());
    c.engine = Some(engine.clone());
    Ok(engine)
}

impl SpeechOutput for Speaker {
    fn speak(&mut self, chunks: Vec<String>, voice: Voice, volume: f32) {
        self.stop();
        let cancel = Arc::new(AtomicBool::new(false));
        let finished = Arc::new(AtomicBool::new(false));
        self.session = Some(Session { cancel: cancel.clone(), finished: finished.clone() });
        let id = SESSION.fetch_add(1, Ordering::SeqCst) + 1;
        SPEAKING.store(true, Ordering::SeqCst);

        // Petite file : on garde au plus 2 morceaux d'avance pour limiter la mémoire.
        let (tx, rx) = mpsc::sync_channel::<Audio>(2);
        let started = Instant::now();

        // Thread de synthèse.
        let cache = self.cache.clone();
        let dir = self.model_dir.clone();
        let cancel_synth = cancel.clone();
        thread::spawn(move || {
            let engine = match get_engine(&cache, dir.as_ref()) {
                Ok(e) => e,
                Err(e) => return log::error!("{e:#}"),
            };
            for (i, chunk) in chunks.iter().enumerate() {
                if cancel_synth.load(Ordering::Relaxed) {
                    break;
                }
                match engine.synth_cancellable(chunk, voice, Some(cancel_synth.clone())) {
                    Ok(audio) => {
                        if i == 0 {
                            log::info!("Premier morceau prêt en {:?}", started.elapsed());
                        }
                        if tx.send(audio).is_err() {
                            break; // le lecteur s'est arrêté
                        }
                    }
                    Err(_) if cancel_synth.load(Ordering::Relaxed) => break,
                    Err(e) => log::error!("{e:#}"),
                }
            }
            cache.lock().unwrap().last_used = Instant::now();
        });

        // Thread de lecture (il ouvre la carte son pendant que le premier morceau se génère).
        thread::spawn(move || {
            if let Err(e) = play(rx, &cancel, volume) {
                log::error!("Lecture audio impossible : {e:#}");
            }
            finished.store(true, Ordering::Relaxed);
            if SESSION.load(Ordering::SeqCst) == id {
                SPEAKING.store(false, Ordering::SeqCst);
            }
        });
    }

    fn stop(&mut self) {
        if let Some(s) = self.session.take() {
            s.cancel.store(true, Ordering::Relaxed);
        }
        SPEAKING.store(false, Ordering::SeqCst);
    }

    fn is_speaking(&self) -> bool {
        self.session.as_ref().is_some_and(|s| !s.finished.load(Ordering::Relaxed))
    }
}

/// Joue les morceaux reçus jusqu'à la fin ou jusqu'à l'annulation.
fn play(rx: mpsc::Receiver<Audio>, cancel: &AtomicBool, volume: f32) -> Result<()> {
    let mut sink = rodio::DeviceSinkBuilder::open_default_sink()?;
    sink.log_on_drop(false);
    let player = rodio::Player::connect_new(sink.mixer());
    player.set_volume(volume);

    let tick = Duration::from_millis(15);
    let mut producer_done = false;
    loop {
        if cancel.load(Ordering::Relaxed) {
            player.stop(); // vide la file : silence immédiat
            break;
        }
        if producer_done {
            if player.empty() {
                break;
            }
            thread::sleep(tick);
            continue;
        }
        match rx.recv_timeout(tick) {
            Ok(audio) => {
                let rate = NonZero::new(audio.sample_rate).ok_or_else(|| anyhow!("fréquence nulle"))?;
                player.append(rodio::buffer::SamplesBuffer::new(NonZero::<u16>::MIN, rate, audio.samples));
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => producer_done = true,
        }
    }
    Ok(())
}
