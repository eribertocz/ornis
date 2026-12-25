//! The ports of Windows: the table of the system says which process listens, and the Service Control
//! Manager which service it is. What listens through HTTP.sys is the system itself, and its state says for
//! which process.

use crate::holder::{Holder, Ports, PortsError, shown};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The process of the system, which listens for whoever uses HTTP.sys.
const SYSTEM: u32 = 4;
/// The service of the web server of Windows, whose sites listen before any process of theirs runs.
const WEB_SERVER: &str = "W3SVC";

/// The ports of this computer.
#[derive(Clone, Debug)]
pub struct WindowsPorts {
    programs: PathBuf,
}

impl WindowsPorts {
    /// The ports of this computer, where the programs of the installation are under `programs`.
    pub const fn new(programs: PathBuf) -> Self {
        Self { programs }
    }

    /// Whether `program` is of the installation.
    fn is_own(&self, program: &Path) -> bool {
        // The service manager keeps no process outside the folder of the installed row.
        let real = |path: &Path| std::fs::canonicalize(path).ok();
        matches!((real(program), real(&self.programs)), (Some(program), Some(own)) if program.starts_with(&own))
    }

    fn holder_of(&self, process: u32) -> Holder {
        let program = ornis_windows::process_program(process);
        let file = program.as_deref().and_then(Path::file_name);
        let service = ornis_windows::service_of_process(process);
        // The program of a service of another account cannot be read; only the system gives a service its name.
        let is_named = service
            .as_ref()
            .is_some_and(|service| service.names.iter().all(|name| is_own_name(name)));
        let name = service.map(|service| service.title);
        let name = name.or_else(|| Some(file?.to_string_lossy().into_owned()));
        Holder {
            name: name.as_deref().and_then(shown),
            is_own: is_named || program.as_deref().is_some_and(|program| self.is_own(program)),
        }
    }
}

/// Whether `name` is that of a service of the installation.
fn is_own_name(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name == "ornis" || name.starts_with("ornis-")
}

/// The state of HTTP.sys, as the tool of the system writes it.
fn state_of_http() -> Option<String> {
    let root = std::env::var_os("SystemRoot").filter(|root| !root.is_empty())?;
    let output = Command::new(PathBuf::from(root).join("System32").join("netsh.exe"))
        .args(["http", "show", "servicestate", "view=requestq"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Whether `line` names an address of `port`, such as `HTTP://+:80/PATH/`, whatever the language is.
fn names_port(line: &str, port: u16) -> bool {
    let line = line.trim().to_ascii_uppercase();
    let rest = line.split_once("HTTP://").or_else(|| line.split_once("HTTPS://"));
    let authority = rest.map(|(_, rest)| rest.split('/').next().unwrap_or(rest));
    authority.and_then(|authority| authority.rsplit(':').next()) == Some(port.to_string().as_str())
}

/// The process that `line` names: a number alone, or `ID: <number>, ...`.
fn process_in(line: &str) -> Option<u32> {
    let line = line.trim();
    let number = line
        .strip_prefix("ID:")
        .map_or(line, |rest| rest.split(',').next().unwrap_or(rest));
    number.trim().parse().ok()
}

/// The process whose queue of HTTP.sys has an address of `port`. The queues are apart by an empty line.
fn process_of_http(state: &str, port: u16) -> Option<u32> {
    let state = state.replace("\r\n", "\n");
    let mut queues = state.split("\n\n");
    let queue = queues.find(|queue| queue.lines().any(|line| names_port(line, port)))?;
    queue.lines().find_map(process_in).filter(|process| *process > 0)
}

impl WindowsPorts {
    /// What holds `port` when the process `process` does. The system holds the ports of HTTP.sys for others.
    fn holder_through(&self, process: u32, port: u16) -> Result<Holder, PortsError> {
        if process != SYSTEM {
            return Ok(self.holder_of(process));
        }
        if let Some(process) = process_of_http(&state_of_http().unwrap_or_default(), port) {
            return Ok(self.holder_of(process));
        }
        let web_server = ornis_windows::view_service(WEB_SERVER)?.filter(|view| view.is_running);
        Ok(Holder {
            name: web_server
                .and_then(|_| ornis_windows::service_title(WEB_SERVER))
                .as_deref()
                .and_then(shown),
            is_own: false,
        })
    }
}

impl Ports for WindowsPorts {
    /// Of several listeners on one port, one that is not of the installation is told (INS-5.6).
    fn holder(&self, port: u16) -> Result<Option<Holder>, PortsError> {
        let processes = ornis_windows::listening_processes(port)?.into_iter();
        let holders = processes.map(|process| self.holder_through(process, port));
        let mut holders = holders.collect::<Result<Vec<Holder>, PortsError>>()?;
        holders.sort_by_key(|holder| holder.is_own);
        Ok(holders.into_iter().next())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATE: &str = "Snapshot of HTTP service state (Request Queue View):\r\n-----\r\n\r\nRequest queue name: Request queue is unnamed.\r\n    Version: 2.0\r\n    Processes:\r\n        ID: 3292, image: <?>\r\n        Services: WinRM\r\n    Registered URLs:\r\n        HTTP://+:5985/WSMAN/\r\n\r\nCola: x\r\n    Processes:\r\n        1234\r\n    URL:\r\n        HTTP://*:80/\r\n";

    #[test]
    fn ins_5_1_case_14_the_process_behind_http_sys_in_any_language() {
        assert_eq!(process_of_http(STATE, 5985), Some(3292));
        assert_eq!(process_of_http(STATE, 80), Some(1234));
        assert_eq!(process_of_http(STATE, 8), None);
        assert_eq!(process_of_http("", 80), None);
    }
}
