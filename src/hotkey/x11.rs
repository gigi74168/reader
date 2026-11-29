//! X11 : écoute passive du clavier via XInput2 (événements « raw »).
//! Aucune touche n'est capturée ni bloquée : on observe seulement.

use std::collections::HashMap;
use std::sync::mpsc::Sender;

use anyhow::{Context, Result};
use x11rb::connection::Connection;
use x11rb::protocol::xinput::{self, ConnectionExt as _};
use x11rb::protocol::xproto::ConnectionExt as _;
use x11rb::protocol::Event;

use super::chord::Key;
use super::SharedDetector;
use crate::app::AppEvent;

/// Traduit un keysym X11 en touche logique.
pub fn key_from_keysym(sym: u32) -> Key {
    match sym {
        0xffe1 | 0xffe2 => Key::Shift,
        0xffe3 | 0xffe4 => Key::Ctrl,
        0xffe9 | 0xffe7 => Key::Alt,
        // Alt_R, ISO_Level3_Shift (AltGr en AZERTY), Mode_switch
        0xffea | 0xfe03 | 0xff7e => Key::AltGr,
        0xffeb | 0xffec | 0xffe8 => Key::Super,
        0x20 => Key::Space,
        0x30..=0x39 | 0x41..=0x5a => Key::Char(char::from_u32(sym).unwrap_or('?')),
        0x61..=0x7a => Key::Char(char::from_u32(sym - 0x20).unwrap_or('?')),
        0xffbe..=0xffd5 => Key::F((sym - 0xffbe + 1) as u8),
        _ => Key::Other,
    }
}

/// Table keycode → keysym (premier niveau).
fn load_keymap(conn: &impl Connection) -> Result<HashMap<u8, u32>> {
    let setup = conn.setup();
    let (min, max) = (setup.min_keycode, setup.max_keycode);
    let reply = conn.get_keyboard_mapping(min, max - min + 1)?.reply()?;
    let per = reply.keysyms_per_keycode.max(1) as usize;
    Ok(reply.keysyms.chunks(per).enumerate().map(|(i, syms)| (min + i as u8, syms[0])).collect())
}

pub fn spawn(detector: SharedDetector, tx: Sender<AppEvent>) -> Result<()> {
    let (conn, screen) = x11rb::connect(None).context("pas de serveur X11")?;
    let root = conn.setup().roots[screen].root;
    conn.xinput_xi_query_version(2, 2)?.reply().context("XInput2 indisponible")?;
    conn.xinput_xi_select_events(
        root,
        &[xinput::EventMask {
            deviceid: u16::from(xinput::Device::ALL_MASTER),
            mask: vec![xinput::XIEventMask::RAW_KEY_PRESS | xinput::XIEventMask::RAW_KEY_RELEASE],
        }],
    )?;
    conn.flush()?;
    let mut keymap = load_keymap(&conn)?;

    std::thread::Builder::new().name("hotkey-x11".into()).spawn(move || loop {
        let (code, pressed, time) = match conn.wait_for_event() {
            Ok(Event::XinputRawKeyPress(e)) => (e.detail, true, e.time),
            Ok(Event::XinputRawKeyRelease(e)) => (e.detail, false, e.time),
            Ok(Event::MappingNotify(_)) => {
                if let Ok(m) = load_keymap(&conn) {
                    keymap = m;
                }
                continue;
            }
            Ok(_) => continue,
            Err(e) => {
                log::error!("Connexion X11 perdue : {e}");
                return;
            }
        };
        let sym = keymap.get(&(code as u8)).copied().unwrap_or(0);
        let action = detector.lock().unwrap().on_event(key_from_keysym(sym), pressed, time as u64);
        if action.fire {
            let _ = tx.send(AppEvent::Hotkey);
        }
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keysyms() {
        assert_eq!(key_from_keysym(0xfe03), Key::AltGr);
        assert_eq!(key_from_keysym(0xffe1), Key::Shift);
        assert_eq!(key_from_keysym(0x61), Key::Char('A'));
        assert_eq!(key_from_keysym(0x20), Key::Space);
        assert_eq!(key_from_keysym(0xffbe), Key::F(1));
        assert_eq!(key_from_keysym(0x40), Key::Other); // @
        assert_eq!(key_from_keysym(0x20ac), Key::Other); // €
    }
}
