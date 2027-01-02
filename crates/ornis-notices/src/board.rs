//! The notices that are open now, kept in `notices.json` (PRC-7.4).

use crate::cause::{Cause, Severity};
use crate::mail::{Letter, Mail};
use crate::person::{Addressee, Person, Viewer};
use ornis_durable::{Disk, DiskError, DocumentError, FileName, Version, read_document, replace_document};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::time::SystemTime;

/// The file of the notices.
pub const NOTICES_FILE: &str = "notices.json";

/// One notice.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Notice {
    /// Why there is one.
    pub cause: Cause,
    /// Who sees it.
    pub addressee: Addressee,
    /// How often its cause happened (NTC-1.5).
    pub count: u32,
    /// When its cause first happened.
    #[serde(with = "ornis_clock::instant")]
    pub since: SystemTime,
    /// Whether a person closed it; its cause goes on (NTC-1.4). While it is severe it is shown all
    /// the same, and it is closed again when it goes back to attention (NTC-1.9).
    closed: bool,
    /// How severe it was, at most, when it was sent by mail; `None` when it was not (NTC-1.9).
    mailed: Option<Severity>,
}

impl Notice {
    /// Whether it is shown to those who may see it.
    fn is_open(&self) -> bool {
        !self.closed || self.cause.severity() == Severity::Severe
    }
}

/// A severe notice cannot be closed without solving it (NTC-1.4), and one that is not on the
/// board, or is for others, cannot be closed at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CannotClose;

impl fmt::Display for CannotClose {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the notice cannot be closed")
    }
}

impl std::error::Error for CannotClose {}

/// The document of `notices.json`: every notice whose cause is not solved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Board {
    version: Version<1>,
    notices: Vec<Notice>,
    /// The last entry of the record whose action is already among the notices (ACS-3.7), written with them in one
    /// step: a cut neither loses one nor counts it twice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    told: Option<u64>,
}

fn file() -> Result<FileName, DiskError> {
    FileName::new(NOTICES_FILE).ok_or(DiskError::Refused)
}

impl Board {
    /// The notices of the state folder; none when it has no such file.
    pub fn read(disk: &dyn Disk) -> Result<Self, DocumentError> {
        Ok(read_document(disk, &file()?)?.unwrap_or_default())
    }

    /// Keep them, durable when it returns.
    pub fn keep(&self, disk: &dyn Disk) -> Result<(), DocumentError> {
        replace_document(disk, &file()?, self)
    }

    /// The cause happened `times` times more, such as a backup that failed.
    pub fn happened(&mut self, cause: Cause, times: u32, now: SystemTime) {
        let addressee = cause.addressee();
        let notice = self.observed(cause, addressee, now);
        notice.count = notice.count.saturating_add(times);
    }

    /// The cause happened once more, and one person is told instead of those who act on it: an
    /// administrator who was removed, for example (NTC-1.2).
    pub fn happened_for(&mut self, person: Person, cause: Cause, now: SystemTime) {
        let notice = self.observed(cause, Addressee::Person(person), now);
        notice.count = notice.count.saturating_add(1);
    }

    /// The cause is there now, such as a disk with little room: looking at it again is not
    /// another occurrence.
    pub fn found(&mut self, cause: Cause, now: SystemTime) {
        let addressee = cause.addressee();
        let notice = self.observed(cause, addressee, now);
        notice.count = notice.count.max(1);
    }

    /// The notice of `cause`, new or as it was, with what the cause says now.
    fn observed(&mut self, cause: Cause, addressee: Addressee, now: SystemTime) -> &mut Notice {
        let same = |notice: &Notice| notice.addressee == addressee && notice.cause.is_same(&cause);
        let position = self.notices.iter().position(same).unwrap_or(self.notices.len());
        if position == self.notices.len() {
            self.notices.push(Notice {
                cause: cause.clone(),
                addressee,
                count: 0,
                since: now,
                closed: false,
                mailed: None,
            });
        }
        let notice = &mut self.notices[position];
        notice.cause = cause;
        notice
    }

