//! One copy of the head of the record: the stamps of two services, or a file in a folder.

use super::folder::SealFolders;
use super::stamps::{KeptStamp, StampsFile};
use ornis_configuration::StampAddress;
use ornis_durable::{Disk, DiskError, FileName};
use ornis_local_call::Caller;
use ornis_random::Randomness;
use ornis_record::{EntryDigest, HEAD_FILE, Record};
use ornis_seals::{Question, TimeStamping, TrustedRoots, answered};
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

/// The names of the files of a folder are `head-<entry>.json`.
const BEFORE: &str = "head-";
const AFTER: &str = ".json";

/// What the copies take from the computer.
#[derive(Clone)]
pub struct SealDoors {
    /// The way to the time-stamping services.
    pub stamping: Arc<dyn TimeStamping>,
    /// The roots that this computer trusts.
    pub roots: Arc<dyn TrustedRoots>,
    /// The folders of a person.
    pub folders: Arc<dyn SealFolders>,
    /// The stamps that are kept.
    pub stamps: StampsFile,
    /// The state folder, which has the head of the record.
    pub state: Arc<dyn Disk>,
    /// The record.
    pub record: Arc<Mutex<Record>>,
    /// Where the nonces come from.
    pub randomness: Arc<dyn Randomness + Send + Sync>,
    /// The way to the updater, which makes the folder.
    pub updater: Arc<dyn Caller>,
}

/// Where the copy is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// In two services, which prove when it existed.
    Stamps([StampAddress; 2]),
    /// In a folder on another disk: a copy, and no proof (BKP-4.2).
    Folder(PathBuf),
}

/// Why there is no copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotCopied {
    /// No service gave a right answer.
    Unreachable,
    /// The disk of the folder, or that of the state, did not take it.
    Disk(DiskError),
}

impl From<DiskError> for NotCopied {
    fn from(error: DiskError) -> Self {
        Self::Disk(error)
    }
}

/// Makes the copies of one kind.
#[derive(Clone)]
pub struct Copies {
    /// What it takes from the computer.
    pub doors: SealDoors,
    /// Where they go.
    pub kind: Kind,
}

/// The entry of the file `name` of a folder.
fn entry_of(name: &FileName) -> Option<u64> {
    name.as_str().strip_prefix(BEFORE)?.strip_suffix(AFTER)?.parse().ok()
}

impl Copies {
    /// The number of the last entry that was copied, when there is one.
    pub fn last(&self) -> Option<u64> {
        match &self.kind {
            Kind::Stamps(_) => {
                let stamps = self.doors.stamps.all().ok()?;
                stamps.iter().map(|stamp| stamp.entry).max()
            }
            Kind::Folder(folder) => {
                let names = self.doors.folders.names(folder).ok()?;
                names.iter().filter_map(entry_of).max()
            }
        }
    }

    /// The number of the last entry of the record.
    pub fn head(&self) -> u64 {
        self.record_head().0
    }

    fn record_head(&self) -> (u64, EntryDigest) {
        self.doors.record.lock().unwrap_or_else(PoisonError::into_inner).head()
    }

    /// Whether `error` says that its folder is not there, or only reads: on a full disk, and where a file of the head has another
    /// content, no permission helps.
    pub(super) fn has_no_permission(&self, error: NotCopied) -> bool {
        let is_of_the_folder = matches!(error, NotCopied::Disk(DiskError::Missing | DiskError::Refused));
        is_of_the_folder && matches!(self.kind, Kind::Folder(_))
    }

    /// Whether `ornis` may do what gave `error` once it starts again: its unit began before the folder was given.
    pub(super) fn waits_for_a_start(&self, error: NotCopied) -> bool {
        self.has_no_permission(error) && self.doors.folders.are_given_at_a_start()
    }

    /// Copy the head of the record as it is now: the addresses of the services that gave no right answer, while another one did.
    pub fn copy(&self) -> Result<Vec<String>, NotCopied> {
        match &self.kind {
            Kind::Stamps(services) => self.stamp(services),
            Kind::Folder(folder) => {
                // What the state folder lacks says nothing of the folder of the person.
                let of_the_state = |_| DiskError::Failed(ErrorKind::Other);
                let (entry, content) = self.file_of_the_head().map_err(of_the_state)?;
                let name = FileName::new(&format!("{BEFORE}{entry}{AFTER}")).ok_or(DiskError::Refused)?;
                self.doors.folders.keep(folder, &name, &content)?;
                Ok(Vec::new())
            }
        }
    }

    /// The file of the head and the entry that it is of. Nobody writes the record meanwhile.
    fn file_of_the_head(&self) -> Result<(u64, Vec<u8>), DiskError> {
        #[derive(serde::Deserialize)]
        struct Head {
            entries: u64,
        }
        let _nobody_writes = self.doors.record.lock().unwrap_or_else(PoisonError::into_inner);
        let content = self
            .doors
            .state
            .read(&FileName::new(HEAD_FILE).ok_or(DiskError::Refused)?)?;
        let content = content.ok_or(DiskError::Missing)?;
        let head: Head = serde_json::from_slice(&content).map_err(|_| DiskError::Refused)?;
        Ok((head.entries, content))
    }

    fn stamp(&self, services: &[StampAddress]) -> Result<Vec<String>, NotCopied> {
        let head = self.record_head();
        let (mut right, mut others) = (Vec::new(), Vec::new());
        for service in services.iter().map(StampAddress::as_str) {
            match self.stamp_of(service, head) {
                Some(stamp) => right.push(stamp),
                None => others.push(service.to_owned()),
            }
        }
        if right.is_empty() {
            return Err(NotCopied::Unreachable);
        }
        self.doors.stamps.add(&right)?;
        Ok(others)
    }

    /// The stamp of `head` by `service`, when its answer is right in every part.
    fn stamp_of(&self, service: &str, head: (u64, EntryDigest)) -> Option<KeptStamp> {
        let question = Question::draw(*head.1.bytes(), self.doors.randomness.as_ref()).ok()?;
        let answer = self.doors.stamping.ask(service, &question.written()).ok()?;
        let stamp = answered(&answer, &question, self.doors.roots.as_ref()).ok()?;
        Some(KeptStamp::new(head, stamp.instant, service, &stamp.token))
    }
}
