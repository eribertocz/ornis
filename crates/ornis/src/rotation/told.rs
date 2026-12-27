//! What a rotation says in the notices.

use super::running::{RECOVERY_TASK, Rotations};
use crate::backup::{Answer, Ask};
use crate::network::Change;
use ornis_notices::Cause;
use ornis_random::TaskIdentifier;
use ornis_task::Settled;

/// The notice of a new check code whose sheet is not kept (BKP-2.6), by what the backup helper says of its keys.
pub fn check_code_notice(told: &Answer) -> Change {
    let is_missing = told.waiting_fingerprint.is_some() && told.is_sheet_kept != Some(true);
    if is_missing {
        Change::Found(Cause::CheckCodeNotKept)
    } else {
        Change::Solved(Cause::CheckCodeNotKept)
    }
}

impl Rotations {
    /// The notice of the check code as it is now; none while the helper does not answer.
    pub fn look(&self) -> Vec<Change> {
        let task = TaskIdentifier::draw(self.backups.randomness.as_ref()).ok();
        let told = task.and_then(|task| self.backups.ask(task, &Ask::Describe {}).ok());
        told.iter().map(check_code_notice).collect()
    }

    /// What a task that a cut or a failure left says, now that it is `settled`.
    pub fn told_of_settled(&self, settled: &Settled) -> Vec<Change> {
        let is_new_key = settled.assistant == RECOVERY_TASK && settled.finished;
        let changed = is_new_key.then_some(Change::Happened(Cause::RecoveryKeyChanged));
        changed.into_iter().chain(self.look()).collect()
    }
}
