//! The file that is restored: where it is, and what the helper says once it read the whole of it (BKP-5.1).

use super::doors::RestoreDoors;
use crate::backup::{Answer, Ask, HelperError, Kind, OWN_PART, Reading, ask};
use ornis_backup::BackupInstant;
use ornis_catalog::{ErrorKey, ErrorMessage};
use ornis_durable::{DiskError, FileName};
use ornis_findings::Code;
use ornis_local_call::Pieces;
use ornis_random::TaskIdentifier;
use std::io::Read;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use zeroize::Zeroizing;

/// The most bytes of the manifest that the helper gives.
const MANIFEST_LIMIT: u64 = ornis_backup::MANIFEST_LIMIT;

/// Where the file is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    /// The folder that a person chose, which has the folder of the backups.
    pub folder: PathBuf,
    /// The name of the file.
    pub file: FileName,
    /// What it is.
    pub kind: Kind,
}

/// What a person types or scans of the sheet of that time.
#[derive(Clone)]
pub struct Typed {
    /// The recovery key.
    pub recovery: Zeroizing<String>,
    /// The check code.
    pub check_code: String,
}

impl Typed {
    /// The check code as the helper compares it: without spaces, in lower case (BKP-5.1).
    fn check_code(&self) -> String {
        let letters = self.check_code.chars().filter(|letter| !letter.is_whitespace());
        letters.map(|letter| letter.to_ascii_lowercase()).collect()
    }

    /// The recovery key as every program reads it: without what a person types between its groups, in capitals. The text
    /// never grows, so no part of it stays where it was before.
    fn recovery(&self) -> Zeroizing<String> {
        let mut key = Zeroizing::new(String::with_capacity(self.recovery.len()));
        let letters = self.recovery.chars().filter(|letter| !letter.is_whitespace());
        letters.for_each(|letter| key.push(letter.to_ascii_uppercase()));
        key
    }
}

/// Why a file is not one that can be restored. Nothing changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotRead {
    /// The key does not open it (`ORN_BKP_KEY_WRONG`).
    WrongKey,
    /// Who signed it is not who the check code says (`ORN_BKP_SIGNATURE_INVALID`).
    WrongCheckCode,
    /// Another row made it: what a person reads (`ORN_BKP_ROW_UNKNOWN`, BKP-5.3).
    OtherRow(ErrorMessage),
    /// It is damaged (`ORN_BKP_INCOMPLETE`).
    Damaged,
    /// Its folder or the file is not there, or the helper does not answer.
    Absent,
}

/// What a person reads of a backup that the row `row` made (BKP-5.3).
pub(super) fn other_row(row: &str) -> ErrorMessage {
    ErrorMessage::new(ErrorKey::BACKUP_ROW, Some(Code::BackupRowUnknown.as_str())).with("row", row)
}

impl NotRead {
    /// The code of the registry.
    pub const fn code(&self) -> Option<Code> {
        match self {
            Self::WrongKey => Some(Code::BackupKeyWrong),
            Self::WrongCheckCode => Some(Code::BackupSignatureInvalid),
            Self::OtherRow(_) => Some(Code::BackupRowUnknown),
            Self::Damaged => Some(Code::BackupIncomplete),
            Self::Absent => None,
        }
    }

    /// What a person reads; nothing when its folder or the helper is not there, which has its own texts.
    pub fn message(&self) -> Option<ErrorMessage> {
        let key = match self {
            Self::WrongKey => ErrorKey::RESTORE_KEY,
            Self::WrongCheckCode => ErrorKey::RESTORE_CHECK_CODE,
            Self::OtherRow(error) => return Some(error.clone()),
            Self::Damaged => ErrorKey::RESTORE_DAMAGED,
            Self::Absent => return None,
        };
        Some(ErrorMessage::new(key, self.code().map(Code::as_str)))
    }

    /// What the refusal `answer` is.
    fn of(answer: &Answer) -> Self {
        let code = answer.code.as_deref();
        let is = |known: Code| code == Some(known.as_str());
        if is(Code::BackupRowUnknown) {
            Self::OtherRow(other_row(answer.item.as_deref().unwrap_or_default()))
        } else if is(Code::BackupKeyWrong) {
            Self::WrongKey
        } else if is(Code::BackupSignatureInvalid) {
            Self::WrongCheckCode
        } else if is(Code::BackupIncomplete) {
            Self::Damaged
        } else {
            Self::Absent
        }
    }
}

impl From<HelperError> for NotRead {
    fn from(error: HelperError) -> Self {
        match error {
            HelperError::Refused(answer) => Self::of(&answer),
            HelperError::Call(_) | HelperError::Answer => Self::Absent,
        }
    }
}

