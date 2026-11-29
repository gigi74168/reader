// Pas de fenêtre de console sous Windows : l'appli vit dans la zone de notification.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::process::ExitCode;

const HELP: &str = "Reader — lit à voix haute le texte sélectionné.

Usage :
  reader                     lance l'appli (icône dans la zone de notification ; sous Windows, ouvre aussi les réglages)
  reader --background        lance l'appli sans ouvrir de fenêtre (démarrage de session)
  reader --settings          ouvre la fenêtre de réglages (Windows)
  reader --toggle            lit la sélection ou arrête la lecture (pour un raccourci du bureau)
  reader --quit              quitte l'instance en cours (Linux)
  reader --speak-test F.wav [--voice N] [--lang fr|en] [--text \"…\"]
                             synthétise un texte dans un fichier WAV, sans carte son
  reader --version";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        attach_console();
    }
    let result = match args.first().map(String::as_str) {
        #[cfg(windows)]
        None => {
            init_log();
            reader::platform::run(false)
        }
        #[cfg(windows)]
        Some("--background") => {
            init_log();
            reader::platform::run(true)
        }
        #[cfg(windows)]
        Some("--settings") => reader::gui::run(args.iter().any(|a| a == "--self-test")),
        #[cfg(windows)]
        Some("--toggle") => reader::gui::send_to_main(&reader::gui::protocol::Command::Toggle)
            .map(|_| ())
            .ok_or_else(|| anyhow::anyhow!("Reader n'est pas lancé")),
        #[cfg(not(windows))]
        None | Some("--background") => {
            init_log();
            reader::platform::run()
        }
        Some("--speak-test") => reader::app::speak_test(&args[1..]),
        #[cfg(target_os = "linux")]
        Some("--toggle") => reader::ipc::send("toggle"),
        #[cfg(target_os = "linux")]
        Some("--quit") => reader::ipc::send("quit"),
        Some("--version") => {
            println!("reader {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        _ => {
            println!("{HELP}");
            Ok(())
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Erreur : {e:#}");
            log::error!("{e:#}");
            ExitCode::FAILURE
        }
    }
}

/// Journal dans le dossier des réglages (reader.log), remis à zéro à chaque lancement.
fn init_log() {
    let dir = reader::settings::config_dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(file) = std::fs::File::create(dir.join("reader.log")) {
        let config = simplelog::ConfigBuilder::new().add_filter_ignore_str("zbus").build();
        let _ = simplelog::WriteLogger::init(log::LevelFilter::Info, config, file);
    }
    log::info!("Reader {} démarré", env!("CARGO_PKG_VERSION"));
}

/// Windows : réutilise la console du terminal parent pour afficher le résultat
/// des options en ligne de commande (l'exe n'a pas de console à lui).
fn attach_console() {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}
