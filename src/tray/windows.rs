//! Icône de notification Windows (crate tray-icon / muda).

use std::sync::mpsc::Sender;

use anyhow::Result;
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use super::Entry;
use crate::app::AppEvent;

pub struct Tray {
    icon: TrayIcon,
}

impl Tray {
    /// À créer sur le thread qui pompe les messages Win32.
    pub fn new(entries: &[Entry], tx: Sender<AppEvent>) -> Result<Tray> {
        // Sender est Sync : on peut le partager tel quel avec le gestionnaire d'événements.
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
            let _ = tx.send(AppEvent::Menu(e.id.0.clone()));
        })));
        // Clic gauche sur l'icône : fenêtre de réglages. Clic droit : petit menu.
        TrayIconEvent::set_event_handler(Some(|e: TrayIconEvent| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                crate::gui::open_window();
            }
        }));
        let icon = TrayIconBuilder::new()
            .with_tooltip("Reader : lecture à voix haute")
            .with_icon(Icon::from_rgba(crate::icon::RGBA_32.to_vec(), 32, 32)?)
            .with_menu(Box::new(build_menu(entries)?))
            .with_menu_on_left_click(false)
            .build()?;
        Ok(Tray { icon })
    }

    pub fn set_entries(&self, entries: &[Entry]) {
        match build_menu(entries) {
            Ok(menu) => self.icon.set_menu(Some(Box::new(menu))),
            Err(e) => log::error!("Menu : {e}"),
        }
    }
}

/// Parent commun à `Menu` et `Submenu`.
enum Parent<'a> {
    Menu(&'a Menu),
    Sub(&'a Submenu),
}

impl Parent<'_> {
    fn append(&self, item: &dyn tray_icon::menu::IsMenuItem) -> tray_icon::menu::Result<()> {
        match self {
            Parent::Menu(m) => m.append(item),
            Parent::Sub(s) => s.append(item),
        }
    }
}

fn build_menu(entries: &[Entry]) -> Result<Menu> {
    let menu = Menu::new();
    add(&Parent::Menu(&menu), entries)?;
    Ok(menu)
}

fn add(parent: &Parent, entries: &[Entry]) -> Result<()> {
    for e in entries {
        match e {
            Entry::Item { id, label } => parent.append(&MenuItem::with_id(id.as_str(), label, true, None))?,
            Entry::Check { id, label, checked } => {
                parent.append(&CheckMenuItem::with_id(id.as_str(), label, true, *checked, None))?
            }
            Entry::Sub { label, items } => {
                let sub = Submenu::new(label, true);
                add(&Parent::Sub(&sub), items)?;
                parent.append(&sub)?;
            }
            Entry::Info(text) => parent.append(&MenuItem::new(text, false, None))?,
            Entry::Separator => parent.append(&PredefinedMenuItem::separator())?,
        }
    }
    Ok(())
}
