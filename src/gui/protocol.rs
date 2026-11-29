//! Échanges entre la fenêtre de réglages (page HTML) et Rust, et entre la fenêtre et
//! l'appli principale. Logique pure, sans fenêtre ni Win32, donc testée partout.
//!
//! - Page → Rust : messages JSON `{"type": "...", ...}` ([`Request`]) ;
//! - Rust → page : l'état complet ([`State`]) après chaque action ;
//! - Fenêtre → appli principale : courtes commandes texte ([`Command`]).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::hotkey::chord::Chord;
use crate::settings::{LanguageSetting, Settings, VOICE_COUNT};
use crate::tray::voice_label;

/// Message envoyé par la page.
#[derive(Debug, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Request {
    /// La page est chargée : elle demande l'état initial.
    Init,
    /// Changement d'un réglage simple (voix, vitesse, volume, langue…).
    Set {
        key: String,
        value: Value,
    },
    /// Nouveau raccourci capturé par la page, ex. « AltGr+Shift ».
    Hotkey {
        value: String,
    },
    Autostart {
        value: bool,
    },
    /// Écouter une voix (`voice` absent : voix choisie) avec un texte (absent : phrase d'exemple).
    Test {
        voice: Option<u8>,
        text: Option<String>,
    },
    Stop,
    /// La page demande si une lecture est en cours.
    Status,
    /// Ouvrir le dossier des réglages, le journal ou les licences.
    Open {
        what: String,
    },
}

/// Ce que l'environnement (Windows) sait faire pour la fenêtre.
pub trait Env {
    /// Envoie une commande à l'appli principale. `None` si elle ne tourne pas ;
    /// sinon la réponse (pour `status` : 1 si une lecture est en cours).
    fn send(&mut self, command: &Command) -> Option<isize>;
    fn autostart(&self) -> bool;
    fn set_autostart(&mut self, on: bool) -> anyhow::Result<()>;
    fn open(&mut self, what: &str);
}

/// Commande de la fenêtre vers l'appli principale.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Relire settings.json.
    Reload,
    Test {
        voice: Option<u8>,
        text: Option<String>,
    },
    Stop,
    /// Comme un appui sur le raccourci.
    Toggle,
    Status,
}

impl Command {
    /// Encodage texte : champs séparés par des tabulations.
    pub fn encode(&self) -> String {
        match self {
            Command::Reload => "reload".into(),
            Command::Stop => "stop".into(),
            Command::Toggle => "toggle".into(),
            Command::Status => "status".into(),
            Command::Test { voice, text } => format!(
                "test\t{}\t{}",
                voice.map(|v| v.to_string()).unwrap_or_default(),
                text.as_deref().unwrap_or("").replace('\t', " ")
            ),
        }
    }

