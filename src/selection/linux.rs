//! Linux : lecture de la sélection **primaire** (le texte surligné), sans toucher au
//! presse-papier.
//!
//! Ordre d'essai :
//! 1. Wayland, protocole data-control (KDE, Sway, Hyprland… ; pas GNOME pour l'instant) ;
//! 2. X11 / XWayland, sélection `PRIMARY` (sous GNOME Wayland, Mutter fait le pont) ;
//! 3. si l'option est activée : le presse-papier (après un Ctrl+C manuel).

use std::io::Read;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context, Result};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt as _, CreateWindowAux, EventMask, Property, WindowClass};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;
use x11rb::{COPY_DEPTH_FROM_PARENT, CURRENT_TIME, NONE};

use crate::controller::SelectionSource;

const TIMEOUT: Duration = Duration::from_millis(600);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Which {
    Primary,
    Clipboard,
}

pub struct LinuxSelection {
    pub clipboard_fallback: bool,
}

impl SelectionSource for LinuxSelection {
    fn selected_text(&mut self) -> Result<Option<String>> {
        if let Some(t) = read(Which::Primary)? {
            return Ok(Some(t));
        }
        if self.clipboard_fallback {
            return read(Which::Clipboard);
        }
        Ok(None)
    }
}

fn read(which: Which) -> Result<Option<String>> {
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        match with_timeout(move || wayland(which)) {
            Ok(r) => return Ok(r),
            Err(e) => log::debug!("data-control Wayland indisponible : {e:#}"),
        }
    }
    if std::env::var_os("DISPLAY").is_some() {
        return with_timeout(move || x11(which));
    }
    bail!("ni data-control Wayland ni X11/XWayland disponibles")
}

/// Exécute la lecture dans un thread pour ne jamais rester bloqué sur une appli figée.
fn with_timeout<F>(f: F) -> Result<Option<String>>
where
    F: FnOnce() -> Result<Option<String>> + Send + 'static,
{
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx.recv_timeout(TIMEOUT + Duration::from_millis(200)).map_err(|_| anyhow!("délai dépassé"))?
}

fn wayland(which: Which) -> Result<Option<String>> {
    use wl_clipboard_rs::paste::{get_contents, ClipboardType, Error, MimeType, Seat};
    let kind = match which {
        Which::Primary => ClipboardType::Primary,
        Which::Clipboard => ClipboardType::Regular,
    };
    match get_contents(kind, Seat::Unspecified, MimeType::Text) {
        Ok((mut pipe, _mime)) => {
            let mut buf = Vec::new();
            pipe.read_to_end(&mut buf)?;
            Ok(Some(String::from_utf8_lossy(&buf).into_owned()))
        }
        Err(Error::NoSeats | Error::ClipboardEmpty | Error::NoMimeType) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn x11(which: Which) -> Result<Option<String>> {
    let (conn, screen) = x11rb::connect(None).context("connexion X11")?;
    let root = conn.setup().roots[screen].root;
    let win = conn.generate_id()?;
    conn.create_window(
        COPY_DEPTH_FROM_PARENT,
        win,
        root,
        0,
        0,
        1,
        1,
        0,
        WindowClass::INPUT_OUTPUT,
        0,
        &CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE),
    )?;
    let atom = |name: &str| -> Result<Atom> { Ok(conn.intern_atom(false, name.as_bytes())?.reply()?.atom) };
    let selection = match which {
        Which::Primary => AtomEnum::PRIMARY.into(),
        Which::Clipboard => atom("CLIPBOARD")?,
    };
    let utf8 = atom("UTF8_STRING")?;
    let prop = atom("READER_SELECTION")?;
    let incr = atom("INCR")?;

    // UTF8_STRING d'abord, puis STRING (Latin-1) pour les vieilles applis.
    for target in [utf8, AtomEnum::STRING.into()] {
        conn.convert_selection(win, selection, target, prop, CURRENT_TIME)?;
        conn.flush()?;
        match wait_notify(&conn)? {
            Some(p) if p != NONE => {
                let bytes = read_property(&conn, win, prop, incr)?;
                let text = if target == utf8 {
                    String::from_utf8_lossy(&bytes).into_owned()
                } else {
                    bytes.iter().map(|&b| b as char).collect()
                };
                return Ok(Some(text));
            }
            Some(_) => continue, // cible refusée : on essaie la suivante
            None => return Ok(None),
        }
    }
    Ok(None)
}

/// Attend la réponse du propriétaire de la sélection. `None` si personne ne répond.
fn wait_notify(conn: &RustConnection) -> Result<Option<Atom>> {
    let deadline = Instant::now() + TIMEOUT;
    while Instant::now() < deadline {
        match conn.poll_for_event()? {
            Some(Event::SelectionNotify(e)) => return Ok(Some(e.property)),
            Some(_) => {}
            None => std::thread::sleep(Duration::from_millis(5)),
        }
    }
    Ok(None)
}

/// Lit (et supprime) la propriété, y compris en mode INCR pour les très grandes sélections.
fn read_property(conn: &RustConnection, win: u32, prop: Atom, incr: Atom) -> Result<Vec<u8>> {
    let reply = conn.get_property(true, win, prop, AtomEnum::ANY, 0, u32::MAX / 4)?.reply()?;
    if reply.type_ != incr {
        return Ok(reply.value);
    }
    // Transfert incrémental : le propriétaire envoie des morceaux jusqu'à un morceau vide.
    let mut data = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        match conn.poll_for_event()? {
            Some(Event::PropertyNotify(e)) if e.atom == prop && e.state == Property::NEW_VALUE => {
                let chunk = conn.get_property(true, win, prop, AtomEnum::ANY, 0, u32::MAX / 4)?.reply()?;
                if chunk.value.is_empty() {
                    return Ok(data);
                }
                data.extend_from_slice(&chunk.value);
            }
            Some(_) => {}
            None => std::thread::sleep(Duration::from_millis(2)),
        }
    }
    Ok(data)
}