    /// The cause is solved: its notice disappears (NTC-1.4).
    pub fn solved(&mut self, cause: &Cause) {
        self.notices.retain(|notice| !notice.cause.is_same(cause));
    }

    /// Whether the cause is not solved, also when a person closed its notice.
    pub fn has(&self, cause: &Cause) -> bool {
        self.notices.iter().any(|notice| notice.cause.is_same(cause))
    }

    /// The roles that differ from the record are only those of `causes` (ACS-1.10): the notices of any
    /// other person are solved.
    pub fn keep_only_roles_of(&mut self, causes: &[Cause]) {
        let differs = |cause: &Cause| causes.iter().any(|other| other.is_same(cause));
        self.notices
            .retain(|notice| !matches!(notice.cause, Cause::RolesDiffer { .. }) || differs(&notice.cause));
    }

    /// The folders of the backups that count are only `folders`: the notices of any other, which was in use or chosen
    /// before, are solved (BKP-1.7, BKP-1.8).
    pub fn keep_only_backup_folders(&mut self, folders: &[String]) {
        self.notices.retain(|notice| match &notice.cause {
            Cause::BackupFolderAbsent { folder } | Cause::BackupNoneInFolder { folder } => folders.contains(folder),
            _ => true,
        });
    }

    /// Close the notice of `cause` for `viewer`, who sees it. It stays closed while its cause
    /// lasts; one that only tells of something done disappears.
    pub fn close(&mut self, cause: &Cause, viewer: &Viewer) -> Result<(), CannotClose> {
        let seen = |notice: &&mut Notice| viewer.is(&notice.addressee) && notice.cause.is_same(cause);
        let notice = self.notices.iter_mut().find(seen).ok_or(CannotClose)?;
        if notice.cause.severity() == Severity::Severe {
            return Err(CannotClose);
        }
        if notice.cause.ends_when_closed() {
            self.solved(cause);
        } else {
            notice.closed = true;
        }
        Ok(())
    }

    /// The last entry of the record that was told; `None` before the first time.
    pub const fn told(&self) -> Option<u64> {
        self.told
    }

    /// Everything up to the entry `entry` of the record was told.
    pub const fn tell_up_to(&mut self, entry: u64) {
        self.told = Some(entry);
    }

    /// The notices that `viewer` sees (NTC-1.2), the severe ones first, then the oldest.
    pub fn seen_by(&self, viewer: &Viewer) -> Vec<&Notice> {
        let open = |notice: &&Notice| notice.is_open() && viewer.is(&notice.addressee);
        let mut seen: Vec<&Notice> = self.notices.iter().filter(open).collect();
        seen.sort_by_key(|notice| (std::cmp::Reverse(notice.cause.severity()), notice.since));
        seen
    }

    /// The severe notices, which the start screen of the console and `ornis rescue` show to
    /// anyone when nobody can sign in (NTC-1.7); none while somebody can.
    pub fn without_sign_in(&self, somebody_can_sign_in: bool) -> Vec<&Notice> {
        let severe = |notice: &&Notice| notice.cause.severity() == Severity::Severe;
        let notices = self.notices.iter().filter(severe);
        notices.filter(|_| !somebody_can_sign_in).collect()
    }

    /// Send by mail, once, each open notice of a person who can no longer sign in (NTC-1.2), and
    /// once more when it becomes severe (NTC-1.9). One that fails is tried at the next call. It is
    /// called only where a mail server is configured.
    pub fn send(&mut self, mail: &dyn Mail, can_sign_in: impl Fn(&Person) -> bool, letter: impl Fn(&Notice) -> Letter) {
        for notice in self.notices.iter_mut().filter(|notice| notice.is_open()) {
            let severity = Some(notice.cause.severity());
            if let Addressee::Person(person) = &notice.addressee
                && notice.mailed < severity
                && !can_sign_in(person)
                && mail.send(person, &letter(notice)).is_ok()
            {
                notice.mailed = severity;
            }
        }
    }
}