    pub fn decode(s: &str) -> Option<Command> {
        let mut parts = s.splitn(3, '\t');
        Some(match parts.next()? {
            "reload" => Command::Reload,
            "stop" => Command::Stop,
            "toggle" => Command::Toggle,
            "status" => Command::Status,
            "test" => {
                let voice = parts.next().and_then(|v| v.parse().ok()).filter(|&v| v < VOICE_COUNT);
                let text = parts.next().filter(|t| !t.trim().is_empty()).map(str::to_string);
                Command::Test { voice, text }
            }
            _ => return None,
        })
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Voice {
    pub id: u8,
    pub label: String,
    /// « f » ou « m ».
    pub group: &'static str,
}

/// État envoyé à la page après chaque action.
#[derive(Debug, Serialize)]
pub struct State {
    pub settings: Settings,
    pub voices: Vec<Voice>,
    pub autostart: bool,
    pub version: &'static str,
    /// L'appli principale tourne (sinon les boutons « Écouter » ne peuvent rien faire).
    pub running: bool,
    pub speaking: bool,
    /// Message d'erreur à afficher (réglage refusé…).
    pub error: Option<String>,
    /// Message de confirmation discret.
    pub notice: Option<String>,
}

/// Session de la fenêtre : réglages en cours et fichier où les enregistrer.
pub struct Session {
    pub settings: Settings,
    path: PathBuf,
}

impl Session {
    pub fn new(path: PathBuf) -> Session {
        Session { settings: Settings::load(&path), path }
    }

    /// Traite un message de la page et renvoie le nouvel état.
    pub fn handle(&mut self, req: Request, env: &mut dyn Env) -> State {
        let mut error = None;
        let mut notice = None;
        let mut speaking = false;
        match req {
            Request::Init | Request::Status => {}
            Request::Set { key, value } => match apply_set(&mut self.settings, &key, &value) {
                Ok(()) => self.save(env, &mut error),
                Err(e) => error = Some(e),
            },
            Request::Hotkey { value } => match Chord::parse(&value) {
                Some(chord) => {
                    self.settings.hotkey = chord.to_label();
                    self.save(env, &mut error);
                    notice = Some(format!("Raccourci enregistré : {}", self.settings.hotkey));
                }
                None => error = Some(hotkey_error(&value)),
            },
            Request::Autostart { value } => {
                if let Err(e) = env.set_autostart(value) {
                    error = Some(format!("Impossible de modifier le lancement au démarrage : {e}"));
                }
            }
            Request::Test { voice, text } => {
                if env.send(&Command::Test { voice, text }).is_none() {
                    error = Some("Reader n'est pas lancé : relancez-le depuis le menu Démarrer.".into());
                } else {
                    speaking = true;
                }
            }
            Request::Stop => {
                env.send(&Command::Stop);
            }
            Request::Open { what } => env.open(&what),
        }
        let status = env.send(&Command::Status);
        State {
            settings: self.settings.clone(),
            voices: voices(),
            autostart: env.autostart(),
            version: env!("CARGO_PKG_VERSION"),
            running: status.is_some(),
            speaking: speaking || status == Some(1),
            error,
            notice,
        }
    }

    fn save(&mut self, env: &mut dyn Env, error: &mut Option<String>) {
        self.settings.sanitize();
        match self.settings.save(&self.path) {
            Ok(()) => {
                env.send(&Command::Reload);
            }
            Err(e) => *error = Some(format!("Enregistrement impossible : {e}")),
        }
    }
}

pub fn voices() -> Vec<Voice> {
    (0..VOICE_COUNT).map(|id| Voice { id, label: voice_label(id), group: if id < 5 { "f" } else { "m" } }).collect()
}

/// Applique un réglage simple. Les valeurs hors bornes sont refusées.
pub fn apply_set(s: &mut Settings, key: &str, value: &Value) -> Result<(), String> {
    let num = || value.as_f64().ok_or_else(|| format!("valeur numérique attendue pour « {key} »"));
    let in_range = |v: f64, lo: f64, hi: f64| {
        if (lo..=hi).contains(&v) {
            Ok(v)
        } else {
            Err(format!("« {key} » doit être entre {lo} et {hi}"))
        }
    };
    match key {
        "voice" => s.voice = in_range(num()?, 0.0, f64::from(VOICE_COUNT - 1))? as u8,
        "speed" => s.speed = in_range(num()?, 0.5, 2.5)? as f32,
        "volume" => s.volume = in_range(num()?, 0.0, 1.0)? as f32,
        "quality_steps" => s.quality_steps = in_range(num()?, 2.0, 16.0)? as u8,
        "unload_after_minutes" => s.unload_after_minutes = in_range(num()?, 0.0, 1440.0)? as u32,
        "language" => {
            s.language = match value.as_str() {
                Some("auto") => LanguageSetting::Auto,
                Some("fr") => LanguageSetting::Fr,
                Some("en") => LanguageSetting::En,
                _ => return Err("langue inconnue".into()),
            }
        }
        _ => return Err(format!("réglage inconnu : {key}")),
    }
    Ok(())
}

fn hotkey_error(value: &str) -> String {
    if value.trim().is_empty() {
        "Aucune touche détectée. Cliquez sur « Modifier », puis appuyez sur la combinaison.".into()
    } else {
        format!(
            "« {value} » ne peut pas servir de raccourci. Utilisez au moins deux touches de modification \
             (Ctrl, Alt, AltGr, Shift, Windows), ou une touche de modification et une lettre, un chiffre, Espace ou F1–F24."
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[derive(Default)]
    struct FakeEnv {
        running: bool,
        speaking: bool,
        sent: Vec<Command>,
        autostart: bool,
        opened: Vec<String>,
    }

    impl Env for FakeEnv {
        fn send(&mut self, c: &Command) -> Option<isize> {
            self.sent.push(c.clone());
            self.running.then_some(isize::from(*c == Command::Status && self.speaking))
        }
        fn autostart(&self) -> bool {
            self.autostart
        }
        fn set_autostart(&mut self, on: bool) -> anyhow::Result<()> {
            self.autostart = on;
            Ok(())
        }
        fn open(&mut self, what: &str) {
            self.opened.push(what.into());
        }
    }

    fn session() -> (tempfile::TempDir, Session) {
        let dir = tempfile::tempdir().unwrap();
        let s = Session::new(dir.path().join("settings.json"));
        (dir, s)
    }

    fn req(v: Value) -> Request {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn parses_page_messages() {
        assert_eq!(req(json!({"type": "init"})), Request::Init);
        assert_eq!(
            req(json!({"type": "set", "key": "speed", "value": 1.25})),
            Request::Set { key: "speed".into(), value: json!(1.25) }
        );
        assert_eq!(req(json!({"type": "test", "voice": 3})), Request::Test { voice: Some(3), text: None });
        assert!(serde_json::from_value::<Request>(json!({"type": "inconnu"})).is_err());
    }

    #[test]
    fn set_saves_and_notifies_main_app() {
        let (dir, mut s) = session();
        let mut env = FakeEnv { running: true, ..Default::default() };
        let state = s.handle(req(json!({"type": "set", "key": "voice", "value": 3})), &mut env);
        assert_eq!(state.settings.voice, 3);
        assert!(state.error.is_none());
        assert!(env.sent.contains(&Command::Reload));
        // Vraiment écrit sur disque, relu par l'appli principale.
        assert_eq!(Settings::load(&dir.path().join("settings.json")).voice, 3);
    }

    #[test]
    fn invalid_values_are_refused() {
        let (_dir, mut s) = session();
        let mut env = FakeEnv::default();
        for (key, value) in [
            ("voice", json!(12)),
            ("speed", json!(9)),
            ("volume", json!("fort")),
            ("language", json!("de")),
            ("theme", json!(1)),
        ] {
            let state = s.handle(Request::Set { key: key.into(), value }, &mut env);
            assert!(state.error.is_some(), "{key} aurait dû être refusé");
        }
        assert_eq!(s.settings, Settings::default());
        assert!(!env.sent.contains(&Command::Reload));
    }

    #[test]
    fn hotkey_is_validated_and_normalized() {
        let (_dir, mut s) = session();
        let mut env = FakeEnv::default();
        let state = s.handle(Request::Hotkey { value: "shift+ctrl+space".into() }, &mut env);
        assert_eq!(state.settings.hotkey, "Ctrl+Shift+Space");
        assert!(state.notice.is_some());
        let state = s.handle(Request::Hotkey { value: "Shift".into() }, &mut env);
        assert!(state.error.unwrap().contains("ne peut pas servir"));
        assert_eq!(s.settings.hotkey, "Ctrl+Shift+Space");
    }

    #[test]
    fn test_requires_running_app() {
        let (_dir, mut s) = session();
        let mut env = FakeEnv::default();
        let state = s.handle(Request::Test { voice: Some(2), text: None }, &mut env);
        assert!(!state.running);
        assert!(state.error.is_some());

        let mut env = FakeEnv { running: true, speaking: true, ..Default::default() };
        let state = s.handle(Request::Test { voice: Some(2), text: Some("Salut".into()) }, &mut env);
        assert!(state.running && state.speaking && state.error.is_none());
        assert_eq!(env.sent[0], Command::Test { voice: Some(2), text: Some("Salut".into()) });
    }

    #[test]
    fn autostart_and_open() {
        let (_dir, mut s) = session();
        let mut env = FakeEnv::default();
        assert!(s.handle(Request::Autostart { value: true }, &mut env).autostart);
        s.handle(Request::Open { what: "config".into() }, &mut env);
        assert_eq!(env.opened, vec!["config"]);
    }

    #[test]
    fn commands_roundtrip() {
        for c in [
            Command::Reload,
            Command::Stop,
            Command::Toggle,
            Command::Status,
            Command::Test { voice: Some(4), text: Some("Bonjour à tous".into()) },
            Command::Test { voice: None, text: None },
        ] {
            assert_eq!(Command::decode(&c.encode()), Some(c));
        }
        assert_eq!(Command::decode("test\t99\t"), Some(Command::Test { voice: None, text: None }));
        assert_eq!(Command::decode("n'importe quoi"), None);
    }

    #[test]
    fn voices_list() {
        let v = voices();
        assert_eq!(v.len(), 10);
        assert_eq!(v[0].group, "f");
        assert_eq!(v[9].group, "m");
    }
}
