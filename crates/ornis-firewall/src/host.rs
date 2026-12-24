//! The interface of the firewall of this computer.

use crate::policy::Policy;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::io::ErrorKind;

/// Why the firewall did not do what was asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FirewallError {
    /// Another program has the name that the rules of `ornis` would have.
    Taken,
    /// A tool of the system ended with a failure: the tool.
    Tool(&'static str),
    /// Any other failure of the system.
    Failed(ErrorKind),
}

impl From<std::io::Error> for FirewallError {
    fn from(error: std::io::Error) -> Self {
        Self::Failed(error.kind())
    }
}

impl fmt::Display for FirewallError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Taken => formatter.write_str("another program has rules with the name of those of ornis"),
            Self::Tool(tool) => write!(formatter, "{tool} failed"),
            Self::Failed(kind) => write!(formatter, "the firewall failed: {kind}"),
        }
    }
}

impl std::error::Error for FirewallError {}

/// Something that `ornis` made in a firewall, by which it is found again: only what is recorded as one is
/// ever removed.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "in", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Made {
    /// The table of nftables.
    Table {
        /// Its name, of the family `inet`.
        name: String,
    },
    /// A rule of `ufw`.
    Ufw {
        /// The words of the rule, after `allow`.
        rule: String,
    },
    /// A rich rule of a zone of `firewalld`.
    Firewalld {
        /// The zone.
        zone: String,
        /// The rule.
        rule: String,
    },
    /// The file of a zone of `firewalld`, which did not exist before the first rule in it.
    FirewalldZone {
        /// The zone.
        zone: String,
        /// What `firewalld` said of the zone then.
        before: String,
    },
    /// A rule of the firewall of Windows.
    Windows {
        /// Its identifier, which no two rules share.
        rule: String,
    },
}

/// The firewall of a computer.
///
/// The caller keeps the record of what was made: it asks for a plan, writes it on the disk, and only then
/// applies it. So a power cut never leaves a rule that nobody knows, and a rule of another program that is
/// equal to one of `ornis`, or has its name, is never changed nor removed.
pub trait HostFirewall: Send + Sync {
    /// What `ornis` has made once `policy` is applied, given what is `recorded` already. It changes nothing.
    fn plan(&self, policy: &Policy, recorded: &[Made]) -> Result<Vec<Made>, FirewallError>;

    /// Put `policy` in force. `plan` is what [`plan`](Self::plan) gave for it, and whatever else is
    /// `recorded` is removed. What `ornis` allows is never wider than `policy`, not even in the middle.
    fn apply(&self, policy: &Policy, plan: &[Made], recorded: &[Made]) -> Result<(), FirewallError>;

    /// Whether `policy` is in force, as this process applied it: another program, or a start of the
    /// computer, may have removed a part.
    fn is_in_force(&self, policy: &Policy, recorded: &[Made]) -> Result<bool, FirewallError>;

    /// Whether something that a person wrote by hand refuses the devices that `policy` lets in: it is never changed,
    /// and told (INS-5.2). `None` where nobody can say it.
    fn others_refuse(&self, _policy: &Policy) -> Result<Option<bool>, FirewallError> {
        Ok(None)
    }

    /// Remove what is `recorded`, and nothing else. What does not exist is already removed.
    fn remove(&self, recorded: &[Made]) -> Result<(), FirewallError>;
}
