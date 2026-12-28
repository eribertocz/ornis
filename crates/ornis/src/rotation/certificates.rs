//! The local authority in a rotation (SEC-5.1, NET-2.9): the issuing helper holds its keys, and the updater trusts the root
//! that the helper says it has, and makes the leaves. The earlier authority comes back without the recovery key.

use crate::identity::ProviderRun;
use crate::network::address::Address;
use crate::network::issuing_call::{self, Ask, Authority, IssuingError};
use crate::updater_call::{Operation, Secret, ask_for};
use ornis_backup::RecoveryKey;
use ornis_catalog::{ErrorKey, ErrorMessage};
use ornis_findings::Code;
use ornis_key_rotation::{Changed, Done, KeyError};
use ornis_local_call::Caller;
use ornis_random::TaskIdentifier;
use std::sync::Arc;
use zeroize::Zeroizing;

/// What went wrong is no error that a person corrects.
const FAILED: KeyError = KeyError(None);

/// What changes of the authority.
#[derive(Clone)]
pub enum Change {
    /// The intermediate, with the recovery key in use.
    Intermediate {
        /// The recovery key, as a person typed it.
        recovery: Zeroizing<String>,
    },
    /// The root and the intermediate, sealed to the recovery key in use.
    Root {
        /// The recovery key, as a person typed it.
        recovery: Zeroizing<String>,
    },
    /// Only the seal of the root key: it is for a new recovery key, and the one in use opens it.
    Seal {
        /// The recovery key in use, as a person typed it.
        recovery: Zeroizing<String>,
        /// The public half of the new one.
        recipient: String,
    },
    /// The root and the intermediate, sealed to a new recovery key: the one in use is lost.
    Lost {
        /// The public half of the new one.
        recipient: String,
    },
    /// What a task did that a cut stopped: nobody has a recovery key any more, so it is only undone, or gone on with when the
    /// helper says that the root key is sealed already.
    Left,
}

/// The local authority, its trust and its leaves.
pub struct Certificates {
    /// The way to the issuing helper.
    pub issuing: Arc<dyn Caller>,
    /// The way to the updater.
    pub updater: Arc<dyn Caller>,
    /// The address of the installation.
    pub address: Address,
    /// The services with a leaf, by the names of their folders.
    pub owners: Vec<String>,
    /// The public half of the recovery key in use.
    pub in_use: String,
    /// The bundled provider, which reads its certificate only when it starts.
    pub provider: Option<Arc<ProviderRun>>,
    /// What changes.
    pub change: Change,
    /// Whether the services have new leaves of it. With only another seal they do not, because nobody starts them again.
    pub has_new_leaves: bool,
}

/// The error of a recovery key that is not the one in use.
pub(super) fn wrong_key() -> KeyError {
    let code = Some(Code::BackupKeyWrong.as_str());
    KeyError(Some(ErrorMessage::new(ErrorKey::RECOVERY_KEY_OTHER, code)))
}

/// The recovery key that a person typed, as every program reads it: without spaces, in capitals (BKP-5.1).
pub(super) fn as_written(typed: &str) -> Zeroizing<String> {
    let mut text = Zeroizing::new(String::with_capacity(typed.len()));
    let letters = typed.chars().filter(|letter| !letter.is_whitespace());
    letters.for_each(|letter| text.push(letter.to_ascii_uppercase()));
    text
}

impl Certificates {
    fn ask(&self, task: TaskIdentifier, operation: &Ask) -> Result<Option<Authority>, KeyError> {
        issuing_call::ask(self.issuing.as_ref(), task, operation).map_err(|error| match error {
            IssuingError::Refused(reason) if reason == "recovery-key" => wrong_key(),
            _ => FAILED,
        })
    }

    /// Whether the helper says that `task` sealed another root key already.
    fn is_sealed(&self, task: TaskIdentifier) -> Result<bool, KeyError> {
        let told = issuing_call::ask_for(self.issuing.as_ref(), task, &Ask::DescribeChange {});
        Ok(told.map_err(|_| FAILED)?.replaced_by == Some(task.to_string()))
    }

    /// Make the root again and seal its key to `recipient`: the open one is there only between both.
    fn make_root(&self, task: TaskIdentifier, recipient: &str) -> Result<(), KeyError> {
        let installation = self.address.installation.as_str().to_owned();
        self.ask(task, &Ask::CreateAgain { installation })?;
        let recipient = recipient.to_owned();
        self.ask(task, &Ask::Seal { recipient }).map(drop)
    }

    /// Let the updater trust the root that there is, and give every service a new leaf of it.
    fn follow(&self, task: TaskIdentifier) -> Done {
        let authority = self.ask(task, &Ask::Describe {})?.ok_or(FAILED)?;
        let updater = self.updater.as_ref();
        ask_for(updater, task, &self.address.preparation(Some(&authority.root))).map_err(|_| FAILED)?;
        for owner in &self.owners {
            let secret = Secret::Leaf { again: true };
            let module = owner.clone();
            ask_for(updater, task, &Operation::WriteSecret { module, secret }).map_err(|_| FAILED)?;
        }
        Ok(())
    }

    /// The recovery key that a person typed, when there is one.
    fn typed(&self) -> Option<&str> {
        match &self.change {
            Change::Intermediate { recovery } | Change::Root { recovery } | Change::Seal { recovery, .. } => {
                Some(recovery)
            }
            Change::Lost { .. } | Change::Left => None,
        }
    }
}

impl Changed for Certificates {
    fn identifier(&self) -> &'static str {
        "certificates"
    }

    /// The helper finds it too, and by itself: here a person reads it before anything stops.
    fn check(&self, _: TaskIdentifier) -> Vec<KeyError> {
        let is_in_use = |typed: &str| {
            let key = RecoveryKey::parse(&as_written(typed));
            key.is_ok_and(|key| key.recipient().to_string() == self.in_use)
        };
        let is_right = self.typed().is_none_or(is_in_use);
        (!is_right).then(wrong_key).into_iter().collect()
    }

    fn change(&self, task: TaskIdentifier) -> Done {
        let is_sealed = self.is_sealed(task)?;
        if !is_sealed {
            self.ask(task, &Ask::KeepAuthority {})?;
        }
        match &self.change {
            Change::Intermediate { recovery } => {
                let recovery = as_written(recovery);
                self.ask(task, &Ask::RenewIntermediate { recovery })?;
            }
            Change::Root { .. } => self.make_root(task, &self.in_use)?,
            // A cut that came after it: what is left is the trust and the leaves.
            Change::Lost { recipient } if !is_sealed => self.make_root(task, recipient)?,
            Change::Lost { .. } => {}
            Change::Seal { recovery, recipient } => {
                let (recovery, recipient) = (as_written(recovery), recipient.clone());
                return self.ask(task, &Ask::SealAgain { recovery, recipient }).map(drop);
            }
            Change::Left => return is_sealed.then_some(()).ok_or(FAILED),
        }
        self.follow(task)
    }

    /// The updater wrote each leaf only once it was of the root that the helper has.
    fn verify(&self, _: TaskIdentifier) -> Done {
        Ok(())
    }

    fn undo(&self, task: TaskIdentifier) -> Done {
        self.ask(task, &Ask::UndoAuthority {})?;
        if !self.has_new_leaves {
            return Ok(());
        }
        self.follow(task)?;
        let restarted = self.provider.as_ref().map(|provider| provider.restart(task, false));
        restarted.transpose().map(drop).map_err(|_| FAILED)
    }

    fn forget(&self, task: TaskIdentifier) -> Done {
        self.ask(task, &Ask::ForgetAuthority {}).map(drop)
    }
}
