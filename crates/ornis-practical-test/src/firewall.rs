//! The firewall of Windows (PRT-2.10): inbound rules for the private profile only, through
//! `netsh advfirewall firewall`; Linux is unchanged.

use crate::candidate::CandidateName;
use crate::system_programs::{NETSH, system_program};
use std::path::Path;

/// The name of the rule of the test client and the root pages.
const CLIENT_RULE: &str = "ornis-practical-test";
/// The ports of the test client and the root pages.
const CLIENT_PORTS: &str = "80,443";
/// The name of the rule of the own responder (NET-2.1).
const NAMES_RULE: &str = "ornis-practical-test-names";
/// The port of multicast DNS (RFC 6762).
const NAMES_PORT: &str = "5353";
/// The port of the candidate (NET-4.2).
const CANDIDATE_PORT: &str = "8443";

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

/// The three rules of PRT-2.10: that of `candidate`, whose program is `candidate_program`, and
/// those of the test client and of the names, for `own_program`, the program `start` runs from.
pub fn test_rules<'a>(candidate: CandidateName, candidate_program: &'a Path, own_program: &'a Path) -> [Rule<'a>; 3] {
    [
        Rule {
            name: candidate.service_name(),
            protocol: Protocol::Tcp,
            ports: CANDIDATE_PORT,
            program: candidate_program,
        },
        Rule {
            name: CLIENT_RULE.to_owned(),
            protocol: Protocol::Tcp,
            ports: CLIENT_PORTS,
            program: own_program,
        },
        Rule {
            name: NAMES_RULE.to_owned(),
            protocol: Protocol::Udp,
            ports: NAMES_PORT,
            program: own_program,
        },
    ]
}

/// Remove every rule of the test, whichever candidate it was started with.
pub fn close_test_rules(firewall: &dyn Firewall) {
    for candidate in CandidateName::ALL {
        firewall.close(&candidate.service_name());
    }
    firewall.close(CLIENT_RULE);
    firewall.close(NAMES_RULE);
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
