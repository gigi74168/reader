//! Icône de notification Linux (StatusNotifierItem via D-Bus).
//! Sous GNOME, il faut l'extension « AppIndicator » (incluse dans Ubuntu).

use std::sync::mpsc::Sender;

use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::{CheckmarkItem, StandardItem, SubMenu};
use ksni::MenuItem;

use super::Entry;
use crate::app::AppEvent;

pub struct ReaderTray {
    entries: Vec<Entry>,
    tx: Sender<AppEvent>,
}

impl ksni::Tray for ReaderTray {
    // Un clic gauche ouvre aussi le menu.
    const MENU_ON_ACTIVATE: bool = true;

    fn id(&self) -> String {
        "reader".into()
    }

    fn title(&self) -> String {
        "Reader".into()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        [(32, crate::icon::RGBA_32), (64, crate::icon::RGBA_64)]
            .into_iter()
            .map(|(size, rgba)| ksni::Icon {
                width: size,
                height: size,
                // RGBA → ARGB (ordre réseau)
                data: rgba.chunks_exact(4).flat_map(|p| [p[3], p[0], p[1], p[2]]).collect(),
            })
            .collect()
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip { title: "Reader".into(), description: "Lecture à voix haute".into(), ..Default::default() }
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        convert(&self.entries)
    }
}

fn convert(entries: &[Entry]) -> Vec<MenuItem<ReaderTray>> {
    entries
        .iter()
        .map(|e| match e {
            Entry::Item { id, label } => {
                let id = id.clone();
                StandardItem {
                    label: escape(label),
                    activate: Box::new(move |t: &mut ReaderTray| t.click(&id)),
                    ..Default::default()
                }
                .into()
            }
            Entry::Check { id, label, checked } => {
                let id = id.clone();
                CheckmarkItem {
                    label: escape(label),
                    checked: *checked,
                    activate: Box::new(move |t: &mut ReaderTray| t.click(&id)),
                    ..Default::default()
                }
                .into()
            }
            Entry::Sub { label, items } => {
                SubMenu { label: escape(label), submenu: convert(items), ..Default::default() }.into()
            }
            Entry::Info(text) => StandardItem { label: escape(text), enabled: false, ..Default::default() }.into(),
            Entry::Separator => MenuItem::Separator,
        })
        .collect()
}

/// Les « _ » servent d'accélérateurs dans les menus D-Bus : on les double.
fn escape(s: &str) -> String {
    s.replace('_', "__")
}

impl ReaderTray {
    fn click(&self, id: &str) {
        let _ = self.tx.send(AppEvent::Menu(id.to_string()));
    }
}

pub struct Tray {
    handle: Option<Handle<ReaderTray>>,
}

impl Tray {
    pub fn new(entries: Vec<Entry>, tx: Sender<AppEvent>) -> Tray {
        let handle = match (ReaderTray { entries, tx }).spawn() {
            Ok(h) => Some(h),
            Err(e) => {
                log::warn!(
                    "Icône de notification indisponible ({e}). Sous GNOME, installez l'extension « AppIndicator ». \
                     Quitter : reader --quit"
                );
                None
            }
        };
        Tray { handle }
    }

    pub fn set_entries(&self, entries: Vec<Entry>) {
        if let Some(h) = &self.handle {
            h.update(|t| t.entries = entries);
        }
    }
}
