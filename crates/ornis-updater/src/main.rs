//! The program `ornis-updater`: `settle` and `serve`, which only the service manager runs, and
//! `install <folder>`, which the installer runs with the rights of the administrator of the computer.
#![forbid(unsafe_code)]

use ornis_catalog::{Catalogs, ErrorKey, ErrorMessage, Language};
use ornis_durable::{Log, StreamLog};
use ornis_findings::Version;
use ornis_random::{SystemRandomness, TaskIdentifier};
use ornis_updater::{
    COPIES, Leftovers, NEEDED_BYTES, Refusal, Settling, StagedRow, Updater, layout_here, platform_here, updater_here,
    verifier_here,
};
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

/// The operation failed.
const FAILED: u8 = 1;
/// The arguments are wrong, or this system has no office door.
const WRONG: u8 = 2;

/// The updater of this computer and the copies of its folder.
fn own(log: Arc<dyn Log>) -> Option<(Updater, Leftovers)> {
    let layout = layout_here().ok()?;
    let copies = Leftovers(layout.updater().join(COPIES));
    Some((updater_here(layout, log)?, copies))
}

/// The log of the service manager.
fn standard_log() -> Arc<dyn Log> {
    Arc::new(StreamLog::new(std::io::stdout()))
}

/// Install the first row from the folder `given` (INS-1.2, INS-1.3).
fn install(given: PathBuf) -> u8 {
    let version = Version::parse(env!("CARGO_PKG_VERSION"));
    let (Some((updater, copies)), Some(version), Some(platform)) = (own(standard_log()), version, platform_here())
    else {
        return WRONG;
    };
    let (verifier, trust) = verifier_here();
    let source = StagedRow {
        given,
        copies: copies.0,
        version,
        platform,
        verifier: verifier.as_ref(),
        trust,
    };
    let task = TaskIdentifier::draw(&SystemRandomness);
    let installed = task
        .map_err(Refusal::from)
        .and_then(|task| updater.install(task, &source));
    updater.say(None, "install", &installed);
    match installed {
        Ok(()) => 0,
        Err(refusal) => {
            tell(&refusal);
            FAILED
        }
    }
}

/// The language of the person who installs.
fn language() -> Language {
    #[cfg(windows)]
    let is_spanish = ornis_windows::user_interface_language() & 0x03FF == 0x000A;
    #[cfg(windows)]
    let locale = Some(if is_spanish { "es" } else { "en" }.to_owned());
    #[cfg(unix)]
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .find_map(|name| std::env::var(name).ok().filter(|value| !value.is_empty()));
    locale.map_or(Language::ENGLISH, |locale| Language::of_locale(&locale))
}

/// `bytes` as a person reads them, rounded down.
fn gigabytes(bytes: u64) -> String {
    format!("{} GB", bytes / 1_000_000_000)
}

/// Tell the person what stopped the installation, when it has a text.
fn tell(refusal: &Refusal) {
    let code = refusal.code().map(ornis_findings::Code::as_str);
    let message = match refusal {
        Refusal::Unverified(file) => ErrorMessage::new(ErrorKey::INSTALL_UNVERIFIED, code).with("file", file),
        Refusal::FolderTaken(folder) => {
            ErrorMessage::new(ErrorKey::INSTALL_FOLDER_TAKEN, code).with("folder", folder.display().to_string())
        }
        Refusal::PortInUse(port, Some(program)) => ErrorMessage::new(ErrorKey::INSTALL_PORT_IN_USE, code)
            .with("port", port.to_string())
            .with("program", program),
        Refusal::PortInUse(port, None) => {
            ErrorMessage::new(ErrorKey::INSTALL_PORT_IN_USE_UNKNOWN, code).with("port", port.to_string())
        }
        Refusal::Space(free) => ErrorMessage::new(ErrorKey::INSTALL_SPACE, code)
            .with("needed", gigabytes(NEEDED_BYTES))
            .with("free", gigabytes(*free)),
        Refusal::SystemVersion(old) => ErrorMessage::new(ErrorKey::INSTALL_SYSTEM_VERSION, code)
            .with("needed", &old.needed)
            .with("found", &old.found),
        _ => return,
    };
    if let Ok(catalogs) = Catalogs::read()
        && let Some(catalog) = catalogs.of(language())
    {
        let _nobody_reads = writeln!(std::io::stderr(), "{}", catalog.render_error(&message).line());
    }
}

/// Try once to settle, before the services start (PRC-5.5).
fn settle() -> u8 {
    let Some((updater, copies)) = own(standard_log()) else {
        return WRONG;
    };
    if Settling::new(updater).try_to_start(&copies, false) {
        0
    } else {
        FAILED
    }
}

#[cfg(target_os = "linux")]
fn serve() -> u8 {
    ornis_updater::serve_here(own(standard_log()))
}

/// The Service Control Manager runs it.
#[cfg(windows)]
fn serve() -> u8 {
    let ran = ornis_windows::run_service("ornis-updater", |running| ornis_updater::serve_here(running, own));
    if ran.is_ok() { 0 } else { FAILED }
}

#[cfg(not(any(target_os = "linux", windows)))]
fn serve() -> u8 {
    WRONG
}

fn main() -> ExitCode {
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    let code = match arguments.as_slice() {
        [command] if command == "settle" => settle(),
        [command] if command == "serve" => serve(),
        [command, folder] if command == "install" => install(folder.into()),
        _ => WRONG,
    };
    ExitCode::from(code)
}
