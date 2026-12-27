//! The last step of a backup: its name and its place in the list, and the deletion of the old ones (BKP-1.1, BKP-1.9).

use super::doors::{BackupDoors, FAILED};
use super::kept::{Ended, KeptBackup};
use super::steps::{Making, unfinished};
use ornis_backup::{BackupInstant, FileDigest, Kept, to_delete};
use ornis_durable::{Disk, DiskError};
use ornis_findings::Code;
use ornis_random::TaskIdentifier;
use ornis_task::Failure;
use std::path::PathBuf;

/// Whether `disk` has the file of `backup` with the content that the list says.
fn is_whole(disk: &dyn Disk, backup: &KeptBackup) -> Result<bool, Failure> {
    let content = disk.reader(&backup.file()?)?;
    let digest = content.map(|mut content| FileDigest::of(content.as_mut()));
    let digest = digest.transpose().map_err(|_| FAILED)?;
    Ok(digest.is_some_and(|digest| digest.to_hex() == backup.sha256))
}

/// Write in the list that `backup` is there, and that it ended so.
fn put_in_list(making: &Making, backup: &KeptBackup, outcome: Ended) -> Result<(), DiskError> {
    let is_good = outcome == Ended::Good;
    let entry = KeptBackup {
        outcome,
        code: (!is_good).then(|| Code::BackupIncomplete.as_str().to_owned()),
        ..backup.clone()
    };
    making.doors.kept.change(|kept| {
        let is_it = |known: &KeptBackup| known.instant == entry.instant && known.folder == entry.folder;
        match kept.backups.iter_mut().find(|known| is_it(known)) {
            Some(known) => *known = entry,
            None => kept.backups.push(entry),
        }
    })
}

/// Give the backup its name. The list has it before that as one that failed, and as a good one only after it: a cut at any
/// point leaves no file that the list does not name, nor a good backup without its file.
pub(super) fn keep(making: &Making, _: TaskIdentifier) -> Result<(), Failure> {
    let (_, disk) = making.doors.folder()?;
    let unfinished = unfinished()?;
    let backup = match making.made() {
        Some(made) => {
            put_in_list(making, &made, Ended::Failed)?;
            disk.rename(&unfinished, &made.file()?)?;
            made
        }
        // After a cut: once it has its name, it is the last one of the list, and was checked before.
        None => {
            let known = making.doors.kept.now();
            let last = known.here().next_back().cloned().ok_or(FAILED)?;
            let has_no_name = disk.files()?.iter().any(|(name, _)| *name == unfinished);
            let is_it = !has_no_name && is_whole(disk.as_ref(), &last)?;
            is_it.then_some(last).ok_or(FAILED)?
        }
    };
    Ok(put_in_list(making, &backup, Ended::Good)?)
}

/// Take away the backup that got its name. When its disk is not there any more, the list keeps it as one that failed, and
/// the next good one deletes it.
pub(super) fn forget(making: &Making, _: TaskIdentifier) -> Result<(), Failure> {
    let Some(made) = making.made() else {
        return forget_without_file(making);
    };
    let deleted = making.doors.folder().and_then(|(_, disk)| delete(disk.as_ref(), &made));
    if deleted.is_err() {
        return Ok(put_in_list(making, &made, Ended::Failed)?);
    }
    let is_it = |known: &KeptBackup| known.instant == made.instant && known.folder == made.folder;
    Ok(making
        .doors
        .kept
        .change(|kept| kept.backups.retain(|known| !is_it(known)))?)
}

/// Take the last backup from the list when its folder is there and its file is not: an undo that a full disk stopped had
/// deleted it, and the one that goes on does not know which it was.
fn forget_without_file(making: &Making) -> Result<(), Failure> {
    let known = making.doors.kept.now();
    let (Some(last), Ok((_, disk))) = (known.here().next_back(), making.doors.folder()) else {
        return Ok(());
    };
    if last.bytes == 0 || disk.reader(&last.file()?)?.is_some() {
        return Ok(());
    }
    let is_it = |known: &KeptBackup| known.instant == last.instant && known.folder == last.folder;
    Ok(making
        .doors
        .kept
        .change(|kept| kept.backups.retain(|known| !is_it(known)))?)
}

/// Delete the old backups (BKP-1.1), and those of an earlier recovery key (BKP-2.5), once `made` is good: only what the list names and has the content that it says (BKP-1.9). One that cannot
/// be deleted now stays in the list, for the next time. It is no step of the task: once one is deleted, the new one is not
/// undone any more.
pub(super) fn delete_old(doors: &BackupDoors, made: &KeptBackup, keep: Kept) {
    let Ok((folder, disk)) = doors.folder() else {
        return;
    };
    let kept = doors.kept.now();
    let old = to_delete(&kept.to_decide(), made.instant, keep, &doors.zone.zone());
    let is_of_another = |backup: &KeptBackup| backup.recovery.is_some() && backup.recovery != made.recovery;
    let is_old = |backup: &KeptBackup| old.contains(&backup.instant) || is_of_another(backup);
    let gone = |backup: &&KeptBackup| is_old(backup) && delete(disk.as_ref(), backup).is_ok();
    let gone: Vec<BackupInstant> = kept.here().filter(gone).map(|backup| backup.instant).collect();
    let is_gone = |path: &PathBuf, instant| *path == folder.path && gone.contains(&instant);
    // On a full disk the list still names files that are gone, which is no failure at the next time.
    let _kept = doors
        .kept
        .change(|kept| kept.backups.retain(|backup| !is_gone(&backup.folder, backup.instant)));
}

/// Delete the file of `backup` from `disk`; one with another content is of somebody else, and stays.
fn delete(disk: &dyn Disk, backup: &KeptBackup) -> Result<(), Failure> {
    if is_whole(disk, backup)? {
        disk.remove(&backup.file()?)?;
    }
    Ok(())
}
