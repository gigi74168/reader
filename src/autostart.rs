//! Lancement automatique à l'ouverture de session.
//! - Windows : valeur « Reader » dans `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`
//!   (la même que celle écrite par l'installeur) ;
//! - Linux : fichier `~/.config/autostart/reader.desktop`.

use anyhow::Result;
use std::path::{Path, PathBuf};

/// Chemin de l'exécutable à lancer (sous AppImage : le fichier .AppImage lui-même).
pub fn exe_path() -> PathBuf {
    if let Some(appimage) = std::env::var_os("APPIMAGE") {
        return PathBuf::from(appimage);
    }
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from("reader"))
}

/// Contenu du fichier .desktop de démarrage automatique (Linux).
pub fn desktop_entry(exe: &Path) -> String {
    let exe = exe.to_string_lossy();
    // Les espaces et guillemets doivent être protégés dans la clé Exec.
    let quoted = if exe.contains([' ', '"', '\\']) {
        format!("\"{}\"", exe.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        exe.into_owned()
    };
    format!(
        "[Desktop Entry]\nType=Application\nName=Reader\nComment=Lit à voix haute le texte sélectionné\n\
         Exec={quoted}\nIcon=io.github.gigi74168.Reader\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
    )
}

/// Valeur de registre Run (Windows) : chemin entre guillemets, sans fenêtre au démarrage.
pub fn run_value(exe: &Path) -> String {
    format!("\"{}\" --background", exe.display())
}

#[cfg(target_os = "linux")]
fn autostart_file() -> PathBuf {
    directories::BaseDirs::new()
        .map(|d| d.config_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from(".config"))
        .join("autostart")
        .join("reader.desktop")
}

#[cfg(target_os = "linux")]
pub fn is_enabled() -> bool {
    std::fs::read_to_string(autostart_file()).is_ok_and(|s| !s.contains("Hidden=true"))
}

#[cfg(target_os = "linux")]
pub fn set_enabled(on: bool) -> Result<()> {
    let file = autostart_file();
    if on {
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&file, desktop_entry(&exe_path()))?;
    } else if file.exists() {
        std::fs::remove_file(&file)?;
    }
    Ok(())
}

#[cfg(windows)]
mod win {
    use super::*;
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::System::Registry::{
        RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
    };

    const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    const VALUE: PCWSTR = w!("Reader");

    pub fn is_enabled() -> bool {
        let mut size = 0u32;
        unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN_KEY, VALUE, RRF_RT_REG_SZ, None, None, Some(&mut size)).is_ok() }
    }

    pub fn set_enabled(on: bool) -> Result<()> {
        unsafe {
            if on {
                let value = HSTRING::from(run_value(&exe_path()));
                let bytes = std::slice::from_raw_parts(value.as_ptr() as *const u8, (value.len() + 1) * 2);
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    RUN_KEY,
                    VALUE,
                    REG_SZ.0,
                    Some(bytes.as_ptr() as _),
                    bytes.len() as u32,
                )
                .ok()?;
            } else if is_enabled() {
                RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, VALUE).ok()?;
            }
        }
        Ok(())
    }
}

#[cfg(windows)]
pub use win::{is_enabled, set_enabled};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_entry_is_valid() {
        let e = desktop_entry(Path::new("/opt/reader/reader"));
        assert!(e.starts_with("[Desktop Entry]\n"));
        assert!(e.contains("\nExec=/opt/reader/reader\n"));
        assert!(e.contains("Type=Application"));
    }

    #[test]
    fn desktop_entry_quotes_spaces() {
        let e = desktop_entry(Path::new("/home/moi/Mes Applis/Reader.AppImage"));
        assert!(e.contains("Exec=\"/home/moi/Mes Applis/Reader.AppImage\"\n"));
    }

    #[test]
    fn run_value_is_quoted() {
        assert_eq!(
            run_value(Path::new(r"C:\Program Files\Reader\reader.exe")),
            r#""C:\Program Files\Reader\reader.exe" --background"#
        );
    }
}
