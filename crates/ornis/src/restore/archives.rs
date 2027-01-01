//! The archives of the restores that were made: what undoes the last one, and their deletion (BKP-5.2, BKP-5.5, BKP-5.13).

use super::after::is_done;
use super::file::Source;
use super::restores::Restores;
use crate::backup::keeping::{delete, forget_archives, is_whole};
use crate::backup::{KeptBackup, Kind};
use crate::identity::{Authorized, RECOVERY_KEY};
use ornis_access::{ConfirmationRequired, ConfirmedAction};
use ornis_record::{Action, Entry, NewEntry, Outcome, Target, TargetMember};
use ornis_task::Failure;
use std::sync::PoisonError;

/// Why an archive was not deleted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotDeleted {
    /// It was not confirmed.
    Unconfirmed(ConfirmationRequired),
    /// The list has no such archive in the folder in use.
    Unknown,
    /// The disk failed, or the folder is not there.
    Failed(Failure),
}

impl Restores {
    /// The archive that the last restore or undo made, in the folder in use, as the list says it. `None` once it was deleted, and when
    /// that one is partial: an earlier archive is a backup to restore, and never the undo of what came after (BKP-5.5, BKP-5.13).
    fn of_the_last(&self) -> Option<KeptBackup> {
        let kept = self.doors.backups.kept.now();
        // The last one of any folder is of the last restore: one of before in the folder in use is not.
        let last = kept.backups.iter().rev().find(|known| known.kind != Kind::Backup)?;
        let is_here = kept.folder.as_ref().is_some_and(|folder| folder.path == last.folder);
        (is_here && last.kind == Kind::Archive).then_some(())?;
        let record = self.engine.record.lock().unwrap_or_else(PoisonError::into_inner);
        let entries = record.read(1, usize::MAX).ok()?;
        drop(record);
        // One that did not end well took its own archive away.
        let is_a_good_restore = |entry: &Entry| {
            let outcome = entry.target.known.outcome();
            entry.action.known() == Some(Action::Restore) && matches!(outcome, Some(Outcome::Done | Outcome::Finished))
        };
        let mut later = entries.iter().rev().take_while(|entry| !is_a_good_restore(entry));
        let is_deleted = later.any(|entry| match entry.action.known() {
            Some(Action::ArchiveRemoved) => true,
            // Another recovery key deletes every archive that it reaches (BKP-5.2).
            Some(Action::KeyRotated) => {
                entry.target.known.get(TargetMember::Item) == Some(RECOVERY_KEY) && is_done(entry)
            }
            _ => false,
        });
        (!is_deleted).then(|| last.clone())
    }

    /// The archive that undoes the last restore, whose file is whole.
    pub fn archive(&self) -> Option<Source> {
        let (folder, disk) = self.doors.backups.folder().ok()?;
        let last = self.of_the_last()?;
        is_whole(disk.as_ref(), &last).unwrap_or(false).then_some(())?;
        Some(Source {
            folder: folder.path,
            file: last.file().ok()?,
            kind: Kind::Archive,
        })
    }

    /// The same by its name and its size alone, for a page that asks often: whoever undoes reads the whole of it.
    pub fn offered(&self) -> Option<(KeptBackup, Source)> {
        let (folder, disk) = self.doors.backups.folder().ok()?;
        let last = self.of_the_last()?;
        let file = last.file().ok()?;
        let files = disk.files().ok()?;
        files.contains(&(file.clone(), last.bytes)).then(|| {
            let source = Source {
                folder: folder.path,
                file,
                kind: Kind::Archive,
            };
            (last, source)
        })
    }

    /// The name of the last archive, when it is a partial one.
    pub(super) fn partial_archive(&self) -> Option<String> {
        let kept = self.doors.backups.kept.now();
        let last = kept.archives().next_back().filter(|last| last.kind == Kind::Partial)?;
        Some(last.file().ok()?.as_str().to_owned())
    }

    /// Delete `archive`, for an administrator that confirmed it: the restore before it is not undone any more (BKP-5.2).
    pub fn delete_archive(&self, authorized: Authorized, archive: &Source) -> Result<(), NotDeleted> {
        let actor = authorized.actor_of(ConfirmedAction::DeleteArchive);
        let actor = actor.map_err(NotDeleted::Unconfirmed)?;
        let doors = &self.doors.backups;
        let (_, disk) = doors.folder().map_err(NotDeleted::Failed)?;
        let kept = doors.kept.now();
        let is_it =
            |known: &&KeptBackup| known.folder == archive.folder && known.file().is_ok_and(|file| file == archive.file);
        let known = kept.archives().find(is_it).ok_or(NotDeleted::Unknown)?;
        // The entry comes first: nothing is deleted that the record does not say.
        let entry = NewEntry {
            actor,
            action: Action::ArchiveRemoved,
            target: Target::new().with(TargetMember::Item, known.instant.written()),
            task: self.draw().map_err(|_| NotDeleted::Unknown)?,
        };
        let mut record = self.engine.record.lock().unwrap_or_else(PoisonError::into_inner);
        let written = record.append(self.engine.clock.as_ref(), entry);
        written.map_err(|error| NotDeleted::Failed(error.0.into()))?;
        drop(record);
        delete(disk.as_ref(), known).map_err(NotDeleted::Failed)?;
        let forgotten = forget_archives(&doors.kept, std::slice::from_ref(known));
        forgotten.map_err(|error| NotDeleted::Failed(error.into()))
    }
}
