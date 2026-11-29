//! Linux : instance unique et commandes `reader --toggle` / `reader --quit`,
//! via un socket local dans `$XDG_RUNTIME_DIR`. Utile sous Wayland pour lier
//! un raccourci du bureau à `reader --toggle`.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::mpsc::Sender;

use anyhow::{Context, Result};

use crate::app::AppEvent;

pub fn socket_path() -> PathBuf {
    let name = "reader-tts.sock";
    let preferred = std::env::var_os("XDG_RUNTIME_DIR").map(|d| PathBuf::from(d).join(name));
    // Les chemins de socket Unix sont limités à ~108 octets.
    match preferred {
        Some(p) if p.as_os_str().len() < 100 => p,
        _ => {
            let user = std::env::var("USER").unwrap_or_default();
            PathBuf::from("/tmp").join(format!("reader-tts-{user}.sock"))
        }
    }
}

/// Envoie une commande (« toggle », « quit ») à l'instance en cours.
pub fn send(command: &str) -> Result<()> {
    let mut s = UnixStream::connect(socket_path()).context("Reader n'est pas lancé")?;
    writeln!(s, "{command}")?;
    Ok(())
}

/// Résultat de la tentative de prise du socket.
pub enum Listen {
    Started,
    AlreadyRunning,
}

/// Écoute les commandes des autres processus. Si une instance tourne déjà, ne fait rien.
pub fn listen(tx: Sender<AppEvent>) -> Result<Listen> {
    let path = socket_path();
    let listener = match UnixListener::bind(&path) {
        Ok(l) => l,
        Err(_) if UnixStream::connect(&path).is_ok() => return Ok(Listen::AlreadyRunning),
        Err(_) => {
            // Socket orphelin d'une instance plantée : on le remplace.
            let _ = std::fs::remove_file(&path);
            UnixListener::bind(&path).context("création du socket de commande")?
        }
    };
    std::thread::Builder::new().name("ipc".into()).spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut line = String::new();
            if BufReader::new(stream).read_line(&mut line).is_err() {
                continue;
            }
            let event = match line.trim() {
                "toggle" => AppEvent::Hotkey,
                "quit" => AppEvent::Menu("quit".into()),
                _ => continue,
            };
            if tx.send(event).is_err() {
                break;
            }
        }
    })?;
    Ok(Listen::Started)
}

pub fn cleanup() {
    let _ = std::fs::remove_file(socket_path());
}
