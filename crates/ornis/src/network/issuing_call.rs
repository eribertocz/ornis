//! The calls of `ornis` to the issuing helper (PRC-5.3): it asks for the authority and for its sealing, never
//! for a leaf.

use ornis_local_call::{CallError, Caller};
use ornis_random::TaskIdentifier;
use serde::{Deserialize, Serialize};
use std::fmt;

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
        recovery: String,
        /// The public half of the new one.
        recipient: String,
    },
    /// Make a new intermediate, with the recovery key (SEC-5.1).
    RenewIntermediate {
        /// The recovery key.
        recovery: String,
    },
}

impl Drop for Ask {
    fn drop(&mut self) {
        if let Self::SealAgain { recovery, .. } | Self::RenewIntermediate { recovery } = self {
            let mut bytes = std::mem::take(recovery).into_bytes();
            bytes.fill(0);
            std::hint::black_box(&bytes);
        }
    }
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
    let request = Request {
        version: 1,
        task: task.to_string(),
        operation,
    };
    let mut message = serde_json::to_vec(&request).map_err(|_| IssuingError::Answer)?;
    let answer = caller.call(&message);
    // A recovery key that a person typed may be inside.
    message.fill(0);
    std::hint::black_box(&message);
    let answer = answer.map_err(IssuingError::Call)?;
    read(&answer)
}

/// Read the bytes of an answer of the issuing helper: the authority, if there is one.
pub fn read(answer: &[u8]) -> Result<Option<Authority>, IssuingError> {
    let answer: Answer = serde_json::from_slice(answer).map_err(|_| IssuingError::Answer)?;
    match (answer.outcome.as_str(), answer.reason) {
        ("done", None) => Ok(answer.authority),
        ("refused" | "failed", Some(reason)) => Err(IssuingError::Refused(reason)),
        _ => Err(IssuingError::Answer),
    }
}
