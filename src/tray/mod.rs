//! Menu de l'icône de notification, décrit une seule fois pour toutes les plateformes.
//! Chaque entrée porte un identifiant texte (« voice:8 », « speed:1.25 »…) que la
//! couche plateforme renvoie quand l'utilisateur clique.

#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(windows)]
pub mod windows;

use crate::settings::{LanguageSetting, Settings, VOICE_COUNT};

#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    Item {
        id: String,
        label: String,
    },
    Check {
        id: String,
        label: String,
        checked: bool,
    },
    Sub {
        label: String,
        items: Vec<Entry>,
    },
    /// Ligne d'information grisée.
    Info(String),
    Separator,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MenuAction {
    Voice(u8),
    TestVoice,
    Speed(f32),
    Volume(f32),
    Language(LanguageSetting),
    Hotkey(String),
    Autostart,
    OpenConfig,
    /// Ouvrir la fenêtre de réglages (Windows).
    OpenWindow,
    Quit,
}

pub const SPEEDS: &[f32] = &[0.75, 0.9, 1.0, 1.15, 1.3, 1.5, 1.75, 2.0];
pub const VOLUMES: &[f32] = &[0.25, 0.5, 0.75, 1.0];
pub const HOTKEY_PRESETS: &[&str] =
    &["AltGr+Shift", "Ctrl+Shift", "Ctrl+Alt+Space", "Ctrl+Shift+Space", "Shift+Super+L"];

/// Nom lisible d'une voix Supertonic (0–4 : F1–F5, 5–9 : M1–M5).
pub fn voice_label(n: u8) -> String {
    if n < 5 {
        format!("Femme {} (F{})", n + 1, n + 1)
    } else {
        format!("Homme {} (M{})", n - 4, n - 4)
    }
}

fn check(id: String, label: String, checked: bool) -> Entry {
    Entry::Check { id, label, checked }
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.001
}

/// Construit le menu à partir de l'état courant.
/// `status` décrit le raccourci réellement actif (affiché en grisé en haut du menu).
pub fn build(s: &Settings, autostart: bool, status: &str) -> Vec<Entry> {
    let mut voices: Vec<Entry> =
        (0..VOICE_COUNT).map(|n| check(format!("voice:{n}"), voice_label(n), s.voice == n)).collect();
    voices.push(Entry::Separator);
    voices.push(Entry::Item { id: "test".into(), label: "Tester la voix".into() });

    let speeds =
        SPEEDS.iter().map(|&v| check(format!("speed:{v}"), format!("{}×", format_num(v)), close(s.speed, v))).collect();
    let volumes = VOLUMES
        .iter()
        .map(|&v| check(format!("volume:{v}"), format!("{} %", (v * 100.0).round()), close(s.volume, v)))
        .collect();
    let languages = [
        (LanguageSetting::Auto, "auto", "Automatique"),
        (LanguageSetting::Fr, "fr", "Français"),
        (LanguageSetting::En, "en", "English"),
    ]
    .into_iter()
    .map(|(l, id, label)| check(format!("lang:{id}"), label.into(), s.language == l))
    .collect();
    let mut hotkeys: Vec<Entry> =
        HOTKEY_PRESETS.iter().map(|&h| check(format!("hotkey:{h}"), h.into(), s.hotkey == h)).collect();
    if !HOTKEY_PRESETS.contains(&s.hotkey.as_str()) {
        hotkeys.push(check(format!("hotkey:{}", s.hotkey), format!("{} (personnalisé)", s.hotkey), true));
    }
    hotkeys.push(Entry::Info("Autre : modifier « hotkey » dans settings.json".into()));

    vec![
        Entry::Info(status.into()),
        Entry::Separator,
        Entry::Sub { label: format!("Voix : {}", voice_label(s.voice)), items: voices },
        Entry::Sub { label: format!("Vitesse : {}×", format_num(s.speed)), items: speeds },
        Entry::Sub { label: format!("Volume : {} %", (s.volume * 100.0).round()), items: volumes },
        Entry::Sub { label: "Langue".into(), items: languages },
        Entry::Sub { label: format!("Raccourci : {}", s.hotkey), items: hotkeys },
        Entry::Separator,
        check("autostart".into(), "Lancer au démarrage".into(), autostart),
        Entry::Item { id: "config".into(), label: "Ouvrir le dossier des réglages".into() },
        Entry::Separator,
        Entry::Item { id: "quit".into(), label: "Quitter".into() },
    ]
}

