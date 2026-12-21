//! The firewall of Windows (PRT-2.10): inbound rules for the private profile only, through
//! `netsh advfirewall firewall`; Linux is unchanged.

use crate::system_programs::{NETSH, system_program};
use std::path::Path;

/// The name of the rule of the test client and the root pages.
pub const CLIENT_RULE: &str = "ornis-practical-test";
/// The ports of the test client and the root pages.
pub const CLIENT_PORTS: &str = "80,443";
/// The port of the candidate (NET-4.2).
pub const CANDIDATE_PORT: &str = "8443";

/// The arguments of `netsh` that add the inbound rule `name` for TCP `ports` of `program`.
pub fn add_rule_arguments(name: &str, ports: &str, program: &Path) -> Vec<String> {
    vec![
        "advfirewall".to_owned(),
        "firewall".to_owned(),
        "add".to_owned(),
        "rule".to_owned(),
        format!("name={name}"),
        "dir=in".to_owned(),
        "action=allow".to_owned(),
        "protocol=TCP".to_owned(),
        format!("localport={ports}"),
        format!("program={}", program.display()),
        "profile=private".to_owned(),
    ]
}

/// The arguments of `netsh` that remove every rule named `name`.
pub fn delete_rule_arguments(name: &str) -> Vec<String> {
    vec![
        "advfirewall".to_owned(),
        "firewall".to_owned(),
        "delete".to_owned(),
        "rule".to_owned(),
        format!("name={name}"),
    ]
}

/// Run `netsh`, by its full path under `%SystemRoot%\System32`, with `arguments`; whether it
/// succeeded. It fails when `SystemRoot` is not set.
pub fn netsh(arguments: &[String]) -> bool {
    let Some(program) = system_program(NETSH) else {
        return false;
    };
    std::process::Command::new(program)
        .args(arguments)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Replace the rule `name` with one for TCP `ports` of `program`.
pub fn open(name: &str, ports: &str, program: &Path) -> bool {
    let _removed = netsh(&delete_rule_arguments(name));
    netsh(&add_rule_arguments(name, ports, program))
}

/// Remove the rule `name`.
pub fn close(name: &str) {
    let _removed = netsh(&delete_rule_arguments(name));
}
