//! Cœur de l'application : reçoit les événements (raccourci, clics dans le menu)
//! et agit. La boucle tourne dans son propre thread sous Windows (le thread
//! principal pompe les messages Win32) et sur le thread principal sous Linux.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use crate::controller::{Controller, SelectionSource};
use crate::hotkey::chord::Chord;
use crate::hotkey::SharedDetector;
use crate::settings::Settings;
use crate::speaker::Speaker;
use crate::text::{self, Lang};
use crate::tray::{self, Entry, MenuAction};
use crate::{autostart, controller};

#[derive(Debug)]
pub enum AppEvent {
    /// Le raccourci a été déclenché (ou `reader --toggle`).
    Hotkey,
    /// Clic sur une entrée du menu (identifiant de l'entrée).
    Menu(String),
    /// La fenêtre de réglages a modifié settings.json : on le relit.
    Reload,
    /// Écouter une voix (absent : voix choisie) avec un texte (absent : phrase d'exemple).
    Test { voice: Option<u8>, text: Option<String> },
    /// Arrêter la lecture en cours.
    Stop,
}

pub struct Core<S: SelectionSource> {
    settings: Settings,
    settings_path: PathBuf,
    controller: Controller<S, Speaker>,
    detector: SharedDetector,
    /// Description du raccourci actif, affichée en tête du menu.
    pub status: String,
}