impl From<DiskError> for NotRead {
    fn from(_: DiskError) -> Self {
        Self::Absent
    }
}

/// How much of a file was read, for who waits for it, and whether nobody waits any more. Its copies are the same.
#[derive(Clone, Debug, Default)]
pub struct HowFar(Arc<(AtomicU64, AtomicBool)>);

impl HowFar {
    /// The bytes that were read.
    pub fn bytes(&self) -> u64 {
        self.0.0.load(Ordering::Relaxed)
    }

    /// Nobody waits for it any more: the reading ends with an error.
    pub fn stop(&self) {
        self.0.1.store(true, Ordering::Relaxed);
    }
}

/// A file whose reader is seen.
struct Seen {
    file: Box<dyn Read + Send>,
    seen: HowFar,
}

impl Read for Seen {
    fn read(&mut self, bytes: &mut [u8]) -> std::io::Result<usize> {
        if self.seen.0.1.load(Ordering::Relaxed) {
            return Err(std::io::ErrorKind::ConnectionAborted.into());
        }
        let read = self.file.read(bytes)?;
        self.seen.0.0.fetch_add(read as u64, Ordering::Relaxed);
        Ok(read)
    }
}

/// A file that was read whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// Where it is.
    pub source: Source,
    /// The instant that a restore of it goes back to.
    pub instant: BackupInstant,
    /// The bytes of everything in it.
    pub bytes: u64,
    /// Whether it has the state of the bundled provider.
    pub has_provider: bool,
    /// Whether there is an installation in this computer, which is archived first and keeps its keys and its evidence.
    pub is_over: bool,
    pub(super) signer: String,
    pub(super) signature: String,
    pub(super) check_code: String,
    pub(super) manifest: Vec<u8>,
}

impl Found {
    /// Its manifest, in its exact bytes.
    pub fn manifest(&self) -> &[u8] {
        &self.manifest
    }
}

/// The file goes to the helper, and its manifest comes back.
struct Checking {
    reading: Reading,
    manifest: Vec<u8>,
    is_over: bool,
}

impl Pieces for Checking {
    fn take(&mut self, piece: &[u8]) -> std::io::Result<()> {
        let is_too_long = (self.manifest.len() + piece.len()) as u64 > MANIFEST_LIMIT;
        if self.is_over || is_too_long {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        self.is_over = piece.is_empty();
        self.manifest.extend_from_slice(piece);
        Ok(())
    }

    fn give(&mut self) -> std::io::Result<Vec<u8>> {
        self.reading.give()
    }
}

impl RestoreDoors {
    /// The content of `source`, for the helper; `seen` hears how much of it was read.
    pub(super) fn read(&self, source: &Source, seen: Option<&HowFar>) -> Result<Reading, DiskError> {
        let disk = self.backups.volumes.folder(&source.folder)?;
        let file = disk.reader(&source.file)?.ok_or(DiskError::Missing)?;
        Ok(Reading::new(match seen {
            Some(seen) => Box::new(Seen {
                file,
                seen: seen.clone(),
            }),
            None => file,
        }))
    }

    /// Let the helper read `source` whole, for the task `task`: with what a person `typed`, or with the keys of this computer
    /// or, once the restore of that task began, with that of the file.
    pub(super) fn check(&self, task: TaskIdentifier, source: &Source, typed: Option<&Typed>) -> Result<Found, NotRead> {
        self.check_seen(task, (source, None), typed)
    }

    /// The same, and `seen` hears how far it is.
    pub(super) fn check_seen(
        &self,
        task: TaskIdentifier,
        (source, seen): (&Source, Option<&HowFar>),
        typed: Option<&Typed>,
    ) -> Result<Found, NotRead> {
        let mut checking = Checking {
            reading: self.read(source, seen)?,
            manifest: Vec::new(),
            is_over: false,
        };
        let operation = Ask::CheckRestore {
            recovery: typed.map(Typed::recovery),
            fingerprint: typed.map(Typed::check_code),
        };
        let answer = ask(self.backups.helper.as_ref(), task, &operation, &mut checking)?;
        let found = (|| {
            Some(Found {
                source: source.clone(),
                instant: BackupInstant::read(answer.instant.as_deref()?)?,
                bytes: answer.bytes?,
                has_provider: answer.has_provider?,
                is_over: answer.is_over?,
                signer: answer.signer?,
                signature: answer.signature?,
                check_code: answer.fingerprint?,
                manifest: checking.is_over.then_some(checking.manifest)?,
            })
        })();
        found.ok_or(NotRead::Absent)
    }
}

/// What is to blame when the helper names nothing.
pub(super) const OF_ORNIS: &str = OWN_PART;
