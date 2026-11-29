//! Réglages de l'utilisateur, sauvegardés en JSON :
//! - Windows : `%APPDATA%\Reader\settings.json`
//! - Linux   : `~/.config/reader/settings.json`

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Langue de lecture choisie dans les réglages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LanguageSetting {
    /// Détection automatique pour chaque lecture.
    Auto,
    Fr,
    En,
}

/// Méthode d'écoute du raccourci sous Linux.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LinuxBackend {
    /// X11 si la session est X11 ; sous Wayland : evdev si /dev/input est lisible, sinon le portail.
    Auto,
    X11,
    Evdev,
    Portal,
    /// Aucun raccourci intégré : utiliser `reader --toggle` depuis un raccourci du bureau.
    None,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Numéro de la voix Supertonic (0–4 : voix féminines, 5–9 : voix masculines).
    pub voice: u8,
    /// Vitesse de lecture (1.0 = normale).
    pub speed: f32,
    /// Volume (0.0 à 1.0).
    pub volume: f32,
    pub language: LanguageSetting,
    /// Raccourci, ex. « AltGr+Shift » ou « Ctrl+Alt+Space ».
    pub hotkey: String,
    /// Nombre d'étapes de génération (qualité/vitesse). 8 = bon compromis.
    pub quality_steps: u8,
    /// Libère la voix de la mémoire après N minutes sans lecture (0 = jamais).
    pub unload_after_minutes: u32,
    pub linux_backend: LinuxBackend,
    /// Linux : si la sélection primaire est vide, lire le presse-papier (après un Ctrl+C manuel).
    pub clipboard_fallback: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            voice: 8,
            speed: 1.0,
            volume: 1.0,
            language: LanguageSetting::Auto,
            hotkey: "AltGr+Shift".into(),
            quality_steps: 8,
            unload_after_minutes: 10,
            linux_backend: LinuxBackend::Auto,
            clipboard_fallback: false,
        }
    }
}

pub const VOICE_COUNT: u8 = 10;

impl Settings {
    /// Ramène les valeurs saisies à la main dans le JSON dans des bornes sûres.
    pub fn sanitize(&mut self) {
        if self.voice >= VOICE_COUNT {
            self.voice = Settings::default().voice;
        }
        if !self.speed.is_finite() {
            self.speed = 1.0;
        }
        self.speed = self.speed.clamp(0.5, 2.5);
        if !self.volume.is_finite() {
            self.volume = 1.0;
        }
        self.volume = self.volume.clamp(0.0, 1.0);
        self.quality_steps = self.quality_steps.clamp(2, 16);
        if crate::hotkey::chord::Chord::parse(&self.hotkey).is_none() {
            self.hotkey = Settings::default().hotkey;
        }
    }

    /// Charge les réglages. Fichier absent ou illisible : valeurs par défaut (jamais d'erreur).
    pub fn load(path: &Path) -> Settings {
        let mut s = match std::fs::read_to_string(path) {
            Ok(json) => serde_json::from_str(&json).unwrap_or_else(|e| {
                log::warn!("Réglages illisibles ({e}), valeurs par défaut utilisées");
                Settings::default()
            }),
            Err(_) => Settings::default(),
        };
        s.sanitize();
        s
    }

    /// Sauvegarde de façon atomique (fichier temporaire puis renommage).
    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }
}

/// Dossier de configuration de l'appli.
pub fn config_dir() -> PathBuf {
    directories::ProjectDirs::from("", "", "Reader")
        .map(|d| d.config_dir().to_path_buf())
        .unwrap_or_else(|| std::env::temp_dir().join("reader"))
}

pub fn settings_path() -> PathBuf {
    config_dir().join("settings.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub").join("settings.json");
        let s = Settings { voice: 3, speed: 1.25, volume: 0.5, hotkey: "Ctrl+Alt+Space".into(), ..Default::default() };
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path), s);
    }

    #[test]
    fn missing_file_gives_defaults() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(Settings::load(&dir.path().join("nope.json")), Settings::default());
    }

    #[test]
    fn corrupt_file_gives_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, "{ pas du json").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
    }

    #[test]
    fn partial_and_unknown_fields_are_tolerated() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r#"{"speed": 1.5, "champ_inconnu": 42}"#).unwrap();
        let s = Settings::load(&path);
        assert_eq!(s.speed, 1.5);
        assert_eq!(s.voice, Settings::default().voice);
    }

    #[test]
    fn out_of_range_values_are_clamped() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r#"{"voice": 99, "speed": 10, "volume": -1, "hotkey": "n'importe quoi"}"#).unwrap();
        let s = Settings::load(&path);
        assert_eq!(s.voice, 8);
        assert_eq!(s.speed, 2.5);
        assert_eq!(s.volume, 0.0);
        assert_eq!(s.hotkey, "AltGr+Shift");
    }
}
