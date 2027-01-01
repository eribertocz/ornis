//! The archives of the restores that were made: what undoes the last one, and their deletion (BKP-5.2, BKP-5.5, BKP-5.13).

use super::file::Source;
use super::restores::Restores;
use crate::backup::keeping::{delete, forget_archives, is_whole};
use crate::backup::{KeptBackup, Kind};
use crate::identity::Authorized;
use ornis_access::{ConfirmationRequired, ConfirmedAction};
use ornis_record::{Action, NewEntry, Target, TargetMember};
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
    /// The archive that undoes the last restore: the last one of the folder in use whose file is there, as the list says it.
    pub fn archive(&self) -> Option<Source> {
        let (folder, disk) = self.doors.backups.folder().ok()?;
        let kept = self.doors.backups.kept.now();
        let is_there = |archive: &&KeptBackup| is_whole(disk.as_ref(), archive).unwrap_or(false);
        // Nothing is undone from a partial one, nor from an older one than that (BKP-5.13).
        let last = kept
            .archives()
            .rfind(is_there)
            .filter(|last| last.kind == Kind::Archive)?;
        Some(Source {
            folder: folder.path,
            file: last.file().ok()?,
            kind: Kind::Archive,
        })
    }

    /// The same by its name and its size alone, for a page that asks often: whoever undoes reads the whole of it.
    pub fn offered(&self) -> Option<(KeptBackup, Source)> {
        let (folder, disk) = self.doors.backups.folder().ok()?;
        let files = disk.files().ok()?;
        let is_there = |archive: &&KeptBackup| {
            let name = archive.file().ok();
            files
                .iter()
                .any(|(file, bytes)| Some(file) == name.as_ref() && *bytes == archive.bytes)
        };
        let kept = self.doors.backups.kept.now();
        let last = kept
            .archives()
            .rfind(is_there)
            .filter(|last| last.kind == Kind::Archive)?;
        let source = Source {
            folder: folder.path,
            file: last.file().ok()?,
            kind: Kind::Archive,
        };
        Some((last.clone(), source))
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
