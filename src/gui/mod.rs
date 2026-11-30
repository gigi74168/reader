//! Fenêtre de réglages (Windows) : une page HTML affichée par WebView2.
//!
//! Elle tourne dans un processus à part (`reader.exe --settings`) : elle ne consomme
//! de la mémoire que lorsqu'elle est ouverte. Elle lit et écrit `settings.json`, puis
//! prévient l'appli principale par un message `WM_COPYDATA` envoyé à sa fenêtre
//! invisible « ReaderNotify ».

pub mod protocol;

#[cfg(windows)]
pub use win::{open_window, run, send_to_main, COPYDATA_MAGIC};

#[cfg(windows)]
mod win {
    use std::borrow::Cow;

    use anyhow::{Context, Result};
    use tao::dpi::LogicalSize;
    use tao::event::{Event, WindowEvent};
    use tao::event_loop::{ControlFlow, EventLoopBuilder};
    use tao::window::{Icon, WindowBuilder};
    use windows::core::{w, HSTRING};
    use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, WPARAM};
    use windows::Win32::System::DataExchange::COPYDATASTRUCT;
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, FindWindowW, MessageBoxW, SendMessageTimeoutW, SetForegroundWindow, ShowWindow, HWND_MESSAGE,
        MB_ICONERROR, MB_OK, SMTO_ABORTIFHUNG, SW_RESTORE, WM_COPYDATA,
    };
    use wry::http::{header::CONTENT_TYPE, Request, Response};
    use wry::{WebContext, WebViewBuilder};

    use super::protocol::{self, Command, Env, Session};
    use crate::settings;

    const TITLE: &str = "Réglages de Reader";
    /// Signature des messages WM_COPYDATA de Reader (« READ »).
    pub const COPYDATA_MAGIC: usize = 0x5245_4144;

    /// Envoie une commande à l'appli principale. `None` si elle ne tourne pas.
    pub fn send_to_main(command: &Command) -> Option<isize> {
        unsafe {
            let hwnd = FindWindowExW(Some(HWND_MESSAGE), None, w!("ReaderNotify"), None).ok()?;
            let text = command.encode();
            let data =
                COPYDATASTRUCT { dwData: COPYDATA_MAGIC, cbData: text.len() as u32, lpData: text.as_ptr() as *mut _ };
            let mut result = 0usize;
            let ok = SendMessageTimeoutW(
                hwnd,
                WM_COPYDATA,
                WPARAM(0),
                LPARAM(&data as *const _ as isize),
                SMTO_ABORTIFHUNG,
                2000,
                Some(&mut result),
            );
            (ok.0 != 0).then_some(result as isize)
        }
    }

    /// Ouvre la fenêtre de réglages dans un nouveau processus (sans bloquer).
    pub fn open_window() {
        match std::env::current_exe() {
            Ok(exe) => {
                if let Err(e) = std::process::Command::new(exe).arg("--settings").spawn() {
                    log::error!("Ouverture de la fenêtre impossible : {e}");
                }
            }
            Err(e) => log::error!("{e}"),
        }
    }

    /// Accès à Windows pour la session (envoi à l'appli principale, démarrage auto…).
    struct WinEnv;

    impl Env for WinEnv {
        fn send(&mut self, command: &Command) -> Option<isize> {
            send_to_main(command)
        }
        fn autostart(&self) -> bool {
            crate::autostart::is_enabled()
        }
        fn set_autostart(&mut self, on: bool) -> Result<()> {
            crate::autostart::set_enabled(on)
        }
        fn open(&mut self, what: &str) {
            let config = settings::config_dir();
            match what {
                "log" => open_path(&config.join("reader.log")),
                "licenses" => {
                    let dir = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("licenses")));
                    if let Some(dir) = dir.filter(|d| d.exists()) {
                        open_path(&dir);
                    }
                }
                _ => crate::app::open_folder(&config),
            }
        }
    }

    fn open_path(path: &std::path::Path) {
        let _ = std::process::Command::new("explorer").arg(path).spawn();
    }

    /// Fichiers de la page, intégrés au binaire.
    fn asset(path: &str) -> Option<(&'static [u8], &'static str)> {
        Some(match path {
            "/" | "/index.html" => (include_bytes!("ui/index.html"), "text/html; charset=utf-8"),
            "/app.css" => (include_bytes!("ui/app.css"), "text/css; charset=utf-8"),
            "/app.js" => (include_bytes!("ui/app.js"), "text/javascript; charset=utf-8"),
            "/icon.png" => (include_bytes!("../../assets/icon.png"), "image/png"),
            "/icons.js" => (include_bytes!("ui/icons.js"), "text/javascript; charset=utf-8"),
            "/fonts/regular.woff2" => (include_bytes!("../../assets/fonts/SNPro-Regular.woff2"), "font/woff2"),
            "/fonts/semibold.woff2" => (include_bytes!("../../assets/fonts/SNPro-Semibold.woff2"), "font/woff2"),
            "/fonts/bold.woff2" => (include_bytes!("../../assets/fonts/SNPro-Bold.woff2"), "font/woff2"),
            _ => return None,
        })
    }

    fn serve(request: Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
        match asset(request.uri().path()) {
            Some((body, mime)) => Response::builder().header(CONTENT_TYPE, mime).body(Cow::Borrowed(body)),
            None => Response::builder().status(404).body(Cow::Borrowed(&b""[..])),
        }
        .expect("réponse HTTP valide")
    }

    enum UserEvent {
        Message(String),
    }

    /// `reader --settings [--self-test]`
    pub fn run(self_test: bool) -> Result<()> {
        // Une seule fenêtre : si elle existe déjà, on la ramène au premier plan.
        let _mutex = unsafe { CreateMutexW(None, true, w!("Local\\Reader-TTS-settings"))? };
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            if let Ok(hwnd) = unsafe { FindWindowW(None, &HSTRING::from(TITLE)) } {
                bring_to_front(hwnd);
            }
            return Ok(());
        }
        // L'appli principale doit tourner pour les écoutes : on la démarre si besoin.
        if !self_test && send_to_main(&Command::Status).is_none() {
            if let Ok(exe) = std::env::current_exe() {
                let _ = std::process::Command::new(exe).arg("--background").spawn();
            }
        }
        if self_test {
            // Garde-fou pour la CI : la page doit se charger en moins de 30 s.
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_secs(30));
                eprintln!("Échec : la page ne s'est pas chargée");
                std::process::exit(2);
            });
        }

        let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
        let icon = Icon::from_rgba(crate::icon::RGBA_64.to_vec(), 64, 64).ok();
        let window = WindowBuilder::new()
            .with_title(TITLE)
            .with_inner_size(LogicalSize::new(480.0, 820.0))
            .with_min_inner_size(LogicalSize::new(400.0, 520.0))
            .with_window_icon(icon)
            .with_theme(None) // suit le thème de Windows
            .with_visible(false) // affichée une fois la page prête : pas de flash blanc
            .build(&event_loop)?;

        let data_dir = directories::BaseDirs::new()
            .map(|d| d.data_local_dir().join("Reader").join("WebView2"))
            .context("dossier local introuvable")?;
        let mut context = WebContext::new(Some(data_dir));
        let proxy = event_loop.create_proxy();
        let webview = WebViewBuilder::new_with_web_context(&mut context)
            .with_custom_protocol("reader".into(), |_id, request| serve(request))
            .with_url("http://reader.localhost/index.html")
            .with_ipc_handler(move |request: Request<String>| {
                let _ = proxy.send_event(UserEvent::Message(request.into_body()));
            })
            .with_devtools(cfg!(debug_assertions))
            .build(&window);
        let webview = match webview {
            Ok(w) => w,
            Err(e) => {
                webview2_missing(&e.to_string());
                return Err(e.into());
            }
        };

        let mut session = Session::new(settings::settings_path());
        let mut env = WinEnv;
        event_loop.run(move |event, _, control_flow| {
            *control_flow = ControlFlow::Wait;
            match event {
                Event::UserEvent(UserEvent::Message(json)) => {
                    let request: protocol::Request = match serde_json::from_str(&json) {
                        Ok(r) => r,
                        Err(e) => return log::warn!("Message de la page ignoré ({e}) : {json}"),
                    };
                    let first = request == protocol::Request::Init;
                    let state = session.handle(request, &mut env);
                    let payload = serde_json::to_string(&state).unwrap_or_default();
                    let _ = webview.evaluate_script(&format!("window.reader && window.reader.receive({payload});"));
                    if first {
                        if self_test {
                            println!("Fenêtre de réglages chargée : OK");
                            *control_flow = ControlFlow::Exit;
                        } else {
                            window.set_visible(true);
                            window.set_focus();
                        }
                    }
                }
                Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => *control_flow = ControlFlow::Exit,
                _ => {}
            }
        })
    }

    fn bring_to_front(hwnd: HWND) {
        unsafe {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
        }
    }

    fn webview2_missing(detail: &str) {
        let text = HSTRING::from(format!(
            "La fenêtre de réglages a besoin de Microsoft Edge WebView2, normalement inclus dans Windows 10 et 11.\n\n\
             Installe « WebView2 Runtime » depuis le site de Microsoft, puis réessaie.\n\nDétail : {detail}"
        ));
        unsafe {
            MessageBoxW(None, &text, w!("Reader"), MB_OK | MB_ICONERROR);
        }
    }
}
