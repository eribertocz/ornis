//! The two local calls of the helper (ARC-1.3): what `ornis` may ask, and what the updater may. The schemas
//! are in `contract/`. An unknown version, operation or field is refused.

use crate::permission::{Permission, ToldPermission};
use ornis_durable::Version;
use ornis_random::TaskIdentifier;
use serde::{Deserialize, Deserializer, Serialize, de};
use std::fmt;

/// The most bytes of a text of a request.
const TEXT_LIMIT: usize = 16 * 1024;

/// Who calls: each has its own call, open to its account alone (PRC-5.9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asker {
    /// `ornis`.
    Ornis,
    /// The updater.
    Updater,
}

/// A request.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    /// The version of the call.
    pub version: Version<1>,
    /// The identifier of the task that asks (ARC-4.1).
    #[serde(deserialize_with = "read_task")]
    pub task: TaskIdentifier,
    /// What is asked.
    pub operation: Ask,
}

/// What the helper does.
#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Ask {
    /// Of both: say which authority there is.
    Describe {},
    /// Of `ornis`: make the authority of an installation that has none. The same again changes nothing.
    Create {
        /// The label of the installation.
        installation: String,
    },
    /// Of `ornis`: make it again, with a new root and also with another label (NET-2.9, INS-6.3).
    CreateAgain {
        /// The label of the installation.
        installation: String,
    },
    /// Of `ornis`: seal the root key to the recovery key, and delete the open one.
    Seal {
        /// The public half of the recovery key.
        recipient: String,
    },
    /// Of `ornis`: seal the root key to a new recovery key, with the old one (BKP-2.5).
    SealAgain {
        /// The recovery key of before.
        recovery: Typed,
        /// The public half of the new one.
        recipient: String,
    },
    /// Of `ornis`: make a new intermediate, with the recovery key (SEC-5.1).
    RenewIntermediate {
        /// The recovery key.
        recovery: Typed,
    },
    /// Of `ornis`: keep the authority as it is now, so that this task may bring it back (SEC-5.3).
    KeepAuthority {},
    /// Of `ornis`: bring back the authority that this same task kept.
    UndoAuthority {},
    /// Of `ornis`: forget the authority that this same task kept: the new one works.
    ForgetAuthority {},
    /// Of `ornis`: say which task replaced the authority that is kept, once its root key is sealed.
    DescribeChange {},
    /// Of `ornis`: say which permission of the domain there is, without its key.
    DescribePermission {},
    /// Of `ornis`: take this permission of the domain, once the server accepted it (NET-3.8).
    Permit {
        /// The permission, with its key.
        permission: Permission,
    },
    /// Of `ornis`: undo the permission that this same task gave.
    UndoPermit {},
    /// Of `ornis`: add the value of a challenge to the record of a name of the installation (NET-3.7).
    AddChallenge {
        /// The name of a service.
        name: String,
        /// The value.
        value: String,
    },
    /// Of `ornis`: say whether the server answers that value.
    HasChallenge {
        /// The name of a service.
        name: String,
        /// The value.
        value: String,
    },
    /// Of `ornis`: delete that value.
    RemoveChallenge {
        /// The name of a service.
        name: String,
        /// The value.
        value: String,
    },
    /// Of the updater: sign the request of a leaf (PRC-5.7).
    Sign {
        /// The certificate signing request, in PEM.
        request: String,
    },
}

