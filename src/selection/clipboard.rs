//! Windows : sauvegarde et restauration **complète** du presse-papier.
//!
//! Pour lire une sélection par Ctrl+C sans rien perdre, on copie d'abord tous les
//! formats présents (texte, HTML, RTF, images DIB/PNG, fichiers CF_HDROP, métafichiers…),
//! puis on les remet à l'identique une fois le texte récupéré.

use std::thread::sleep;
use std::time::Duration;

use anyhow::{bail, Result};
use windows::core::w;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::Graphics::Gdi::{GetEnhMetaFileBits, SetEnhMetaFileBits, HENHMETAFILE};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData, GetClipboardSequenceNumber, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};

const CF_UNICODETEXT: u32 = 13;
const CF_ENHMETAFILE: u32 = 14;
/// Formats qui sont des handles GDI (pas de la mémoire) ou que Windows recrée lui-même
/// à partir des autres (CF_BITMAP depuis CF_DIB, CF_METAFILEPICT depuis CF_ENHMETAFILE…).
const SKIPPED: &[u32] = &[2 /* BITMAP */, 3 /* METAFILEPICT */, 9 /* PALETTE */, 0x80, 0x82, 0x83, 0x8E];

/// Presse-papier ouvert ; refermé automatiquement.
struct Open;

