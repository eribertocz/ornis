//! The program `ornis-tray`: without arguments it shows the icon for as long as the session of the person lasts; `open`, which
//! the launcher runs, opens the page of the pause at once.
#![forbid(unsafe_code)]

use std::process::ExitCode;

/// There is no console to open yet, or no desktop.
#[cfg(target_os = "linux")]
const FAILED: u8 = 1;
/// The arguments are wrong, or this system has no icon (INS-1.7).
const WRONG: u8 = 2;

#[cfg(target_os = "linux")]
fn run(arguments: &[String]) -> u8 {
    use ornis_catalog::{Catalogs, Language};
    use ornis_tray::{LinuxComputer, LinuxDesktop, follow, open};
    let Ok(computer) = LinuxComputer::new() else {
        return FAILED;
    };
    match arguments {
        [] => {
            let language = Language::of_environment(|name| std::env::var(name).ok());
            let catalogs = Catalogs::read().ok();
            let catalog = catalogs.as_ref().and_then(|catalogs| catalogs.of(language));
            let (Some(catalog), Ok(mut desktop)) = (catalog, LinuxDesktop::connect()) else {
                return FAILED;
            };
            // It ends with the session, which is no failure.
            follow(&mut desktop, &computer, catalog);
            0
        }
        [command] if command == "open" => {
            if open(&computer) {
                0
            } else {
                FAILED
            }
        }
        _ => WRONG,
    }
}

#[cfg(not(target_os = "linux"))]
fn run(_arguments: &[String]) -> u8 {
    WRONG
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(run(&arguments))
}