impl Ask {
    /// Its name in the log.
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Describe {} => "describe",
            Self::Create { .. } => "create",
            Self::CreateAgain { .. } => "create-again",
            Self::Seal { .. } => "seal",
            Self::SealAgain { .. } => "seal-again",
            Self::RenewIntermediate { .. } => "renew-intermediate",
            Self::KeepAuthority {} => "keep-authority",
            Self::UndoAuthority {} => "undo-authority",
            Self::ForgetAuthority {} => "forget-authority",
            Self::DescribeChange {} => "describe-change",
            Self::DescribePermission {} => "describe-permission",
            Self::Permit { .. } => "permit",
            Self::UndoPermit {} => "undo-permit",
            Self::AddChallenge { .. } => "add-challenge",
            Self::HasChallenge { .. } => "has-challenge",
            Self::RemoveChallenge { .. } => "remove-challenge",
            Self::Sign { .. } => "sign",
        }
    }

    /// Whether it is one of the permission of the domain, and not of the local authority.
    pub const fn is_of_domain(&self) -> bool {
        matches!(
            self,
            Self::DescribePermission {}
                | Self::Permit { .. }
                | Self::UndoPermit {}
                | Self::AddChallenge { .. }
                | Self::HasChallenge { .. }
                | Self::RemoveChallenge { .. }
        )
    }

    /// Whether `asker` may ask it. The updater learns which root there is from here, and not from `ornis`, which
    /// may have been taken over (PRC-5.2, operation 4).
    pub fn is_of(&self, asker: Asker) -> bool {
        match self {
            Self::Describe {} => true,
            Self::Sign { .. } => asker == Asker::Updater,
            _ => asker == Asker::Ornis,
        }
    }
}

/// The recovery key that a person typed. It is never shown (PRI-6), and its memory is overwritten when it is
/// dropped.
#[derive(Deserialize)]
#[serde(try_from = "String")]
pub struct Typed(String);

impl TryFrom<String> for Typed {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let typed = Self(text);
        // The error does not say what the text was.
        if typed.0.len() > TEXT_LIMIT {
            Err("too long")
        } else {
            Ok(typed)
        }
    }
}

impl Typed {
    /// The text, only to be read as a key.
    pub fn text(&self) -> &str {
        &self.0
    }
}

impl Drop for Typed {
    fn drop(&mut self) {
        let mut bytes = std::mem::take(&mut self.0).into_bytes();
        bytes.fill(0);
        std::hint::black_box(&bytes);
    }
}

impl fmt::Debug for Typed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Typed")
    }
}

fn read_task<'de, D: Deserializer<'de>>(deserializer: D) -> Result<TaskIdentifier, D::Error> {
    let text = String::deserialize(deserializer)?;
    TaskIdentifier::parse(&text).ok_or_else(|| de::Error::custom("not an identifier"))
}

/// The request of `message`, or `None` when it is not one that `asker` may send: the answer to whoever wrote
/// it says nothing more.
pub fn parse(asker: Asker, message: &[u8]) -> Option<Request> {
    let request: Request = serde_json::from_slice(message).ok()?;
    request.operation.is_of(asker).then_some(request)
}

/// How a request ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    /// It is done.
    Done,
    /// It is not one of the list, or a check refused it: nothing changed.
    Refused,
    /// The system failed in the middle.
    Failed,
}

/// What everybody may know of the authority.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Authority {
    /// The label of the installation.
    pub installation: String,
    /// The root, in PEM.
    pub root: String,
    /// The root key sealed to the recovery key, or `null` until it is.
    pub sealed: Option<String>,
}

/// The answer to every request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Answer {
    version: Version<1>,
    /// How it ended.
    pub outcome: Outcome,
    /// Why it was refused, or what failed: one word, for a program.
    pub reason: Option<&'static str>,
    /// The authority as it is now.
    pub authority: Option<Authority>,
    /// The leaf and the intermediate in PEM, for the updater.
    pub chain: Option<String>,
    /// The permission of the domain without its key, when it was asked and there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub permission: Option<ToldPermission>,
    /// Whether the server answers the value that was asked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_there: Option<bool>,
    /// The task that replaced the authority that is kept, when it was asked and one did.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replaced_by: Option<String>,
}

impl Answer {
    /// The answer to something that is done.
    pub const fn done(authority: Option<Authority>, chain: Option<String>) -> Self {
        Self {
            version: Version,
            outcome: Outcome::Done,
            reason: None,
            authority,
            chain,
            permission: None,
            is_there: None,
            replaced_by: None,
        }
    }

    /// The answer to something that is not.
    pub const fn not_done(outcome: Outcome, reason: &'static str) -> Self {
        Self {
            version: Version,
            outcome,
            reason: Some(reason),
            authority: None,
            chain: None,
            permission: None,
            is_there: None,
            replaced_by: None,
        }
    }

    /// The answer as it travels.
    pub fn written(&self) -> Vec<u8> {
        // A structure of texts always has a JSON form.
        serde_json::to_vec(self).unwrap_or_default()
    }
}