impl Open {
    fn new(owner: HWND) -> Result<Open> {
        // Une autre appli peut le tenir quelques millisecondes : on réessaie.
        for _ in 0..30 {
            if unsafe { OpenClipboard(Some(owner)) }.is_ok() {
                return Ok(Open);
            }
            sleep(Duration::from_millis(10));
        }
        bail!("presse-papier occupé par une autre application")
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

pub fn sequence() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

/// Copie de tout le contenu du presse-papier.
pub struct Snapshot {
    formats: Vec<(u32, Vec<u8>)>,
}

impl Snapshot {
    pub fn take(owner: HWND) -> Result<Snapshot> {
        let _open = Open::new(owner)?;
        let mut formats = Vec::new();
        let mut fmt = 0;
        loop {
            fmt = unsafe { EnumClipboardFormats(fmt) };
            if fmt == 0 {
                break;
            }
            if SKIPPED.contains(&fmt) {
                continue;
            }
            let Ok(handle) = (unsafe { GetClipboardData(fmt) }) else { continue };
            let data = if fmt == CF_ENHMETAFILE { emf_bytes(handle) } else { global_bytes(handle) };
            if let Some(data) = data {
                formats.push((fmt, data));
            }
        }
        Ok(Snapshot { formats })
    }

    pub fn is_empty(&self) -> bool {
        self.formats.is_empty()
    }

    /// Remet le contenu sauvegardé. Le contenu restauré est exclu de l'historique
    /// du presse-papier (Win+V) pour ne pas créer de doublon.
    pub fn restore(&self, owner: HWND) -> Result<()> {
        let _open = Open::new(owner)?;
        unsafe { EmptyClipboard()? };
        for (fmt, data) in &self.formats {
            if *fmt == CF_ENHMETAFILE {
                let emf = unsafe { SetEnhMetaFileBits(data) };
                if !emf.is_invalid() {
                    let _ = unsafe { SetClipboardData(*fmt, Some(HANDLE(emf.0))) };
                }
            } else {
                set_global(*fmt, data);
            }
        }
        if !self.formats.is_empty() {
            let no_history = unsafe { RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing")) };
            set_global(no_history, &[0]);
        }
        Ok(())
    }

    #[cfg(test)]
    fn get(&self, fmt: u32) -> Option<&[u8]> {
        self.formats.iter().find(|(f, _)| *f == fmt).map(|(_, d)| d.as_slice())
    }
}

fn global_bytes(handle: HANDLE) -> Option<Vec<u8>> {
    unsafe {
        let global = HGLOBAL(handle.0);
        let size = GlobalSize(global);
        let ptr = GlobalLock(global) as *const u8;
        if ptr.is_null() {
            return None;
        }
        let data = std::slice::from_raw_parts(ptr, size).to_vec();
        let _ = GlobalUnlock(global);
        Some(data)
    }
}

fn emf_bytes(handle: HANDLE) -> Option<Vec<u8>> {
    unsafe {
        let emf = HENHMETAFILE(handle.0);
        let size = GetEnhMetaFileBits(emf, None);
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        GetEnhMetaFileBits(emf, Some(&mut data));
        Some(data)
    }
}

/// Place des octets dans le presse-papier (déjà ouvert) sous ce format.
fn set_global(fmt: u32, data: &[u8]) {
    unsafe {
        let Ok(global) = GlobalAlloc(GMEM_MOVEABLE, data.len().max(1)) else { return };
        let ptr = GlobalLock(global) as *mut u8;
        if ptr.is_null() {
            let _ = GlobalFree(Some(global));
            return;
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), ptr, data.len());
        let _ = GlobalUnlock(global);
        // En cas de succès, la mémoire appartient désormais au système.
        if SetClipboardData(fmt, Some(HANDLE(global.0))).is_err() {
            let _ = GlobalFree(Some(global));
        }
    }
}

/// Lit le texte Unicode du presse-papier.
pub fn read_text(owner: HWND) -> Result<Option<String>> {
    let _open = Open::new(owner)?;
    let Ok(handle) = (unsafe { GetClipboardData(CF_UNICODETEXT) }) else { return Ok(None) };
    Ok(global_bytes(handle).map(|bytes| utf16_to_string(&bytes)))
}

/// Remplace le contenu du presse-papier par un texte.
pub fn write_text(owner: HWND, text: &str) -> Result<()> {
    let _open = Open::new(owner)?;
    unsafe { EmptyClipboard()? };
    let wide: Vec<u8> = text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
    set_global(CF_UNICODETEXT, &wide);
    Ok(())
}

/// Octets UTF-16LE (terminés par un zéro) → String.
pub fn utf16_to_string(bytes: &[u8]) -> String {
    let units: Vec<u16> =
        bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&u| u != 0).collect();
    String::from_utf16_lossy(&units)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::selection::windows::message_window;

    #[test]
    fn utf16_decoding() {
        let bytes: Vec<u8> = "Été €".encode_utf16().chain([0, 65]).flat_map(u16::to_le_bytes).collect();
        assert_eq!(utf16_to_string(&bytes), "Été €");
    }

    /// Simule le scénario réel : presse-papier de l'utilisateur (texte + format privé
    /// binaire), « copie » de la sélection, puis restauration à l'identique.
    #[test]
    fn snapshot_and_restore_roundtrip() {
        let owner = message_window().expect("fenêtre");
        let custom = unsafe { RegisterClipboardFormatW(w!("Reader.Test.Binary")) };
        let blob: Vec<u8> = (0..=255u8).cycle().take(5000).collect();
        {
            let _open = Open::new(owner).unwrap();
            unsafe { EmptyClipboard().unwrap() };
            let wide: Vec<u8> = "contenu d'origine 😀".encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
            set_global(CF_UNICODETEXT, &wide);
            set_global(custom, &blob);
        }
        let before = Snapshot::take(owner).unwrap();
        assert!(!before.is_empty());

        let seq = sequence();
        write_text(owner, "texte sélectionné").unwrap();
        assert_ne!(sequence(), seq);
        assert_eq!(read_text(owner).unwrap().as_deref(), Some("texte sélectionné"));

        before.restore(owner).unwrap();
        assert_eq!(read_text(owner).unwrap().as_deref(), Some("contenu d'origine 😀"));
        let after = Snapshot::take(owner).unwrap();
        assert_eq!(&after.get(custom).unwrap()[..blob.len()], &blob[..]);
    }
}