/// Menu réduit (Windows) : tout le reste est dans la fenêtre de réglages.
pub fn build_compact() -> Vec<Entry> {
    vec![
        Entry::Item { id: "open".into(), label: "Ouvrir Reader".into() },
        Entry::Item { id: "test".into(), label: "Tester la voix".into() },
        Entry::Separator,
        Entry::Item { id: "quit".into(), label: "Quitter".into() },
    ]
}

/// « 1.25 » → « 1,25 » ; « 1.0 » → « 1 ».
fn format_num(v: f32) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.replace('.', ",")
}

/// Décode l'identifiant d'une entrée cliquée.
pub fn parse(id: &str) -> Option<MenuAction> {
    let (kind, value) = id.split_once(':').unwrap_or((id, ""));
    Some(match kind {
        "voice" => MenuAction::Voice(value.parse().ok().filter(|&n| n < VOICE_COUNT)?),
        "test" => MenuAction::TestVoice,
        "speed" => MenuAction::Speed(value.parse().ok()?),
        "volume" => MenuAction::Volume(value.parse().ok()?),
        "lang" => MenuAction::Language(match value {
            "fr" => LanguageSetting::Fr,
            "en" => LanguageSetting::En,
            _ => LanguageSetting::Auto,
        }),
        "hotkey" => MenuAction::Hotkey(value.to_string()),
        "autostart" => MenuAction::Autostart,
        "config" => MenuAction::OpenConfig,
        "open" => MenuAction::OpenWindow,
        "quit" => MenuAction::Quit,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_ids(entries: &[Entry], out: &mut Vec<String>) {
        for e in entries {
            match e {
                Entry::Item { id, .. } | Entry::Check { id, .. } => out.push(id.clone()),
                Entry::Sub { items, .. } => all_ids(items, out),
                _ => {}
            }
        }
    }

    #[test]
    fn every_menu_id_parses() {
        let mut ids = Vec::new();
        all_ids(&build(&Settings::default(), false, "ok"), &mut ids);
        all_ids(&build_compact(), &mut ids);
        assert!(ids.len() > 20);
        for id in ids {
            assert!(parse(&id).is_some(), "identifiant non reconnu : {id}");
        }
    }

    #[test]
    fn current_values_are_checked() {
        let s = Settings { voice: 2, speed: 1.5, ..Default::default() };
        let menu = build(&s, true, "ok");
        let mut checked = Vec::new();
        fn walk(e: &[Entry], out: &mut Vec<String>) {
            for x in e {
                match x {
                    Entry::Check { id, checked: true, .. } => out.push(id.clone()),
                    Entry::Sub { items, .. } => walk(items, out),
                    _ => {}
                }
            }
        }
        walk(&menu, &mut checked);
        for id in ["voice:2", "speed:1.5", "volume:1", "lang:auto", "hotkey:AltGr+Shift", "autostart"] {
            assert!(checked.contains(&id.to_string()), "{id} devrait être coché : {checked:?}");
        }
    }

    #[test]
    fn labels() {
        assert_eq!(voice_label(0), "Femme 1 (F1)");
        assert_eq!(voice_label(8), "Homme 4 (M4)");
        assert_eq!(format_num(1.25), "1,25");
        assert_eq!(format_num(1.0), "1");
        assert_eq!(parse("voice:42"), None);
        assert_eq!(parse("hotkey:Ctrl+Alt+Space"), Some(MenuAction::Hotkey("Ctrl+Alt+Space".into())));
    }
}
