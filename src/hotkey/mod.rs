//! Raccourci clavier global.
//!
//! La logique de détection est commune (`chord`) ; chaque plateforme se contente
//! de traduire ses événements clavier en [`chord::Key`] et de les lui transmettre.

pub mod chord;

#[cfg(target_os = "linux")]
pub mod evdev;
#[cfg(target_os = "linux")]
pub mod portal;
#[cfg(windows)]
pub mod windows;
#[cfg(target_os = "linux")]
pub mod x11;

use std::sync::{Arc, Mutex};

/// Détecteur partagé entre le thread qui écoute le clavier et l'application
/// (qui le reconfigure quand on change de raccourci).
pub type SharedDetector = Arc<Mutex<chord::ChordDetector>>;

/// Démarre l'écoute du raccourci sous Linux selon le réglage, et renvoie une phrase
/// décrivant ce qui est actif (affichée dans le menu).
#[cfg(target_os = "linux")]
pub fn start_linux(
    backend: crate::settings::LinuxBackend,
    detector: SharedDetector,
    tx: std::sync::mpsc::Sender<crate::app::AppEvent>,
) -> String {
    use crate::settings::LinuxBackend as B;

    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some()
        || std::env::var("XDG_SESSION_TYPE").is_ok_and(|t| t.eq_ignore_ascii_case("wayland"));
    let label = detector.lock().unwrap().chord().to_label();
    let fallback = "Raccourci : aucun, voir le README (reader --toggle)".to_string();

    let try_x11 = || match x11::spawn(detector.clone(), tx.clone()) {
        Ok(()) => Some(format!("Raccourci : {label} (X11)")),
        Err(e) => {
            log::warn!("Écoute X11 impossible : {e:#}");
            None
        }
    };
    let try_evdev = || match evdev::spawn(detector.clone(), tx.clone()) {
        Ok(n) => Some(format!("Raccourci : {label} (evdev, {n} clavier(s))")),
        Err(e) => {
            log::info!("evdev indisponible : {e:#}");
            None
        }
    };
    let try_portal = || {
        let trigger = detector.lock().unwrap().chord().to_portal_trigger();
        portal::spawn(trigger, tx.clone());
        Some("Raccourci : géré par le bureau (portail)".to_string())
    };

    let status = match backend {
        B::None => None,
        B::X11 => try_x11(),
        B::Evdev => try_evdev(),
        B::Portal => try_portal(),
        B::Auto if !wayland => try_x11(),
        B::Auto => try_evdev().or_else(try_portal),
    };
    status.unwrap_or(fallback)
}
