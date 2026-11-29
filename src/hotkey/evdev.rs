//! Mode « AltGr+Shift exact » sous Wayland : lecture passive de `/dev/input/event*`.
//!
//! Wayland interdit aux applis d'écouter le clavier global. Seule exception : lire
//! directement les périphériques, ce qui demande d'être dans le groupe `input`
//! (`sudo usermod -aG input $USER`, puis se reconnecter). On ne fait qu'observer
//! les événements (aucun « grab ») et seules les touches utiles au raccourci comptent.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, UNIX_EPOCH};

use anyhow::{bail, Result};
use evdev::{Device, EventSummary, KeyCode};

use super::chord::Key;
use super::SharedDetector;
use crate::app::AppEvent;

/// Traduit un code evdev en touche logique (position physique QWERTY pour les lettres).
pub fn key_from_code(code: KeyCode) -> Key {
    match code {
        KeyCode::KEY_LEFTSHIFT | KeyCode::KEY_RIGHTSHIFT => Key::Shift,
        KeyCode::KEY_LEFTCTRL | KeyCode::KEY_RIGHTCTRL => Key::Ctrl,
        KeyCode::KEY_LEFTALT => Key::Alt,
        KeyCode::KEY_RIGHTALT => Key::AltGr,
        KeyCode::KEY_LEFTMETA | KeyCode::KEY_RIGHTMETA => Key::Super,
        KeyCode::KEY_SPACE => Key::Space,
        c if (KeyCode::KEY_F1.0..=KeyCode::KEY_F10.0).contains(&c.0) => Key::F((c.0 - KeyCode::KEY_F1.0 + 1) as u8),
        KeyCode::KEY_F11 => Key::F(11),
        KeyCode::KEY_F12 => Key::F(12),
        c => LETTERS.iter().find(|(k, _)| *k == c).map_or(Key::Other, |&(_, ch)| Key::Char(ch)),
    }
}

const LETTERS: &[(KeyCode, char)] = &[
    (KeyCode::KEY_A, 'A'),
    (KeyCode::KEY_B, 'B'),
    (KeyCode::KEY_C, 'C'),
    (KeyCode::KEY_D, 'D'),
    (KeyCode::KEY_E, 'E'),
    (KeyCode::KEY_F, 'F'),
    (KeyCode::KEY_G, 'G'),
    (KeyCode::KEY_H, 'H'),
    (KeyCode::KEY_I, 'I'),
    (KeyCode::KEY_J, 'J'),
    (KeyCode::KEY_K, 'K'),
    (KeyCode::KEY_L, 'L'),
    (KeyCode::KEY_M, 'M'),
    (KeyCode::KEY_N, 'N'),
    (KeyCode::KEY_O, 'O'),
    (KeyCode::KEY_P, 'P'),
    (KeyCode::KEY_Q, 'Q'),
    (KeyCode::KEY_R, 'R'),
    (KeyCode::KEY_S, 'S'),
    (KeyCode::KEY_T, 'T'),
    (KeyCode::KEY_U, 'U'),
    (KeyCode::KEY_V, 'V'),
    (KeyCode::KEY_W, 'W'),
    (KeyCode::KEY_X, 'X'),
    (KeyCode::KEY_Y, 'Y'),
    (KeyCode::KEY_Z, 'Z'),
    (KeyCode::KEY_0, '0'),
    (KeyCode::KEY_1, '1'),
    (KeyCode::KEY_2, '2'),
    (KeyCode::KEY_3, '3'),
    (KeyCode::KEY_4, '4'),
    (KeyCode::KEY_5, '5'),
    (KeyCode::KEY_6, '6'),
    (KeyCode::KEY_7, '7'),
    (KeyCode::KEY_8, '8'),
    (KeyCode::KEY_9, '9'),
];

fn is_keyboard(dev: &Device) -> bool {
    dev.supported_keys().is_some_and(|k| {
        k.contains(KeyCode::KEY_A) && k.contains(KeyCode::KEY_LEFTSHIFT) && k.contains(KeyCode::KEY_SPACE)
    })
}

/// Ouvre les claviers accessibles. Renvoie le nombre de claviers suivis,
/// ou une erreur si aucun n'est lisible (pas dans le groupe `input`).
pub fn spawn(detector: SharedDetector, tx: Sender<AppEvent>) -> Result<usize> {
    let opened: Arc<Mutex<HashSet<PathBuf>>> = Arc::default();
    let n = scan(&opened, &detector, &tx);
    if n == 0 {
        bail!("aucun clavier lisible dans /dev/input (utilisateur hors du groupe « input » ?)");
    }
    // Claviers branchés plus tard : on rescanne de temps en temps.
    std::thread::Builder::new().name("evdev-scan".into()).spawn(move || loop {
        std::thread::sleep(Duration::from_secs(5));
        scan(&opened, &detector, &tx);
    })?;
    Ok(n)
}

fn scan(opened: &Arc<Mutex<HashSet<PathBuf>>>, detector: &SharedDetector, tx: &Sender<AppEvent>) -> usize {
    let mut count = 0;
    for (path, dev) in evdev::enumerate() {
        if !is_keyboard(&dev) {
            continue;
        }
        count += 1;
        if !opened.lock().unwrap().insert(path.clone()) {
            continue; // déjà suivi
        }
        log::info!("Clavier suivi : {} ({})", dev.name().unwrap_or("?"), path.display());
        let (opened, detector, tx) = (opened.clone(), detector.clone(), tx.clone());
        let _ = std::thread::Builder::new().name("evdev".into()).spawn(move || {
            listen(dev, &detector, &tx);
            opened.lock().unwrap().remove(&path); // débranché : pourra être rouvert
        });
    }
    count
}

fn listen(mut dev: Device, detector: &SharedDetector, tx: &Sender<AppEvent>) {
    loop {
        let events = match dev.fetch_events() {
            Ok(e) => e,
            Err(_) => return,
        };
        for ev in events {
            if let EventSummary::Key(_, code, value) = ev.destructure() {
                // value : 0 = relâché, 1 = appuyé, 2 = répétition
                let ms = ev.timestamp().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
                let action = detector.lock().unwrap().on_event(key_from_code(code), value != 0, ms);
                if action.fire {
                    let _ = tx.send(AppEvent::Hotkey);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes() {
        assert_eq!(key_from_code(KeyCode::KEY_RIGHTALT), Key::AltGr);
        assert_eq!(key_from_code(KeyCode::KEY_LEFTSHIFT), Key::Shift);
        assert_eq!(key_from_code(KeyCode::KEY_L), Key::Char('L'));
        assert_eq!(key_from_code(KeyCode::KEY_F5), Key::F(5));
        assert_eq!(key_from_code(KeyCode::KEY_F12), Key::F(12));
        assert_eq!(key_from_code(KeyCode::KEY_ENTER), Key::Other);
    }
}
