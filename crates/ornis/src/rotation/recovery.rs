//! A new recovery key (BKP-2.5, BKP-2.11), from the question to the group that a person types. The key is only in the memory
//! of who shows it; the backup helper has its public half, and forgets it when nobody confirms it.

use super::certificates::{as_written, wrong_key};
use super::running::{NotRotated, Rotated, Rotations};
use crate::backup::{AllowedBy, Ask, HelperError};
use crate::identity::Authorized;
use ornis_access::ConfirmedAction;
use ornis_backup::RecoveryGroups;
use ornis_catalog::{ErrorKey, ErrorMessage};
use ornis_findings::Code;
use ornis_key_rotation::KeyError;
use ornis_random::TaskIdentifier;
use ornis_record::Actor;
use ornis_task::{Assistants, Engine};
use std::fmt;
use zeroize::Zeroizing;

/// What allows a new recovery key: one of the two of BKP-2.11.
pub enum Allowed {
    /// The key in use, scanned or typed.
    ByKey(Zeroizing<String>),
    /// An administrator of the computer, with `ornis allow-new-recovery-key`.
    ByAdministrator,
}

/// Why there is no new recovery key. Nothing changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotAllowed {
    /// The action was not confirmed (ACS-3.5).
    Unconfirmed,
    /// This is not the key in use (`ORN_BKP_KEY_WRONG`): what a person reads.
    WrongKey(ErrorMessage),
    /// No administrator of the computer allows it now.
    NotNow,
    /// The backup helper did not answer.
    Failed,
}

/// A new recovery key that waits until a person confirms it. It is dropped with its memory.
pub struct NewRecoveryKey {
    /// The key in its groups, to be shown once.
    pub groups: RecoveryGroups,
    /// The number of the group that the person has to type (BKP-2.2).
    pub asked: usize,
    /// The check code of the sheet, which stays the same (BKP-2.3).
    pub check_code: String,
    pub(super) recipient: String,
    pub(super) allowed_by: AllowedBy,
    /// The key in use, with which the root key is sealed again.
    pub(super) in_use: Option<Zeroizing<String>>,
    pub(super) actor: Actor,
}

impl fmt::Debug for NewRecoveryKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("NewRecoveryKey(..)")
    }
}

/// The text of a group that is not the one of the key.
fn wrong_group(number: usize) -> ErrorMessage {
    ErrorMessage::new(ErrorKey::RECOVERY_KEY_GROUP, None).with("number", number.to_string())
}

impl Rotations {
    fn draw(&self) -> Option<TaskIdentifier> {
        TaskIdentifier::draw(self.backups.randomness.as_ref()).ok()
    }

    /// Whether an administrator of the computer allows a new recovery key now: the console asks until it is so.
    pub fn is_new_key_allowed(&self) -> bool {
        let told = self.draw().map(|task| self.backups.ask(task, &Ask::Describe {}));
        told.is_some_and(|told| told.is_ok_and(|told| told.is_allowed == Some(true)))
    }

    /// Whether every device has to trust a new root when the key in use is lost (NET-2.9).
    pub const fn has_own_authority(&self) -> bool {
        self.address.is_some()
    }

    /// Ask the backup helper for a new recovery key, for who is `authorized`. It replaces another one that waits, and the one
    /// in use stays in force.
    pub fn new_recovery_key(&self, authorized: Authorized, allowed: Allowed) -> Result<NewRecoveryKey, NotAllowed> {
        let actor = authorized.actor_of(ConfirmedAction::RotateKeys);
        let actor = actor.map_err(|_| NotAllowed::Unconfirmed)?;
        let in_use = match allowed {
            Allowed::ByKey(typed) => Some(as_written(&typed)),
            Allowed::ByAdministrator => None,
        };
        let task = self.draw().ok_or(NotAllowed::Failed)?;
        let recovery = in_use.clone();
        let made = self.backups.ask(task, &Ask::MakeRecoveryKey { recovery });
        let made = made.map_err(|error| match error {
            HelperError::Refused(answer) if answer.code.as_deref() == Some(Code::BackupKeyWrong.as_str()) => {
                let KeyError(message) = wrong_key();
                message.map_or(NotAllowed::Failed, NotAllowed::WrongKey)
            }
            HelperError::Refused(answer) if answer.reason.as_deref() == Some("confirmed") => NotAllowed::NotNow,
            _ => NotAllowed::Failed,
        })?;
        let key = made.recovery_key.as_ref().and_then(|key| RecoveryGroups::of(key).ok());
        let asked = key
            .as_ref()
            .and_then(|key| key.choose(self.backups.randomness.as_ref()).ok());
        // Only one that waits is of a rotation: the first one of all is of the first start.
        let waits = made.waiting_recipient.zip(made.allowed_by).zip(made.fingerprint);
        let (Some(groups), Some(asked), Some(((recipient, allowed_by), check_code))) = (key, asked, waits) else {
            self.forget_new_recovery_key();
            return Err(NotAllowed::Failed);
        };
        Ok(NewRecoveryKey {
            groups,
            asked,
            check_code,
            recipient,
            allowed_by,
            in_use,
            actor,
        })
    }

    /// Forget a recovery key that waits: the person cancelled it, or `ornis` started again and nobody has its groups. The one
    /// in use stays.
    pub fn forget_new_recovery_key(&self) {
        if let Some(task) = self.draw() {
            let _forgotten = self.backups.ask(task, &Ask::ForgetRecoveryKey {});
        }
    }

    /// The person typed the group that was asked of `new`: from here on it is the recovery key, and the next good backup
    /// deletes the earlier ones (BKP-2.5). With another group nothing changes, and it may be typed again.
    pub fn confirm_recovery_key(
        &self,
        (engine, assistants): (&Engine, &dyn Assistants),
        new: &NewRecoveryKey,
        typed: &str,
    ) -> Result<Rotated, NotRotated> {
        if !new.groups.is_group(new.asked, typed) {
            return Err(NotRotated::WrongGroup(wrong_group(new.asked)));
        }
        self.change_recovery_key((engine, assistants), new)
    }
}
