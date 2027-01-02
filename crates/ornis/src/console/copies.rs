//! The backups, their folder and how many are kept (BKP-1, BKP-3): what the page shows, and what a person changes.

use super::backing::{told, told_of};
use super::behind::Behind;
use super::drawn::colons;
use super::moment::{clock, moment};
use super::operations::body;
use crate::backup::{Ask, Backups, Ended, KeptBackup, KeptBackups, NotAllowed, NotChosen};
use crate::disks::Where;
use crate::settings::target_of;
use ornis_access::ConfirmedAction;
use ornis_backup::{BackupInstant, Good, Kept, to_delete};
use ornis_catalog::Key;
use ornis_clock::Zone;
use ornis_configuration::{BACKUP_DAILY, BACKUP_FOLDER, BACKUP_WEEKLY, with_backup};
use ornis_console::{Call, Fresh, Given, Refusal};
use ornis_record::{Action, Outcome, TargetMember};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

/// How many may be kept (BKP-1.8).
const DAILY: std::ops::RangeInclusive<u32> = 1..=31;
const WEEKLY: std::ops::RangeInclusive<u32> = 0..=52;

/// `BackupChange` of the document.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    folder: PathBuf,
    daily: u32,
    weekly: u32,
}

/// What a change is, beside what there is now.
struct Changed {
    folder: Option<PathBuf>,
    daily: Option<u32>,
    weekly: Option<u32>,
    is_fewer: bool,
}

/// `Folder` of the document: no system says the name of its disk to `ornis`.
pub(super) fn written_folder(path: &Path) -> Value {
    json!({ "label": null, "place": path.display().to_string() })
}

/// A number of the document.
fn number(number: usize) -> u32 {
    u32::try_from(number).unwrap_or(u32::MAX)
}

fn kept_of(daily: u32, weekly: u32) -> Kept {
    let size = |number: u32| usize::try_from(number).unwrap_or(usize::MAX);
    Kept {
        daily: size(daily),
        weekly: size(weekly),
    }
}

/// `keep` of the document.
fn written_keep(kept: Kept) -> Value {
    json!({ "daily": number(kept.daily), "weekly": number(kept.weekly) })
}

impl Behind {
    pub(super) fn own_backups(&self) -> Result<&Backups, Refusal> {
        self.backups.as_ref().ok_or(Refusal::failed())
    }

    /// `FolderChoice` of the document.
    fn written_choice(&self, path: &Path, is_there: bool) -> Value {
        json!({
            "path": path.display().to_string(),
            "folder": written_folder(path),
            "kind": self.disks.place_of(path).as_str(),
            "free_bytes": if is_there { self.disks.free(path) } else { None },
        })
    }

    /// Whether the text of `folder`, which a browser sent, is that of a folder of a person: it is asked before anything looks at it.
    pub(super) fn check_path(&self, folder: &Path) -> Result<(), Refusal> {
        let doors = &self.own_backups()?.doors;
        doors.check_path(folder).map_err(|error| not_allowed(&error))
    }

    /// The disks that are there, but `others`, and those of the system only when `with_system`.
    pub(super) fn choices(&self, others: Option<&Path>, with_system: bool) -> Vec<Value> {
        let disks = self.disks.connected().into_iter();
        let disks = disks.filter(|disk| others != Some(disk.as_path()));
        let disks = disks.filter(|disk| with_system || self.disks.place_of(disk) != Where::System);
        disks.map(|disk| self.written_choice(&disk, true)).collect()
    }

    /// When every key was rotated, the earliest first, after the first entry of all.
    fn rotations(&self) -> Vec<SystemTime> {
        let entries = self.entries();
        let is_rotation = |entry: &&ornis_record::Entry| {
            let target = &entry.target.known;
            let is_every = matches!(target.get(TargetMember::Item), Some("keys" | "keys-and-root"));
            entry.action.known() == Some(Action::KeyRotated) && is_every && target.outcome() != Some(Outcome::Undone)
        };
        let first = entries.first().map(|entry| entry.instant);
        let rotated = entries.iter().filter(is_rotation).map(|entry| entry.instant);
        first.into_iter().chain(rotated).collect()
    }

