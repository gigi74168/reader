//! Démarrage sous Windows.
//!
//! Le thread principal installe le hook clavier et l'icône, puis pompe les messages
//! Win32 (obligatoire pour les deux). Le travail (lecture de la sélection, synthèse)
//! se fait dans un thread à part, qui demande au thread principal de redessiner
//! le menu via une fenêtre invisible.

use std::cell::RefCell;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

use anyhow::Result;
use windows::core::w;
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, PostMessageW, PostQuitMessage, RegisterClassW,
    TranslateMessage, HWND_MESSAGE, MSG, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WNDCLASSW,
};

use std::sync::atomic::Ordering;
use std::sync::mpsc::Sender;
use std::sync::OnceLock;

use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::UI::WindowsAndMessaging::WM_COPYDATA;

use crate::app::{AppEvent, Core};
use crate::gui::protocol::Command;
use crate::hotkey::chord::{Chord, ChordDetector};
use crate::hotkey::windows::Hook;
use crate::selection::windows::WinSelection;
use crate::settings::{self, Settings};
use crate::speaker::SPEAKING;
use crate::tray::windows::Tray;
use crate::tray::{self, Entry};

const WM_REFRESH_MENU: u32 = WM_APP + 1;
const WM_EXIT: u32 = WM_APP + 2;

thread_local! {
    static TRAY: RefCell<Option<Tray>> = const { RefCell::new(None) };
}
static PENDING_MENU: Mutex<Vec<Entry>> = Mutex::new(Vec::new());

/// Canal vers l'appli, pour les commandes reçues de la fenêtre de réglages (WM_COPYDATA).
static COMMANDS: OnceLock<Sender<AppEvent>> = OnceLock::new();

/// Lance l'appli. `background` : sans ouvrir la fenêtre de réglages
/// (lancement à l'ouverture de session).
pub fn run(background: bool) -> Result<()> {
    // Instance unique. Relancer Reader (menu Démarrer…) ouvre simplement la fenêtre.
    let _mutex = unsafe { CreateMutexW(None, true, w!("Local\\Reader-TTS-instance"))? };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        log::info!("Reader est déjà lancé");
        if !background {
            crate::gui::open_window();
        }
        return Ok(());
    }

    let (tx, rx) = mpsc::channel();
    let _ = COMMANDS.set(tx.clone());
    // Met à jour la valeur de démarrage automatique (ajout de --background depuis la 0.2.0,
    // ou nouvel emplacement de l'exe après une mise à jour).
    if crate::autostart::is_enabled() {
        if let Err(e) = crate::autostart::set_enabled(true) {
            log::warn!("Mise à jour du démarrage automatique impossible : {e:#}");
        }
    }
    let path = settings::settings_path();
    let settings = Settings::load(&path);
    let chord = Chord::parse(&settings.hotkey).expect("raccourci validé par sanitize()");
    let detector = Arc::new(Mutex::new(ChordDetector::new(chord)));
    let status = format!("Raccourci : {}", chord.to_label());

    let _hook = Hook::install(detector.clone(), tx.clone())?;
    let notify = notify_window()?;
    let tray = Tray::new(&tray::build_compact(), tx)?;
    TRAY.with(|t| *t.borrow_mut() = Some(tray));
    if !background {
        crate::gui::open_window();
    }

    // HWND n'est pas Send : on transmet sa valeur brute au thread de travail.
    let notify_raw = notify.0 as isize;
    std::thread::Builder::new().name("worker".into()).spawn(move || {
        let notify = HWND(notify_raw as *mut _);
        match WinSelection::new() {
            Ok(selection) => {
                let mut core = Core::new(settings, path, selection, detector);
                core.status = status;
                core.run(rx, |entries| {
                    *PENDING_MENU.lock().unwrap() = entries;
                    let _ = unsafe { PostMessageW(Some(notify), WM_REFRESH_MENU, WPARAM(0), LPARAM(0)) };
                });
            }
            Err(e) => log::error!("Initialisation impossible : {e:#}"),
        }
        let _ = unsafe { PostMessageW(Some(notify), WM_EXIT, WPARAM(0), LPARAM(0)) };
    })?;

    // Boucle de messages : fait vivre le hook clavier et l'icône.
    let mut msg = MSG::default();
    while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    TRAY.with(|t| t.borrow_mut().take()); // retire l'icône
    Ok(())
}

unsafe extern "system" fn notify_proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_COPYDATA => LRESULT(unsafe { on_copydata(l) }),
        WM_REFRESH_MENU => {
            let entries = std::mem::take(&mut *PENDING_MENU.lock().unwrap());
            TRAY.with(|t| {
                if let Some(tray) = t.borrow().as_ref() {
                    tray.set_entries(&entries);
                }
            });
            LRESULT(0)
        }
        WM_EXIT => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(h, msg, w, l) },
    }
}

/// Commande envoyée par la fenêtre de réglages ou par `reader --toggle`.
/// Pour « status », renvoie 1 si une lecture est en cours.
unsafe fn on_copydata(l: LPARAM) -> isize {
    let data = unsafe { &*(l.0 as *const COPYDATASTRUCT) };
    if data.dwData != crate::gui::COPYDATA_MAGIC || data.lpData.is_null() {
        return 0;
    }
    let bytes = unsafe { std::slice::from_raw_parts(data.lpData as *const u8, data.cbData as usize) };
    let Some(command) = Command::decode(&String::from_utf8_lossy(bytes)) else { return 0 };
    let event = match command {
        Command::Status => return isize::from(SPEAKING.load(Ordering::SeqCst)),
        Command::Reload => AppEvent::Reload,
        Command::Stop => AppEvent::Stop,
        Command::Toggle => AppEvent::Hotkey,
        Command::Test { voice, text } => AppEvent::Test { voice, text },
    };
    if let Some(tx) = COMMANDS.get() {
        let _ = tx.send(event);
    }
    1
}

fn notify_window() -> Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let class = w!("ReaderNotify");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(notify_proc),
            hInstance: instance.into(),
            lpszClassName: class,
            ..Default::default()
        };
        RegisterClassW(&wc);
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
