//! The local call of the backup helper (PRC-5.6), as `ornis` asks: the schemas are in `ornis-backup-helper`.

use ornis_durable::Version;
use ornis_local_call::{CallError, Caller, Pieces};
use ornis_random::TaskIdentifier;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::io::ErrorKind;
use zeroize::Zeroizing;

/// What `ornis` asks for.
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Ask {
    /// Which keys there are.
    Describe {},
    /// Make the recovery key, and give it this one time (BKP-2.8).
    MakeRecoveryKey {},
    /// A person confirmed it (BKP-2.2).
    ConfirmRecoveryKey {},
    /// How many bytes a backup would have.
    Measure {},
    /// Empty the exchange folder of a module.
    Empty {
        /// Its name, or `provider`.
        module: String,
    },
    /// Copy the places of a stopped module to its exchange folder.
    Copy {
        /// Its name.
        module: String,
    },
    /// Make the backup, which comes as a stream.
    Backup {},
    /// Check the backup that goes as a stream.
    Check {
        /// The recovery key that a person typed; without it, that of the computer.
        recovery: Option<Zeroizing<String>>,
    },
    /// Put the part of each module of the same backup in its exchange folder.
    Open {
        /// The key of the check.
        recovery: Option<Zeroizing<String>>,
    },
    /// Empty every exchange folder.
    Clear {},
}

impl fmt::Debug for Ask {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        // A recovery key may be inside: nothing of it is shown (PRI-6).
        formatter.write_str("Ask")
    }
}

#[derive(Serialize)]
struct Request<'request> {
    version: Version<1>,
    task: String,
    operation: &'request Ask,
}

/// How the helper says that a request ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    /// It is done.
    Done,
    /// It was refused.
    Refused,
    /// Something failed in the middle.
    Failed,
}

/// The answer of the helper.
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Answer {
    #[serde(rename = "version")]
    _version: Version<1>,
    /// How it ended.
    pub outcome: Outcome,
    /// Why it did not, in one word for a program.
    pub reason: Option<String>,
    /// The code of the registry.
    pub code: Option<String>,
    /// The file, the part or the module that is to blame.
    pub item: Option<String>,
    /// The check code of the sheet.
    pub fingerprint: Option<String>,
    /// Whether a person confirmed the recovery key.
    pub is_confirmed: Option<bool>,
    /// The recovery key, only when it was made now.
    pub recovery_key: Option<Zeroizing<String>>,
    /// The bytes that a backup would have, or those of the files of one.
    pub bytes: Option<u64>,
    /// The instant of a backup.
    pub instant: Option<String>,
    /// The modules of a backup that have something to verify.
    pub modules: Option<Vec<String>>,
}

impl fmt::Debug for Answer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut shown = formatter.debug_struct("Answer");
        shown.field("outcome", &self.outcome).field("reason", &self.reason);
        shown.field("item", &self.item).finish_non_exhaustive()
    }
}

/// Why there is no answer that says "done".
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HelperError {
    /// The call did not end.
    Call(CallError),
    /// The answer is not one of this version.
    Answer,
    /// The helper refused it, or it failed.
    Refused(Box<Answer>),
}

/// A request without a stream: any piece is a mistake of the other end.
pub struct NoPieces;

impl Pieces for NoPieces {
    fn take(&mut self, _: &[u8]) -> std::io::Result<()> {
        Err(ErrorKind::InvalidData.into())
    }

    fn give(&mut self) -> std::io::Result<Vec<u8>> {
        Err(ErrorKind::InvalidData.into())
    }
}

/// Ask the helper at the other end of `caller` for `operation`, for the task `task`, whose stream goes through `pieces`.
pub fn ask(
    caller: &dyn Caller,
    task: TaskIdentifier,
    operation: &Ask,
    pieces: &mut dyn Pieces,
) -> Result<Answer, HelperError> {
    let request = Request {
        version: Version,
        task: task.to_string(),
        operation,
    };
    let message = Zeroizing::new(serde_json::to_vec(&request).map_err(|_| HelperError::Answer)?);
    let answer = Zeroizing::new(caller.call_with(&message, pieces).map_err(HelperError::Call)?);
    let answer: Answer = serde_json::from_slice(&answer).map_err(|_| HelperError::Answer)?;
    match answer.outcome {
        Outcome::Done => Ok(answer),
        Outcome::Refused | Outcome::Failed => Err(HelperError::Refused(Box::new(answer))),
    }
}
