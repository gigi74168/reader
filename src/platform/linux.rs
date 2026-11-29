//! Démarrage sous Linux.

use std::sync::mpsc;
use std::sync::{Arc, Mutex};

use anyhow::Result;

use crate::app::Core;
use crate::hotkey::{
    self,
    chord::{Chord, ChordDetector},
};
use crate::ipc::{self, Listen};
use crate::selection::linux::LinuxSelection;
use crate::settings::{self, Settings};
use crate::tray::linux::Tray;

pub fn run() -> Result<()> {
    let (tx, rx) = mpsc::channel();
    match ipc::listen(tx.clone()) {
        Ok(Listen::AlreadyRunning) => {
            log::info!("Reader est déjà lancé");
            return Ok(());
        }
        Ok(Listen::Started) => {}
        // Sans socket, l'appli marche quand même (seuls --toggle et --quit sont indisponibles).
        Err(e) => log::warn!("Commandes --toggle/--quit indisponibles : {e:#}"),
    }

    let path = settings::settings_path();
    let settings = Settings::load(&path);
    let chord = Chord::parse(&settings.hotkey).expect("raccourci validé par sanitize()");
    let detector = Arc::new(Mutex::new(ChordDetector::new(chord)));

    let status = hotkey::start_linux(settings.linux_backend, detector.clone(), tx.clone());
    log::info!("{status}");

    let selection = LinuxSelection { clipboard_fallback: settings.clipboard_fallback };
    let mut core = Core::new(settings, path, selection, detector);
    core.status = status;

    let tray = Tray::new(core.menu(), tx);
    core.run(rx, |entries| tray.set_entries(entries));

    ipc::cleanup();
    Ok(())
}
