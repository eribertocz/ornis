//! The calls of `ornis` to the updater (ARC-1.3, PRC-5.2). Both sides are checked against the schemas
//! beside the code of the updater.

use ornis_authority::Validity;
use ornis_local_call::{CallError, Caller};
use ornis_notices::{Board, Cause};
use ornis_random::TaskIdentifier;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::time::SystemTime;

/// What `ornis` asks for in this version, in the words of the schema.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Operation {
    /// Operation 4: prepare the address of this computer; without a root nor ports, undo it.
    PrepareAddress {
        /// The label of the installation.
        installation: String,
        /// The root of its authority, in PEM.
        root: Option<String>,
        /// The ranges that the administrator added.
        ranges: Vec<String>,
        /// The ports that the internal network reaches.
        ports: Vec<u16>,
        /// Whether the installation is open to the internet.
        exposed: bool,
    },
    /// Operation 5: uninstall.
    Uninstall {},
    /// Operation 6: start, stop or restart a service.
    Service {
        /// The name of the service in the service manager.
        service: String,
        /// What to do with it.
        action: Action,
    },
    /// Operation 7: write a secret of a module.
    WriteSecret {
        /// The name of the module.
        module: String,
        /// What to write.
        secret: Secret,
    },
    /// Operation 8: allow a folder.
    AllowFolder {
        /// The folder that a person chose.
        folder: String,
        /// What it is for.
        usage: Usage,
    },
    /// Operation 9: turn the bundled provider on or off.
    Provider {
        /// Whether it is on.
        on: bool,
    },
    /// Operation 10: open held services for `ornis` only; with none, end that.
    OpenForOrnis {
        /// The names of the modules.
        services: Vec<String>,
    },
    /// Operation 11: renew the folder of the bundled provider.
    RenewProvider {},
}

/// What to do with a service.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Action {
    /// Start it.
    Start,
    /// Stop it.
    Stop,
    /// Both.
    Restart,
}

/// What a folder is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Usage {
    /// The backups.
    Backups,
    /// The copy outside of the seals.
    Seals,
}

/// A secret that the updater makes or receives. `ornis` keeps no copy (PRC-5.7).
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Secret {
    /// Make this generated secret again.
    Generated {
        /// Its key in the release sheet.
        key: String,
    },
    /// The client secret of the module in one issuer.
    Client {
        /// The identifier of the issuer entry.
        issuer: String,
        /// The secret.
        value: String,
    },
    /// A leaf of the local authority, whose key the updater makes. The one that is there stays until two thirds
    /// of its life, unless `again`.
    Leaf {
        /// Whether to make it whatever is left of the one that is there.
        again: bool,
    },
    /// A secret of `ornis` itself or of the bundled provider, by its name; without a value, it is deleted.
    Given {
        /// Its name.
        key: String,
        /// The secret.
        value: Option<String>,
    },
    /// The certificate of a company and its key.
    Certificate {
        /// The certificate, as PEM.
        certificate: String,
        /// Its key, as PEM.
        key: String,
    },
}

impl fmt::Debug for Operation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        // A secret may be inside: nothing of it is shown (PRI-6).
        formatter.write_str("Operation")
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Secret")
    }
}

#[derive(Serialize)]
struct Request<'request> {
    version: u32,
    task: String,
    operation: &'request Operation,
}

/// How the updater says that an operation ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    /// It is done.
    Done,
    /// It was refused: nothing changed.
    Refused,
    /// The system failed in the middle.
    Failed,
}

/// The answer of the updater.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Answer {
    version: ornis_durable::Version<1>,
    /// How it ended.
    pub outcome: Outcome,
    /// Why, in one word for a program.
    pub reason: Option<String>,
    /// The code of the registry, when it has one.
    pub code: Option<String>,
    /// The address of the device or the range that was refused, when it has one.
    pub address: Option<String>,
    /// The period of the certificate that is there, after a leaf was asked.
    pub certificate: Option<Period>,
    /// After an address was prepared, whether rules that a person wrote refuse the other devices (INS-5.2).
    pub refused_by_others: Option<bool>,
}

/// From when until when a certificate is valid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Period {
    #[serde(with = "ornis_clock::instant")]
    from: SystemTime,
    #[serde(with = "ornis_clock::instant")]
    until: SystemTime,
}

impl From<Period> for Validity {
    fn from(period: Period) -> Self {
        Self {
            not_before: period.from,
            not_after: period.until,
        }
    }
}

/// Why there is no answer that says "done".
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdaterError {
    /// The call did not end; with [`CallError::Taken`], nothing was sent (ARC-1.4).
    Call(CallError),
    /// The answer is not one of this version.
    Answer,
    /// The updater refused it, or it failed.
    Refused(Answer),
}

impl From<CallError> for UpdaterError {
    fn from(error: CallError) -> Self {
        Self::Call(error)
    }
}

/// Ask the updater at the other end of `caller` for `operation`, for the task `task` (ARC-4.1).
pub fn ask(caller: &dyn Caller, task: TaskIdentifier, operation: &Operation) -> Result<(), UpdaterError> {
    ask_for(caller, task, operation).map(|_| ())
}

/// The same, with what the updater answers.
pub fn ask_for(caller: &dyn Caller, task: TaskIdentifier, operation: &Operation) -> Result<Answer, UpdaterError> {
    let request = Request {
        version: 1,
        task: task.to_string(),
        operation,
    };
    let message = serde_json::to_vec(&request).map_err(|_| UpdaterError::Answer)?;
    let answer = caller.call(&message)?;
    let answer: Answer = serde_json::from_slice(&answer).map_err(|_| UpdaterError::Answer)?;
    match answer.outcome {
        Outcome::Done => Ok(answer),
        Outcome::Refused | Outcome::Failed => Err(UpdaterError::Refused(answer)),
    }
}

/// Let the notices follow what a call found: another program that answers in the place of the updater
/// is a severe notice, until the updater itself answers again (ARC-1.4).
pub fn follow(board: &mut Board, asked: &Result<(), UpdaterError>, now: SystemTime) {
    match asked {
        Err(UpdaterError::Call(CallError::Taken)) => board.found(Cause::LocalCallTaken, now),
        Ok(()) | Err(UpdaterError::Refused(_)) => board.solved(&Cause::LocalCallTaken),
        Err(UpdaterError::Call(_) | UpdaterError::Answer) => {}
    }
}
