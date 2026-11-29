//! Récupération du texte sélectionné dans l'application active.

#[cfg(windows)]
pub mod clipboard;
#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(windows)]
pub mod windows;