    /// The check code in use, and the one whose sheet nobody said to have kept, each as `CheckCode` of the document.
    pub(super) fn check_codes(&self) -> Result<(Value, Option<Value>), Refusal> {
        let told = self.own_backups()?.doors.ask(self.draw()?, &Ask::Describe {});
        let told = told.map_err(|_| Refusal::failed())?;
        let (zone, mut since) = (self.doors.zone.zone(), self.rotations());
        let written = |code: &str, since: Option<SystemTime>| {
            let since = since.unwrap_or_else(|| self.doors.clock.now());
            json!({ "fingerprint": colons(code), "since": moment(since, &zone) })
        };
        let waiting = told.waiting_fingerprint.as_deref();
        let waiting = waiting.map(|code| written(code, since.pop()));
        let in_use = told.fingerprint.as_deref().ok_or(Refusal::failed())?;
        let is_kept = told.is_sheet_kept == Some(true);
        Ok((written(in_use, since.pop()), waiting.filter(|_| !is_kept)))
    }

    /// What `change` is beside what there is.
    fn changed(&self, change: Change) -> Result<Changed, Refusal> {
        if !DAILY.contains(&change.daily) || !WEEKLY.contains(&change.weekly) {
            return Err(Refusal::malformed());
        }
        let backups = self.own_backups()?;
        let (now, folder) = (backups.keep.now(), backups.doors.kept.now().folder);
        let (daily, weekly) = (number(now.daily), number(now.weekly));
        Ok(Changed {
            folder: Some(change.folder).filter(|chosen| folder.is_none_or(|folder| folder.path != *chosen)),
            is_fewer: change.daily < daily || change.weekly < weekly,
            daily: Some(change.daily).filter(|chosen| *chosen != daily),
            weekly: Some(change.weekly).filter(|chosen| *chosen != weekly),
        })
    }
}

/// Why a folder is refused, as a person reads it.
pub(super) fn not_allowed(error: &NotAllowed) -> Refusal {
    let NotAllowed::Refused(error, next) = error else {
        return Refusal::failed();
    };
    Refusal {
        status: 409,
        next: next.map(Key::identifier),
        ..told_of(error)
    }
}

/// `getBackups`.
pub(super) fn read(behind: &Arc<Behind>, _: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let (zone, now) = (behind.doors.zone.zone(), behind.doors.clock.now());
    let backups = behind.own_backups()?;
    let kept = backups.doors.kept.now();
    let test = kept.tested.as_ref().map_or_else(
        || json!({ "state": "never", "at": null }),
        |tested| {
            let state = if tested.outcome == Ended::Good {
                "passed"
            } else {
                "failed"
            };
            json!({ "state": state, "at": moment(tested.instant.time(), &zone) })
        },
    );
    // One that failed left no file.
    let there = kept.here().rev().filter(|backup| backup.bytes > 0);
    let written = |backup: &KeptBackup| json!({ "at": moment(backup.instant.time(), &zone), "good": backup.outcome == Ended::Good, "bytes": backup.bytes });
    let folder = backups.doors.folder().ok();
    let room = folder.and_then(|(folder, _)| backups.doors.volumes.room(&folder.path).ok());
    Ok(Given::read(json!({
        "clock": clock(now, &zone),
        "summary": behind.summary(now, &zone),
        "test": test,
        "kept": there.map(written).collect::<Vec<_>>(),
        "free_bytes": room.map(|room| room.free),
        "keep": written_keep(backups.keep.now()),
        "seals": behind.written_seals()?,
    })))
}

/// The folders of before that still have backups.
fn earlier_of(kept: &KeptBackups) -> Vec<Value> {
    let in_use = kept.folder.as_ref().map(|folder| &folder.path);
    let all = kept.backups.iter().filter(|backup| backup.bytes > 0);
    let all: BTreeSet<&PathBuf> = all.map(|backup| &backup.folder).collect();
    let earlier = all.into_iter().filter(|folder| Some(*folder) != in_use);
    earlier.map(|folder| written_folder(folder)).collect()
}

/// `getBackupSettings`.
pub(super) fn settings(behind: &Arc<Behind>, _: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let (zone, now) = (behind.doors.zone.zone(), behind.doors.clock.now());
    let backups = behind.own_backups()?;
    let kept = backups.doors.kept.now();
    let in_use = kept.folder.as_ref().ok_or(Refusal::failed())?.path.clone();
    let mut folders = vec![behind.written_choice(&in_use, backups.doors.folder().is_ok())];
    folders.extend(behind.choices(Some(&in_use), true));
    Ok(Given::read(json!({
        "clock": clock(now, &zone),
        "in_use": in_use.display().to_string(),
        "folders": folders,
        "keep": written_keep(backups.keep.now()),
        "backup_bytes": kept.last_good().map(|backup| backup.bytes),
        "check_code": behind.check_codes()?.0,
        "earlier": earlier_of(&kept),
    })))
}

