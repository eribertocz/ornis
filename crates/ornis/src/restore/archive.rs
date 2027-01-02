//! The archive of what was before a restore (BKP-5.2): a backup in every way, but for its name and for who deletes it.

use super::doors::FAILED;
use super::putting::Restoring;
use crate::backup::keeping::{delete, forget_archives, keep};
use crate::backup::steps::{Making, copy, forget_copies, pause, verify, write};
use crate::backup::{Kind, Plan};
use ornis_backup::{AUTHORITY, PROVIDER};
use ornis_catalog::{ErrorKey, ErrorMessage};
use ornis_findings::Code;
use ornis_random::TaskIdentifier;
use ornis_task::Failure;
use std::sync::Mutex;

impl Restoring {
    fn making(&self) -> Result<Making, Failure> {
        let doors = self.doors.backups.clone();
        let without = self.before.without.clone();
        let mut plan = doors.plan().ok_or(FAILED)?;
        plan.modules
            .retain(|module| !without.iter().any(|part| *part == module.owner.as_str()));
        Ok(Making {
            // Every module stops, also where a backup would stop none.
            plan: Plan {
                services: self.doors.services()?,
                ..plan
            },
            doors,
            kind: if without.is_empty() {
                Kind::Archive
            } else {
                Kind::Partial
            },
            without,
            gave_back: Default::default(),
            made: Mutex::default(),
        })
    }

    /// Keep the installation as it is now, whole and verified, where there is one. After a cut it is made again: what is
    /// restored later never changes before it is kept.
    pub fn archive(&self, task: TaskIdentifier) -> Result<(), Failure> {
        if !self.before.is_over {
            return Ok(());
        }
        let making = self.making()?;
        self.delete_archives(&making)?;
        pause(&making, task)?;
        let done = copy(&making, task).and_then(|()| verify(&making, task));
        let done = done.and_then(|()| write(&making, task));
        done.map_err(|failure| self.of_part(failure))?;
        making.doors.clear_copies(task);
        // The clock may say an instant again: an earlier archive, which may be the file that is restored, is never replaced.
        let (_, disk) = making.doors.folder()?;
        let made = making.made().ok_or(FAILED)?;
        let is_new = disk.reader(&made.file()?)?.is_none();
        is_new.then_some(()).ok_or(FAILED)?;
        keep(&making, task)
    }

    /// `failure`, which names the part that it is of and not a program or a file of it: a person may say that the archive goes
    /// without that part (BKP-5.13).
    fn of_part(&self, failure: Failure) -> Failure {
        let Failure::Error(error) = &failure else {
            return failure;
        };
        let Some(item) = error.value("item") else {
            return failure;
        };
        let Ok(installation) = self.doors.installation() else {
            return failure;
        };
        let modules = installation.modules().iter().map(|(module, _)| module.as_str());
        let is_it = |part: &&str| item == *part || item.starts_with(&format!("ornis-{part}-"));
        let Some(part) = modules.chain([PROVIDER, AUTHORITY]).find(is_it) else {
            return failure;
        };
        self.known().unreadable = Some(part.to_owned());
        let error = ErrorMessage::new(ErrorKey::RESTORE_UNREADABLE, Some(Code::BackupIncomplete.as_str()));
        Failure::Error(error.with("item", part))
    }

    /// Nothing was restored: what was kept for it goes.
    pub fn forget_archive(&self, task: TaskIdentifier) -> Result<(), Failure> {
        if !self.before.is_over {
            return Ok(());
        }
        let making = self.making()?;
        forget_copies(&making, task)?;
        making.forget_unfinished()?;
        self.delete_archives(&making)
    }

    /// Delete the archives that this restore made.
    fn delete_archives(&self, making: &Making) -> Result<(), Failure> {
        let known = making.doors.kept.now();
        let own = known.backups.iter().filter(|backup| backup.kind != Kind::Backup);
        let own: Vec<_> = own.skip(self.before.archives).cloned().collect();
        if own.is_empty() {
            return Ok(());
        }
        // One whose disk is not there any more stays in the list, as the file does in its folder.
        let Ok((_, disk)) = making.doors.folder() else {
            return Ok(());
        };
        own.iter().try_for_each(|archive| delete(disk.as_ref(), archive))?;
        Ok(forget_archives(&making.doors.kept, &own)?)
    }
}
