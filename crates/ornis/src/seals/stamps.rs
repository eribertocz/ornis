//! `stamps.jsonl` (BKP-4.7): every stamp of the record, one line for each, only added to. What a line proves is what its token
//! says, and not the rest of the line.

use ornis_clock::instant;
use ornis_durable::{Disk, DiskError, FileName, Sync, Version};
use ornis_record::{EntryDigest, Outside, Record};
use ornis_seals::proved;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

/// The file of the stamps.
pub const STAMPS_FILE: &str = "stamps.jsonl";

/// One line of the file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeptStamp {
    version: Version<1>,
    /// The number of the entry of the record.
    pub entry: u64,
    /// Its digest, which was stamped.
    pub head: EntryDigest,
    /// The instant of the answer.
    #[serde(with = "instant")]
    pub instant: SystemTime,
    /// The address of the service.
    pub service: String,
    /// The token in base64 with its padding.
    pub token: String,
}

impl KeptStamp {
    /// The stamp `token` that `service` gave of the entry `entry`, whose digest is `head`.
    pub fn new((entry, head): (u64, EntryDigest), instant: SystemTime, service: &str, token: &[u8]) -> Self {
        Self {
            version: Version,
            entry,
            head,
            instant,
            service: service.to_owned(),
            token: ornis_identity::encoding::base64(token),
        }
    }

    /// What its token proves of its entry; nothing when it is no right one.
    fn outside(&self) -> Option<Outside> {
        let text = self.token.trim_end_matches('=').replace('+', "-").replace('/', "_");
        let token = ornis_identity::encoding::from_base64url(&text)?;
        let proved = proved(&token).ok()?;
        Some(Outside {
            entry: self.entry,
            head: EntryDigest::from_bytes(proved.digest),
            instant: proved.instant,
        })
    }
}

/// The file in the state folder. Its copies are the same.
#[derive(Clone)]
pub struct StampsFile {
    disk: Arc<dyn Disk>,
    /// One writer at a time.
    turn: Arc<Mutex<()>>,
}

fn file() -> Result<FileName, DiskError> {
    FileName::new(STAMPS_FILE).ok_or(DiskError::Refused)
}

impl StampsFile {
    /// That of the state folder `disk`.
    pub fn new(disk: Arc<dyn Disk>) -> Self {
        Self {
            disk,
            turn: Arc::default(),
        }
    }

    /// Every stamp, in the order in which they came. A line that cannot be read is left out: it proves nothing.
    pub fn all(&self) -> Result<Vec<KeptStamp>, DiskError> {
        let content = self.disk.read(&file()?)?.unwrap_or_default();
        let lines = content.split(|byte| *byte == b'\n');
        Ok(lines.filter_map(|line| serde_json::from_slice(line).ok()).collect())
    }

    /// Add `stamps`, on the disk when it returns. What a cut or a full disk left of a line is ended first, so that it spoils no
    /// other one.
    pub fn add(&self, stamps: &[KeptStamp]) -> Result<(), DiskError> {
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        let content = self.disk.read(&file()?)?.unwrap_or_default();
        let whole = content.iter().rposition(|byte| *byte == b'\n').map_or(0, |end| end + 1);
        if whole < content.len() {
            self.disk.truncate(&file()?, whole as u64)?;
        }
        let mut lines = Vec::new();
        for stamp in stamps {
            lines.extend(serde_json::to_vec(stamp).map_err(|_| DiskError::Refused)?);
            lines.push(b'\n');
        }
        self.disk.append(&file()?, &lines, Sync::Durable)
    }
}

/// The first entry of `record` that is another than the one that was stamped, by the file of the state folder `disk`: the record
/// was written again (ADM-6.5).
pub fn altered_by_a_stamp(record: &Record, disk: &Arc<dyn Disk>) -> Result<Option<u64>, DiskError> {
    let stamps = StampsFile::new(disk.clone()).all()?;
    let known: Vec<Outside> = stamps.iter().filter_map(KeptStamp::outside).collect();
    record.first_unlike(&known).map_err(|error| error.0)
}
