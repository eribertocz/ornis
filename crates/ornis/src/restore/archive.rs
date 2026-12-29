//! The archive of what was before a restore (BKP-5.2): a backup in every way, but for its name and for who deletes it.

use super::doors::FAILED;
use super::putting::Restoring;
use crate::backup::keeping::{delete, forget_archives, keep};
use crate::backup::steps::{Making, copy, forget_copies, pause, verify, write};
use crate::backup::{Kind, Plan};
use ornis_random::TaskIdentifier;
use ornis_task::Failure;
use std::sync::Mutex;

impl Restoring {
    fn making(&self) -> Result<Making, Failure> {
        let doors = self.doors.backups.clone();
        Ok(Making {
            // Every module stops, also where a backup would stop none.
            plan: Plan {
                services: self.doors.services()?,
                ..doors.plan().ok_or(FAILED)?
            },
            doors,
            kind: Kind::Archive,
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
        copy(&making, task)?;
        verify(&making, task)?;
        write(&making, task)?;
        making.doors.clear_copies(task);
        // The clock may say an instant again: an earlier archive, which may be the file that is restored, is never replaced.
        let (_, disk) = making.doors.folder()?;
        let made = making.made().ok_or(FAILED)?;
        let is_new = disk.reader(&made.file()?)?.is_none();
        is_new.then_some(()).ok_or(FAILED)?;
        keep(&making, task)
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
        let own = known.backups.iter().filter(|backup| backup.kind == Kind::Archive);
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