impl<S: SelectionSource> Core<S> {
    pub fn new(settings: Settings, settings_path: PathBuf, selection: S, detector: SharedDetector) -> Self {
        let speaker = Speaker::new(crate::tts::find_model_dir());
        speaker.preload();
        Core {
            settings,
            settings_path,
            controller: Controller::new(selection, speaker),
            detector,
            status: String::new(),
        }
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn menu(&self) -> Vec<Entry> {
        // Sous Windows, les réglages sont dans la fenêtre : le menu se limite à l'essentiel.
        #[cfg(windows)]
        return tray::build_compact();
        #[cfg(not(windows))]
        tray::build(&self.settings, autostart::is_enabled(), &self.status)
    }

    /// Traite les événements jusqu'à « Quitter ». `refresh_menu` est appelé quand le menu change.
    pub fn run(&mut self, rx: Receiver<AppEvent>, refresh_menu: impl Fn(Vec<Entry>)) {
        loop {
            match rx.recv_timeout(Duration::from_secs(30)) {
                Ok(AppEvent::Hotkey) => {
                    let outcome = self.controller.toggle(&self.settings);
                    log::info!("Raccourci : {outcome:?}");
                }
                Ok(AppEvent::Menu(id)) => match tray::parse(&id) {
                    Some(MenuAction::Quit) => break,
                    Some(action) => {
                        if self.on_menu(action) {
                            refresh_menu(self.menu());
                        }
                    }
                    None => log::warn!("Entrée de menu inconnue : {id}"),
                },
                Ok(AppEvent::Reload) => {
                    self.reload();
                    refresh_menu(self.menu());
                }
                Ok(AppEvent::Test { voice, text }) => {
                    let mut s = self.settings.clone();
                    if let Some(v) = voice {
                        s.voice = v;
                    }
                    let sample = text.unwrap_or_else(|| short_sample(&s));
                    use crate::controller::SpeechOutput;
                    self.controller.output.stop();
                    log::info!("Écoute depuis la fenêtre : {:?}", self.controller.speak_text(&sample, &s));
                }
                Ok(AppEvent::Stop) => {
                    use crate::controller::SpeechOutput;
                    self.controller.output.stop();
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            if self.settings.unload_after_minutes > 0 {
                let after = Duration::from_secs(u64::from(self.settings.unload_after_minutes) * 60);
                self.controller.output.unload_if_idle(after);
            }
        }
        self.controller.output.shutdown();
        log::info!("Reader quitté");
    }

    /// Relit les réglages modifiés par la fenêtre et applique le nouveau raccourci.
    fn reload(&mut self) {
        self.settings = Settings::load(&self.settings_path);
        if let Some(chord) = Chord::parse(&self.settings.hotkey) {
            if self.detector.lock().unwrap().chord() != chord {
                self.detector.lock().unwrap().set_chord(chord);
                self.status = refresh_status(&self.status, &self.settings.hotkey);
                log::info!("Nouveau raccourci : {}", self.settings.hotkey);
            }
        }
    }

    /// Applique une action du menu. Renvoie `true` si le menu doit être redessiné.
    fn on_menu(&mut self, action: MenuAction) -> bool {
        let s = &mut self.settings;
        match action {
            MenuAction::Voice(v) => s.voice = v,
            MenuAction::Speed(v) => s.speed = v,
            MenuAction::Volume(v) => s.volume = v,
            MenuAction::Language(l) => s.language = l,
            MenuAction::Hotkey(h) => match Chord::parse(&h) {
                Some(chord) => {
                    s.hotkey = chord.to_label();
                    self.detector.lock().unwrap().set_chord(chord);
                    self.status = refresh_status(&self.status, &s.hotkey);
                }
                None => return false,
            },
            MenuAction::TestVoice => {
                let sample = test_sentence(s);
                let outcome = self.controller.speak_text(&sample, &self.settings);
                log::info!("Test de la voix : {outcome:?}");
                return false;
            }
            MenuAction::Autostart => {
                if let Err(e) = autostart::set_enabled(!autostart::is_enabled()) {
                    log::error!("Démarrage automatique : {e:#}");
                }
                return true;
            }
            MenuAction::OpenConfig => {
                open_folder(self.settings_path.parent().unwrap_or(&self.settings_path));
                return false;
            }
            MenuAction::OpenWindow => {
                #[cfg(windows)]
                crate::gui::open_window();
                return false;
            }
            MenuAction::Quit => return false,
        }
        self.settings.sanitize();
        if let Err(e) = self.settings.save(&self.settings_path) {
            log::error!("Sauvegarde des réglages impossible : {e:#}");
        }
        true
    }
}

/// Remplace le nom du raccourci dans la ligne d'état (« Raccourci : X (X11) »).
fn refresh_status(status: &str, hotkey: &str) -> String {
    match (status.find(": "), status.find(" (")) {
        (Some(a), Some(b)) if a < b && !status.contains("portail") => {
            format!("{}{}{}", &status[..a + 2], hotkey, &status[b..])
        }
        _ => status.to_string(),
    }
}

/// Phrase de démonstration dans la langue choisie.
fn test_sentence(s: &Settings) -> String {
    let lang = controller::voice_for(s, "").lang;
    let name = tray::voice_label(s.voice);
    match lang {
        Lang::Fr => format!(
            "Bonjour ! Je suis la voix {name}. Sélectionnez un texte, puis appuyez sur {} pour l'entendre.",
            s.hotkey
        ),
        Lang::En => format!("Hello! This is voice {name}. Select some text, then press {} to hear it.", s.hotkey),
    }
}

/// Extrait court pour comparer les voix depuis la fenêtre.
fn short_sample(s: &Settings) -> String {
    let name = tray::voice_label(s.voice);
    match controller::voice_for(s, "").lang {
        Lang::Fr => format!("Bonjour, je suis la voix {name}. Voici comment je lis vos textes."),
        Lang::En => format!("Hello, I am voice {name}. This is how I read your texts."),
    }
}

pub fn open_folder(path: &std::path::Path) {
    let _ = std::fs::create_dir_all(path);
    #[cfg(windows)]
    let cmd = "explorer";
    #[cfg(not(windows))]
    let cmd = "xdg-open";
    if let Err(e) = std::process::Command::new(cmd).arg(path).spawn() {
        log::error!("Ouverture de {} impossible : {e}", path.display());
    }
}

/// `reader --speak-test sortie.wav [--voice N] [--lang fr|en] [--text "..."]`
/// Synthétise sans carte son et affiche la latence (utilisé par la CI).
pub fn speak_test(args: &[String]) -> anyhow::Result<()> {
    let out = args.first().ok_or_else(|| anyhow::anyhow!("usage : reader --speak-test sortie.wav"))?;
    let mut settings = Settings::default();
    let mut text = String::from(
        "Bonjour ! Ceci est un test de Reader. La voix doit être claire et naturelle, \
         même avec des chiffres comme 3,14 ou 2026. Bonne écoute !",
    );
    let mut it = args[1..].iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--voice" => settings.voice = it.next().and_then(|v| v.parse().ok()).unwrap_or(8),
            "--lang" => {
                settings.language = match it.next().map(String::as_str) {
                    Some("en") => crate::settings::LanguageSetting::En,
                    _ => crate::settings::LanguageSetting::Fr,
                }
            }
            "--text" => text = it.next().cloned().unwrap_or_default(),
            _ => {}
        }
    }
    settings.sanitize();
    let model = crate::tts::find_model_dir().ok_or_else(|| anyhow::anyhow!("modèle vocal introuvable"))?;
    let speaker = Speaker::new(Some(model));
    let chunks = text::split_for_speech(&text);
    let voice = controller::voice_for(&settings, &text);

    let t = std::time::Instant::now();
    speaker.synth_all(&chunks[..0], voice)?; // chargement seul
    let load = t.elapsed();
    let t = std::time::Instant::now();
    let first = speaker.synth_all(&chunks[..1.min(chunks.len())], voice)?;
    let first_latency = t.elapsed();
    let t = std::time::Instant::now();
    let audio = speaker.synth_all(&chunks, voice)?;
    let total = t.elapsed();
    crate::tts::write_wav(std::path::Path::new(out), &audio)?;
    println!(
        "voix={} langue={} chargement={:?} premier_morceau={:?} ({:.2} s d'audio) total={:?} pour {:.2} s d'audio (RTF {:.2})",
        settings.voice,
        voice.lang.code(),
        load,
        first_latency,
        first.duration_secs(),
        total,
        audio.duration_secs(),
        total.as_secs_f32() / audio.duration_secs().max(0.01)
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_line_follows_hotkey() {
        assert_eq!(refresh_status("Raccourci : AltGr+Shift (X11)", "Ctrl+Shift"), "Raccourci : Ctrl+Shift (X11)");
        assert_eq!(
            refresh_status("Raccourci : géré par le bureau (portail)", "Ctrl+Shift"),
            "Raccourci : géré par le bureau (portail)"
        );
    }

    #[test]
    fn test_sentence_language() {
        let mut s = Settings { language: crate::settings::LanguageSetting::En, ..Default::default() };
        assert!(test_sentence(&s).starts_with("Hello"));
        s.language = crate::settings::LanguageSetting::Auto;
        assert!(test_sentence(&s).starts_with("Bonjour"));
    }
}
