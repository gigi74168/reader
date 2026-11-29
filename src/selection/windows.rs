//! Windows : récupération du texte sélectionné.
//!
//! 1. **UI Automation** (TextPattern) : lit la sélection sans toucher au presse-papier
//!    (Word, Bloc-notes, Edge/Chrome, champs de texte…) ;
//! 2. sinon **Ctrl+C simulé** : sauvegarde complète du presse-papier, copie, lecture du
//!    texte, puis restauration à l'identique. Si rien n'a été copié, la sélection est
//!    vide et on ne fait rien.
//!    Jamais dans un terminal, où Ctrl+C interromprait le programme en cours.

use std::thread::sleep;
use std::time::{Duration, Instant};

use anyhow::Result;
use windows::core::{w, Interface};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomation2, IUIAutomationTextPattern, UIA_TextPatternId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
    VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetClassNameW, GetForegroundWindow, RegisterClassW, HWND_MESSAGE, WINDOW_EX_STYLE,
    WINDOW_STYLE, WNDCLASSW,
};

use super::clipboard::{self, Snapshot};
use crate::controller::SelectionSource;

pub struct WinSelection {
    owner: HWND,
    uia: Option<IUIAutomation>,
}

impl WinSelection {
    /// À créer sur le thread qui fera les lectures (COM et fenêtre propriétaire y sont liés).
    pub fn new() -> Result<WinSelection> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let owner = message_window()?;
        let uia: Option<IUIAutomation> = unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.ok();
        if let Some(u2) = uia.as_ref().and_then(|u| u.cast::<IUIAutomation2>().ok()) {
            // Une appli figée ne doit pas bloquer la lecture.
            unsafe {
                let _ = u2.SetConnectionTimeout(400);
                let _ = u2.SetTransactionTimeout(400);
            }
        }
        Ok(WinSelection { owner, uia })
    }

    fn uia_selection(&self) -> Option<String> {
        let uia = self.uia.as_ref()?;
        unsafe {
            let element = uia.GetFocusedElement().ok()?;
            let pattern: IUIAutomationTextPattern = element.GetCurrentPatternAs(UIA_TextPatternId).ok()?;
            let ranges = pattern.GetSelection().ok()?;
            let mut text = String::new();
            for i in 0..ranges.Length().ok()? {
                let part = ranges.GetElement(i).ok()?.GetText(-1).ok()?.to_string();
                if !text.is_empty() {
                    text.push('\n');
                }
                text.push_str(&part);
            }
            Some(text)
        }
    }

    fn copy_selection(&self) -> Result<Option<String>> {
        let snapshot = Snapshot::take(self.owner)?;
        let before = clipboard::sequence();
        send_ctrl_c();

        // L'appli met parfois un peu de temps à remplir le presse-papier.
        let deadline = Instant::now() + Duration::from_millis(500);
        while clipboard::sequence() == before {
            if Instant::now() > deadline {
                return Ok(None); // rien de sélectionné : presse-papier intact
            }
            sleep(Duration::from_millis(10));
        }
        sleep(Duration::from_millis(40)); // laisse l'appli finir d'écrire tous ses formats
        let text = clipboard::read_text(self.owner);
        if let Err(e) = snapshot.restore(self.owner) {
            log::error!("Restauration du presse-papier impossible : {e:#}");
        }
        text
    }
}

impl SelectionSource for WinSelection {
    fn selected_text(&mut self) -> Result<Option<String>> {
        wait_modifiers_released();
        if let Some(text) = self.uia_selection().filter(|t| !t.trim().is_empty()) {
            log::info!("Sélection lue par UI Automation");
            return Ok(Some(text));
        }
        if foreground_is_terminal() {
            return Ok(None);
        }
        self.copy_selection()
    }
}

/// Attend que l'utilisateur ait relâché Ctrl, Alt, Shift et Windows (max 1,5 s),
/// pour que le Ctrl+C simulé ne devienne pas Ctrl+Alt+C.
fn wait_modifiers_released() {
    let deadline = Instant::now() + Duration::from_millis(1500);
    let held = || {
        [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN]
            .iter()
            .any(|vk| unsafe { GetAsyncKeyState(vk.0 as i32) } as u16 & 0x8000 != 0)
    };
    while held() && Instant::now() < deadline {
        sleep(Duration::from_millis(10));
    }
}

fn send_ctrl_c() {
    let key = |vk: VIRTUAL_KEY, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let c = VIRTUAL_KEY(b'C' as u16);
    let inputs = [key(VK_CONTROL, false), key(c, false), key(c, true), key(VK_CONTROL, true)];
    unsafe {
        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

/// Consoles et terminaux : Ctrl+C y enverrait une interruption au programme.
fn foreground_is_terminal() -> bool {
    let mut buf = [0u16; 128];
    let len = unsafe { GetClassNameW(GetForegroundWindow(), &mut buf) };
    let class = String::from_utf16_lossy(&buf[..len.max(0) as usize]);
    matches!(class.as_str(), "ConsoleWindowClass" | "CASCADIA_HOSTING_WINDOW_CLASS" | "mintty" | "VirtualConsoleClass")
}

/// Fenêtre invisible (« message-only ») servant de propriétaire au presse-papier.
pub fn message_window() -> Result<HWND> {
    unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        unsafe { DefWindowProcW(h, m, w, l) }
    }
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let class = w!("ReaderClipboardOwner");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: instance.into(),
            lpszClassName: class,
            ..Default::default()
        };
        RegisterClassW(&wc); // échoue sans conséquence si déjà enregistrée
        Ok(CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class,
            w!("Reader"),
            WINDOW_STYLE::default(),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(instance.into()),
            None,
        )?)
    }
}