/// How many of `kept` the next good backup deletes, at `now`, when `keep` are kept.
fn deleted(kept: &KeptBackups, now: SystemTime, keep: Kept, zone: &Zone) -> usize {
    let next = BackupInstant::of(now);
    let mut all = kept.to_decide();
    all.push(Good {
        instant: next,
        is_good: true,
    });
    to_delete(&all, next, keep, zone).len()
}

/// `countDeletedBackups`.
pub(super) fn count(behind: &Arc<Behind>, call: &Call, _: Option<&Fresh>) -> Result<Given, Refusal> {
    let asked = |name: &str| call.query.get(name).and_then(|text| text.parse::<u32>().ok());
    let daily = asked("daily").filter(|daily| DAILY.contains(daily));
    let weekly = asked("weekly").filter(|weekly| WEEKLY.contains(weekly));
    let (daily, weekly) = daily.zip(weekly).ok_or(Refusal::malformed())?;
    let kept = behind.own_backups()?.doors.kept.now();
    let now = behind.doors.clock.now();
    let count = deleted(&kept, now, kept_of(daily, weekly), &behind.doors.zone.zone());
    Ok(Given::read(json!({ "count": count })))
}

/// Whether `changeBackupSettings` is confirmed: for another folder, or for fewer.
pub(super) fn confirms(behind: &Arc<Behind>, call: &Call) -> Result<bool, Refusal> {
    let changed = behind.changed(body(call)?)?;
    if let Some(folder) = &changed.folder {
        behind.check_path(folder)?;
    }
    Ok(changed.folder.is_some() || changed.is_fewer)
}

/// `changeBackupSettings`.
pub(super) fn change(behind: &Arc<Behind>, call: &Call, fresh: Option<&Fresh>) -> Result<Given, Refusal> {
    let changed = behind.changed(body(call)?)?;
    // No task that writes the configuration too is between the reading and the writing of it, and no permission moves beside one.
    let _alone = behind.alone()?;
    let needed = [
        (changed.folder.is_some(), ConfirmedAction::ChangeBackupFolder),
        (changed.is_fewer, ConfirmedAction::KeepFewerBackups),
    ];
    for (_, action) in needed.into_iter().filter(|(is_needed, _)| *is_needed) {
        let fresh = fresh.ok_or(Refusal::unconfirmed())?;
        drop(behind.entrance.authorize(action, &call.person, fresh)?);
    }
    let backups = behind.own_backups()?;
    let notes = match &changed.folder {
        Some(folder) => backups.doors.try_folder(folder).map_err(|error| match error {
            NotChosen::NotAllowed(error) => not_allowed(&error),
            NotChosen::NoRoom(failure) => Refusal {
                status: 409,
                ..told(&failure)
            },
        })?,
        None => None,
    };
    write(behind, call, &changed).inspect_err(|_| {
        if changed.folder.is_some() {
            backups.doors.allow_again();
        }
    })?;
    let (now, maker) = (backups.keep.now(), behind.maker.as_ref());
    backups.keep.set(Kept {
        daily: changed.daily.map_or(now.daily, |daily| kept_of(daily, 0).daily),
        weekly: changed.weekly.map_or(now.weekly, |weekly| kept_of(0, weekly).weekly),
    });
    let mut parameters = BTreeMap::new();
    if let Some((folder, maker)) = changed.folder.zip(maker) {
        parameters.insert("folder".to_owned(), folder.display().to_string());
        // Where `ornis` does not see it yet, the backups follow it once it does (BKP-1.7).
        let _later = backups.doors.adopt(&folder);
        maker.wanted.set(folder);
    }
    Ok(Given {
        parameters,
        notes: notes.map(note_of).into_iter().collect(),
        ..Given::default()
    })
}

/// `Note` of the document, for a text without words of its own.
pub(super) fn note_of(key: Key) -> Value {
    json!({ "text": key.identifier(), "parameters": {} })
}

/// Write `changed` in the configuration, with an entry for each key. Whoever calls it holds the lock of the tasks.
fn write(behind: &Behind, call: &Call, changed: &Changed) -> Result<(), Refusal> {
    let keys = [
        (changed.folder.is_some(), BACKUP_FOLDER),
        (changed.daily.is_some(), BACKUP_DAILY),
        (changed.weekly.is_some(), BACKUP_WEEKLY),
    ];
    let keys = keys.into_iter().filter(|(is_changed, _)| *is_changed);
    let entries = keys.map(|(_, key)| (Action::SettingChanged, target_of(key))).collect();
    let numbers = (changed.daily, changed.weekly);
    let written = behind.settings.write(&Behind::actor(&call.person), entries, |before| {
        with_backup(before, changed.folder.as_deref(), numbers)
    });
    written.map_err(|_| Refusal::failed())
}
