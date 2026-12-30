//! The program `ornis-tray`: without arguments it shows the icon for as long as the session of the person lasts; `open`, which
//! the launcher runs, opens the page of the pause at once.
#![forbid(unsafe_code)]
// On Windows it has no window of text.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::process::ExitCode;

/// There is no console to open yet, or no desktop.
#[cfg(any(target_os = "linux", windows))]
const FAILED: u8 = 1;
/// The arguments are wrong, or this system has no icon (INS-1.7).
const WRONG: u8 = 2;

/// Do what `arguments` ask on `computer`, whose persons read `language` and whose desktop `connect` gives.
#[cfg(any(target_os = "linux", windows))]
fn run_on<D: ornis_tray::Desktop>(
    arguments: &[String],
    computer: &dyn ornis_tray::Computer,
    language: ornis_catalog::Language,
    connect: impl FnOnce() -> Result<D, ornis_tray::IconError>,
) -> u8 {
    match arguments {
        [] => {
            let catalogs = ornis_catalog::Catalogs::read().ok();
            let catalog = catalogs.as_ref().and_then(|catalogs| catalogs.of(language));
            let (Some(catalog), Ok(mut desktop)) = (catalog, connect()) else {
                return FAILED;
            };
            // It ends with the session, which is no failure.
            ornis_tray::follow(&mut desktop, computer, catalog);
            0
        }
        [command] if command == "open" => {
            if ornis_tray::open(computer) {
                0
            } else {
                FAILED
            }
        }
        _ => WRONG,
    }
}

#[cfg(target_os = "linux")]
fn run(arguments: &[String]) -> u8 {
    let Ok(computer) = ornis_tray::LinuxComputer::new() else {
        return FAILED;
    };
    let language = ornis_catalog::Language::of_environment(|name| std::env::var(name).ok());
    run_on(arguments, &computer, language, ornis_tray::LinuxDesktop::connect)
}

#[cfg(windows)]
fn run(arguments: &[String]) -> u8 {
    let language = ornis_catalog::Language::of_windows_identifier(ornis_windows::user_interface_language());
    let connect = ornis_tray::WindowsDesktop::connect;
    run_on(arguments, &ornis_tray::WindowsComputer, language, connect)
}

#[cfg(not(any(target_os = "linux", windows)))]
fn run(_arguments: &[String]) -> u8 {
    WRONG
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(run(&arguments))
}
