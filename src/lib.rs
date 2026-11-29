//! Reader : lit à voix haute le texte sélectionné, avec une voix neuronale locale.

pub mod app;
pub mod autostart;
pub mod controller;
pub mod gui;
pub mod hotkey;
pub mod icon;
#[cfg(target_os = "linux")]
pub mod ipc;
pub mod platform;
pub mod selection;
pub mod settings;
pub mod speaker;
pub mod text;
pub mod tray;
pub mod tts;
