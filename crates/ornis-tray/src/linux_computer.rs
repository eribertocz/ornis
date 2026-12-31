//! What a computer of Linux tells to a person without rights, and its browser.

use crate::address::console_in;
use crate::icon::{Computer, State};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;
use tokio::runtime::Runtime;
use zbus::{Connection, OwnedVariant};

/// The service manager on the bus of the system.
const MANAGER: &str = "org.freedesktop.systemd1";
/// The unit of the page of a pause (NET-4.7), as the service manager writes its name in a path.
const PAGE: &str = "/org/freedesktop/systemd1/unit/ornis_2dceyx_2dpause_2dpage_2eservice";
/// The interface of every unit.
const UNIT: &str = "org.freedesktop.systemd1.Unit";
/// The file with the address of the console, which everybody reads.
const CONSOLE: &str = "/opt/ornis/console.json";
/// What opens an address with the program that the person chose.
const OPENER: &str = "/usr/bin/xdg-open";
/// How long the service manager may take.
const LIMIT: Duration = Duration::from_secs(5);

/// This computer.
pub struct LinuxComputer {
    runtime: Runtime,
    connection: Option<Connection>,
}

impl LinuxComputer {
    /// This computer. Without the bus of the system nobody knows the state, and the entries open the console all the same.
    pub fn new() -> std::io::Result<Self> {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
        let connected = runtime.block_on(async { tokio::time::timeout(LIMIT, Connection::system()).await });
        Ok(Self {
            runtime,
            connection: connected.ok().and_then(Result::ok),
        })
    }

    /// The word that the service manager has for `property` of the page.
    fn ask(&self, property: &str) -> Option<String> {
        let (interface, body) = ("org.freedesktop.DBus.Properties", (UNIT, property));
        let connection = self.connection.as_ref()?;
        let asked = connection.call_method(Some(MANAGER), PAGE, Some(interface), "Get", &body);
        let answer = self
            .runtime
            .block_on(async { tokio::time::timeout(LIMIT, asked).await });
        let value: OwnedVariant = answer.ok()?.ok()?.body().deserialize().ok()?;
        String::try_from(value).ok()
    }
}

/// What the two words of the service manager say of the pause.
fn state_of(load: &str, active: &str) -> Option<State> {
    match (load, active) {
        // Without the unit there is no installation, or none with a page.
        ("loaded", "active" | "activating" | "reloading") => Some(State::Paused),
        ("loaded", _) => Some(State::NotPaused),
        _ => None,
    }
}

impl Computer for LinuxComputer {
    fn state(&self) -> Option<State> {
        state_of(&self.ask("LoadState")?, &self.ask("ActiveState")?)
    }

    fn console(&self) -> Option<String> {
        console_in(&PathBuf::from(CONSOLE))
    }

    fn open(&self, address: &str) {
        let mut opener = Command::new(OPENER);
        opener
            .arg(address)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Ok(mut opening) = opener.spawn() {
            // It ends once the browser has the address: a thread waits for it, so that nothing is left of it.
            let _waiting = std::thread::Builder::new().spawn(move || opening.wait());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prc_3_1_what_the_service_manager_says_of_the_page() {
        for (load, active, state) in [
            ("loaded", "active", Some(State::Paused)),
            ("loaded", "activating", Some(State::Paused)),
            ("loaded", "inactive", Some(State::NotPaused)),
            ("loaded", "deactivating", Some(State::NotPaused)),
            ("loaded", "failed", Some(State::NotPaused)),
            ("not-found", "inactive", None),
        ] {
            assert_eq!(state_of(load, active), state, "{load} {active}");
        }
    }
}
