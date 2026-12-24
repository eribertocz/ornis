//! The firewall of Windows (PRT-2.10): inbound rules for the private profile only, through
//! `netsh advfirewall firewall`; Linux is unchanged.

use crate::system_programs::{NETSH, system_program};
use std::path::Path;

/// The protocol a rule lets in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protocol {
    /// TCP.
    Tcp,
    /// UDP.
    Udp,
}

impl Protocol {
    /// The name of the protocol, as `netsh` takes it.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Tcp => "TCP",
            Self::Udp => "UDP",
        }
    }
}

/// An inbound rule for the private profile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule<'a> {
    /// Its name.
    pub name: String,
    /// The protocol it lets in.
    pub protocol: Protocol,
    /// The local ports it lets in.
    pub ports: &'static str,
    /// The only program it is for.
    pub program: &'a Path,
}

/// The arguments of `netsh` that add the inbound rule `rule`.
pub fn add_rule_arguments(rule: &Rule<'_>) -> Vec<String> {
    vec![
        "advfirewall".to_owned(),
        "firewall".to_owned(),
        "add".to_owned(),
        "rule".to_owned(),
        format!("name={}", rule.name),
        "dir=in".to_owned(),
        "action=allow".to_owned(),
        format!("protocol={}", rule.protocol.as_str()),
        format!("localport={}", rule.ports),
        format!("program={}", rule.program.display()),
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

/// The firewall `start` and `stop` change: the system's, or an invented one in tests.
pub trait Firewall {
    /// Add `rule` in place of any other of its name; whether it exists now.
    fn open(&self, rule: &Rule<'_>) -> bool;

    /// Remove the rule `name`.
    fn close(&self, name: &str);
}

/// Windows Defender Firewall, through `netsh`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Netsh;

impl Netsh {
    /// Run `netsh`, by its full path under `%SystemRoot%\System32`, with `arguments`; whether it
    /// succeeded. It fails when `SystemRoot` is not set.
    fn run(arguments: &[String]) -> bool {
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
}

impl Firewall for Netsh {
    fn open(&self, rule: &Rule<'_>) -> bool {
        self.close(&rule.name);
        Self::run(&add_rule_arguments(rule))
    }

    fn close(&self, name: &str) {
        let _removed = Self::run(&delete_rule_arguments(name));
    }
}

/// The firewall of this system that `start` changes: only that of Windows (PRT-2.10).
pub fn system_firewall() -> Option<Box<dyn Firewall>> {
    cfg!(windows).then(|| Box::new(Netsh) as Box<dyn Firewall>)
}
