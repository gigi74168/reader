//! Wayland : raccourci global via le portail XDG « GlobalShortcuts ».
//! Le bureau (GNOME 48+, KDE…) demande une confirmation la première fois et laisse
//! l'utilisateur choisir la combinaison. Un raccourci fait uniquement de
//! modificateurs (AltGr+Shift) n'est pas accepté par le portail.

use std::sync::mpsc::Sender;

use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut};
use futures_lite::StreamExt;

use crate::app::AppEvent;

pub const APP_ID: &str = "io.github.gigi74168.Reader";
const DEFAULT_TRIGGER: &str = "SHIFT+LOGO+l";

/// Lance l'enregistrement en arrière-plan (les erreurs sont seulement journalisées :
/// l'utilisateur peut toujours passer par `reader --toggle`).
pub fn spawn(trigger: Option<String>, tx: Sender<AppEvent>) {
    let _ = std::thread::Builder::new().name("portal".into()).spawn(move || {
        if let Err(e) = futures_lite::future::block_on(run(trigger, tx)) {
            log::warn!("Portail GlobalShortcuts indisponible : {e}");
        }
    });
}

async fn run(trigger: Option<String>, tx: Sender<AppEvent>) -> ashpd::Result<()> {
    // Hors Flatpak, le portail a besoin de connaître l'identifiant de l'appli.
    if let Ok(id) = APP_ID.parse() {
        if let Err(e) = ashpd::register_host_app(id).await {
            log::info!("Enregistrement de l'appli auprès du portail ignoré : {e}");
        }
    }
    let portal = GlobalShortcuts::new().await?;
    let session = portal.create_session(Default::default()).await?;
    let shortcut = NewShortcut::new("toggle", "Lire / arrêter le texte sélectionné")
        .preferred_trigger(trigger.as_deref().unwrap_or(DEFAULT_TRIGGER));
    portal.bind_shortcuts(&session, &[shortcut], None, Default::default()).await?.response()?;
    log::info!("Raccourci enregistré auprès du portail");

    let mut activated = portal.receive_activated().await?;
    while let Some(ev) = activated.next().await {
        if ev.shortcut_id() == "toggle" && tx.send(AppEvent::Hotkey).is_err() {
            break;
        }
    }
    Ok(())
}
