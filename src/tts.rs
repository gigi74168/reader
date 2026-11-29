//! Synthèse vocale locale avec sherpa-onnx et le modèle Supertonic 3 (FR + EN, 10 voix).

use anyhow::{bail, Context, Result};
use sherpa_onnx::{
    GenerationConfig, OfflineTts, OfflineTtsConfig, OfflineTtsModelConfig, OfflineTtsSupertonicModelConfig,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::text::Lang;

/// Nom du dossier du modèle, tel que créé par `scripts/fetch-voices`.
pub const MODEL_DIR_NAME: &str = "supertonic-3";

/// Fichiers indispensables du modèle.
const MODEL_FILES: &[&str] = &[
    "duration_predictor.int8.onnx",
    "text_encoder.int8.onnx",
    "vector_estimator.int8.onnx",
    "vocoder.int8.onnx",
    "tts.json",
    "unicode_indexer.bin",
    "voice.bin",
];

/// Paramètres d'une synthèse.
#[derive(Clone, Copy, Debug)]
pub struct Voice {
    pub speaker: u8,
    pub speed: f32,
    pub lang: Lang,
    pub steps: u8,
}

/// Morceau audio mono en flottants.
pub struct Audio {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
}

impl Audio {
    pub fn duration_secs(&self) -> f32 {
        self.samples.len() as f32 / self.sample_rate as f32
    }
}

pub struct Engine {
    tts: OfflineTts,
    /// Une seule synthèse à la fois : le modèle n'est pas prévu pour des appels concurrents
    /// (cas d'une ancienne lecture qui termine sa phrase pendant qu'une nouvelle démarre).
    busy: Mutex<()>,
}

impl Engine {
    /// Charge le modèle depuis son dossier (~0,5 s, ~150 Mo de RAM).
    pub fn load(dir: &Path) -> Result<Engine> {
        for f in MODEL_FILES {
            if !dir.join(f).is_file() {
                bail!("fichier du modèle manquant : {}", dir.join(f).display());
            }
        }
        let path = |f: &str| Some(dir.join(f).to_string_lossy().into_owned());
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 4) as i32;
        let config = OfflineTtsConfig {
            model: OfflineTtsModelConfig {
                supertonic: OfflineTtsSupertonicModelConfig {
                    duration_predictor: path("duration_predictor.int8.onnx"),
                    text_encoder: path("text_encoder.int8.onnx"),
                    vector_estimator: path("vector_estimator.int8.onnx"),
                    vocoder: path("vocoder.int8.onnx"),
                    tts_json: path("tts.json"),
                    unicode_indexer: path("unicode_indexer.bin"),
                    voice_style: path("voice.bin"),
                },
                num_threads: threads,
                debug: false,
                ..Default::default()
            },
            ..Default::default()
        };
        let tts = OfflineTts::create(&config).context("impossible de charger le modèle vocal")?;
        Ok(Engine { tts, busy: Mutex::new(()) })
    }

    /// Attend que la synthèse en cours (s'il y en a une) soit terminée.
    pub fn wait_idle(&self) {
        drop(self.busy.lock().unwrap_or_else(|e| e.into_inner()));
    }

    pub fn num_speakers(&self) -> i32 {
        self.tts.num_speakers()
    }

    /// Synthétise un morceau de texte.
    pub fn synth(&self, text: &str, voice: Voice) -> Result<Audio> {
        self.synth_cancellable(text, voice, None)
    }

    /// Comme [`Engine::synth`], mais s'interrompt dès que `cancel` passe à vrai.
    pub fn synth_cancellable(&self, text: &str, voice: Voice, cancel: Option<Arc<AtomicBool>>) -> Result<Audio> {
        let _busy = self.busy.lock().unwrap_or_else(|e| e.into_inner());
        if cancel.as_ref().is_some_and(|c| c.load(Ordering::Relaxed)) {
            bail!("lecture annulée");
        }
        let mut extra = HashMap::new();
        extra.insert("lang".to_string(), serde_json::json!(voice.lang.code()));
        let config = GenerationConfig {
            sid: voice.speaker as i32,
            speed: voice.speed,
            num_steps: voice.steps as i32,
            extra: Some(extra),
            ..Default::default()
        };
        let audio = self
            .tts
            .generate_with_config(
                text,
                &config,
                // Le rappel de progression renvoie « continuer ? ».
                cancel.map(|c| move |_: &[f32], _: f32| !c.load(Ordering::Relaxed)),
            )
            .context("échec de la synthèse")?;
        let sample_rate = u32::try_from(audio.sample_rate()).context("fréquence invalide")?;
        Ok(Audio { samples: audio.samples().to_vec(), sample_rate })
    }
}

/// Cherche le dossier du modèle, dans cet ordre :
/// 1. variable d'environnement `READER_MODEL_DIR` ;
/// 2. `<dossier de l'exe>/voices/supertonic-3` (installation Windows) ;
/// 3. `<dossier de l'exe>/../share/reader/voices/supertonic-3` (.deb, AppImage) ;
/// 4. `voices/supertonic-3` à la racine du dépôt (développement).
pub fn find_model_dir() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(dir) = std::env::var_os("READER_MODEL_DIR") {
        candidates.push(PathBuf::from(dir));
    }
    if let Some(exe_dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
        candidates.push(exe_dir.join("voices").join(MODEL_DIR_NAME));
        candidates.push(exe_dir.join("../share/reader/voices").join(MODEL_DIR_NAME));
    }
    candidates.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("voices").join(MODEL_DIR_NAME));
    candidates.into_iter().find(|d| d.join("tts.json").is_file())
}

/// Écrit un fichier WAV mono 16 bits (utilisé par `--speak-test` et les tests).
pub fn write_wav(path: &Path, audio: &Audio) -> Result<()> {
    let data_len = (audio.samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // taille du bloc fmt
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&audio.sample_rate.to_le_bytes());
    out.extend_from_slice(&(audio.sample_rate * 2).to_le_bytes()); // octets par seconde
    out.extend_from_slice(&2u16.to_le_bytes()); // octets par échantillon
    out.extend_from_slice(&16u16.to_le_bytes()); // bits par échantillon
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in &audio.samples {
        out.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    std::fs::write(path, out)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_header_is_valid() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.wav");
        write_wav(&path, &Audio { samples: vec![0.0, 0.5, -0.5, 1.0], sample_rate: 44100 }).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(bytes.len(), 44 + 8);
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        assert_eq!(u32::from_le_bytes(bytes[24..28].try_into().unwrap()), 44100);
    }

    #[test]
    fn missing_model_is_an_error_not_a_crash() {
        let dir = tempfile::tempdir().unwrap();
        assert!(Engine::load(dir.path()).is_err());
    }
}
