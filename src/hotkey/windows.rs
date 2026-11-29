//! Windows : hook clavier bas niveau (WH_KEYBOARD_LL).
//!
//! Le hook voit passer chaque touche et la transmet au détecteur. Il appelle
//! **toujours** `CallNextHookEx`, sauf pour la touche ordinaire d'un raccourci de la
//! forme « Ctrl+Alt+Space ». Un raccourci fait seulement de modificateurs (AltGr+Shift)
//! ne bloque donc jamais rien : @, # et € restent utilisables normalement.
//!
//! Particularités gérées :
//! - AltGr envoie un faux « Ctrl gauche » (scancode 0x21D) juste avant « Alt droit » :
//!   on l'ignore, sinon AltGr serait vu comme Ctrl+AltGr ;
//! - les touches simulées (dont notre propre Ctrl+C) sont ignorées (LLKHF_INJECTED).

use std::sync::mpsc::Sender;
use std::sync::OnceLock;

use anyhow::Result;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, SetWindowsHookExW, UnhookWindowsHookEx, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, LLKHF_INJECTED,
    WH_KEYBOARD_LL, WM_KEYDOWN, WM_SYSKEYDOWN,
};

use super::chord::Key;
use super::SharedDetector;
use crate::app::AppEvent;

struct HookState {
    detector: SharedDetector,
    tx: Sender<AppEvent>,
}

static STATE: OnceLock<HookState> = OnceLock::new();

/// Traduit un code de touche virtuelle en touche logique.
pub fn key_from_vk(vk: u32) -> Key {
    match vk {
        0x10 | 0xA0 | 0xA1 => Key::Shift,
        0x11 | 0xA2 | 0xA3 => Key::Ctrl,
        0x12 | 0xA4 => Key::Alt,
        0xA5 => Key::AltGr, // Alt droit
        0x5B | 0x5C => Key::Super,
        0x20 => Key::Space,
        0x30..=0x39 | 0x41..=0x5A => Key::Char(char::from_u32(vk).unwrap_or('?')),
        0x70..=0x87 => Key::F((vk - 0x70 + 1) as u8),
        _ => Key::Other,
    }
}

/// Faux Ctrl gauche émis par AltGr : scancode 0x21D (0x1D avec le bit 0x200).
fn is_altgr_phantom_ctrl(vk: u32, scan: u32) -> bool {
    vk == 0xA2 && scan & 0x200 != 0
}

/// Installe le hook. Doit être appelé sur un thread qui pompe les messages Win32.
pub struct Hook(HHOOK);

impl Hook {
    pub fn install(detector: SharedDetector, tx: Sender<AppEvent>) -> Result<Hook> {
        let _ = STATE.set(HookState { detector, tx });
        unsafe {
            let module = GetModuleHandleW(None)?;
            let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), Some(module.into()), 0)?;
            Ok(Hook(hook))
        }
    }
}

impl Drop for Hook {
    fn drop(&mut self) {
        unsafe {
            let _ = UnhookWindowsHookEx(self.0);
        }
    }
}

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let kb = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let injected = kb.flags.0 & LLKHF_INJECTED.0 != 0;
        if let (false, false, Some(state)) = (injected, is_altgr_phantom_ctrl(kb.vkCode, kb.scanCode), STATE.get()) {
            let pressed = matches!(wparam.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
            // try_lock : le hook ne doit jamais attendre (Windows le désactiverait).
            if let Ok(mut detector) = state.detector.try_lock() {
                let action = detector.on_event(key_from_vk(kb.vkCode), pressed, u64::from(kb.time));
                if action.fire {
                    let _ = state.tx.send(AppEvent::Hotkey);
                }
                if action.swallow {
                    return LRESULT(1);
                }
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn virtual_keys() {
        assert_eq!(key_from_vk(0xA5), Key::AltGr);
        assert_eq!(key_from_vk(0xA0), Key::Shift);
        assert_eq!(key_from_vk(0xA2), Key::Ctrl);
        assert_eq!(key_from_vk(0x41), Key::Char('A'));
        assert_eq!(key_from_vk(0x30), Key::Char('0'));
        assert_eq!(key_from_vk(0x70), Key::F(1));
        assert_eq!(key_from_vk(0x0D), Key::Other);
    }

    #[test]
    fn altgr_phantom_ctrl() {
        assert!(is_altgr_phantom_ctrl(0xA2, 0x21D));
        assert!(!is_altgr_phantom_ctrl(0xA2, 0x1D)); // vrai Ctrl gauche
        assert!(!is_altgr_phantom_ctrl(0xA5, 0x238));
    }
}
