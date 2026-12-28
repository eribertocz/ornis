//! The calls of `ornis` to the issuing helper (PRC-5.3): it asks for the authority and its sealing, and for
//! the records of the domain, never for a leaf.

use ornis_local_call::{CallError, Caller};
use ornis_random::TaskIdentifier;
use serde::{Deserialize, Serialize};
use std::fmt;
use zeroize::Zeroizing;

/// What `ornis` asks, in the words of the schema of the helper.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Ask {
    /// Say which authority there is.
    Describe {},
    /// Make the authority of an installation that has none.
    Create {
        /// The label of the installation.
        installation: String,
    },
    /// Make it again, with a new root (NET-2.9, INS-6.3).
    CreateAgain {
        /// The label of the installation.
        installation: String,
    },
    /// Seal the root key to the recovery key, and delete the open one (NET-2.9).
    Seal {
        /// The public half of the recovery key.
        recipient: String,
    },
    /// Seal it to a new recovery key, with the old one (BKP-2.5).
    SealAgain {
        /// The recovery key of before.
        recovery: Zeroizing<String>,
        /// The public half of the new one.
        recipient: String,
    },
    /// Make a new intermediate, with the recovery key (SEC-5.1).
    RenewIntermediate {
        /// The recovery key.
        recovery: Zeroizing<String>,
    },
    /// Keep the authority as it is now, so that this task may bring it back (SEC-5.3).
    KeepAuthority {},
    /// Bring back the authority that this task kept.
    UndoAuthority {},
    /// Forget it: the new one works.
    ForgetAuthority {},
    /// Say which task replaced the authority that is kept, once its root key is sealed.
    DescribeChange {},
    /// Say which permission of the domain there is, without its key (NET-3.8).
    DescribePermission {},
    /// Try this permission, and take it in the place of the one before.
    Permit {
        /// The permission.
        permission: Permission,
    },
    /// Bring back the permission that this task replaced.
    UndoPermit {},
    /// Add the value of a challenge to the record of a name (NET-3.7).
    AddChallenge {
        /// The name of the service.
        name: String,
        /// The value.
        value: String,
    },
    /// Say whether the DNS server itself answers that value.
    HasChallenge {
        /// The name of the service.
        name: String,
        /// The value.
        value: String,
    },
    /// Delete that value: its order ended.
    RemoveChallenge {
        /// The name of the service.
        name: String,
        /// The value.
        value: String,
    },
}

/// What lets the helper write in the zone of the challenges. `ornis` gives it once and keeps no copy of its key
/// (NET-3.8).
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct Permission {
    /// `address.dns_server`.
    pub server: String,
    /// `address.dns_zone`.
    pub zone: String,
    /// The address of the installation.
    pub address: String,
    /// `address.dns_key_name`.
    pub key_name: String,
    /// `address.dns_key_algorithm`.
    pub algorithm: String,
    /// The key, in base64.
    pub key: Zeroizing<String>,
}

impl fmt::Debug for Permission {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Permission({})", self.zone)
    }
}

/// The permission that the helper has, as anybody may know it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToldPermission {
    /// The task that gave it.
    pub task: String,
    /// The DNS server.
    pub server: String,
    /// The zone of the challenges.
    pub zone: String,
    /// The address of the installation.
    pub address: String,
    /// The name of the key.
    pub key_name: String,
    /// Its algorithm.
    pub algorithm: String,
}

impl fmt::Debug for Ask {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        // A recovery key may be inside: nothing of it is shown (PRI-6).
        formatter.write_str("Ask")
    }
}

/// The authority of the installation, as everybody may know it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Authority {
    /// The label of the installation.
    pub installation: String,
    /// The root, in PEM.
    pub root: String,
    /// The root key sealed to the recovery key, once it is.
    pub sealed: Option<String>,
}

#[derive(Serialize)]
struct Request<'request> {
    version: u32,
    task: String,
    operation: &'request Ask,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    #[serde(rename = "version")]
    _version: ornis_durable::Version<1>,
    outcome: String,
    reason: Option<String>,
    authority: Option<Authority>,
    #[serde(rename = "chain")]
    _chain: Option<String>,
    permission: Option<ToldPermission>,
    is_there: Option<bool>,
    replaced_by: Option<String>,
}

/// What the helper told when it did what was asked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Told {
    /// The authority as it is afterwards, if there is one.
    pub authority: Option<Authority>,
    /// The permission of the domain, when it was asked and there is one.
    pub permission: Option<ToldPermission>,
    /// Whether the DNS server answers the value that was asked.
    pub is_there: bool,
    /// The task that replaced the authority that is kept, when it was asked and one did.
    pub replaced_by: Option<String>,
}

/// Why the helper did not do it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IssuingError {
    /// The call did not end.
    Call(CallError),
    /// The answer is not one of this version.
    Answer,
    /// It was refused, or it failed, for this reason: one word, for a program.
    Refused(String),
}

/// Ask the issuing helper at the other end of `caller`: the authority as it is afterwards, if there is one.
pub fn ask(caller: &dyn Caller, task: TaskIdentifier, operation: &Ask) -> Result<Option<Authority>, IssuingError> {
    ask_for(caller, task, operation).map(|told| told.authority)
}

/// The same, with all that the helper tells.
pub fn ask_for(caller: &dyn Caller, task: TaskIdentifier, operation: &Ask) -> Result<Told, IssuingError> {
    let request = Request {
        version: 1,
        task: task.to_string(),
        operation,
    };
    // A recovery key that a person typed, or the key of the domain, may be inside.
    let message = Zeroizing::new(serde_json::to_vec(&request).map_err(|_| IssuingError::Answer)?);
    read(&caller.call(&message).map_err(IssuingError::Call)?)
}

/// Read the bytes of an answer of the issuing helper.
pub fn read(answer: &[u8]) -> Result<Told, IssuingError> {
    let answer: Answer = serde_json::from_slice(answer).map_err(|_| IssuingError::Answer)?;
    match (answer.outcome.as_str(), answer.reason) {
        ("done", None) => Ok(Told {
            authority: answer.authority,
            permission: answer.permission,
            is_there: answer.is_there.unwrap_or_default(),
            replaced_by: answer.replaced_by,
        }),
        ("refused" | "failed", Some(reason)) => Err(IssuingError::Refused(reason)),
        _ => Err(IssuingError::Answer),
    }
}
