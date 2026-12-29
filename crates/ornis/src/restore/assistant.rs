//! The task "Restore a backup", and what its journal keeps so that a start builds it again: never a key.

use super::doors::RestoreDoors;
use super::file::Source;
use super::putting::{Before, Restoring};
use super::steps::steps;
use super::waits::Waits;
use crate::backup::Kind;
use ornis_backup::BackupInstant;
use ornis_durable::FileName;
use ornis_record::Action;
use ornis_task::{Assistant, Engine, Parameters, RoomNeeded};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// The identifier of the task.
pub const RESTORE_TASK: &str = "restore";
/// How long it should take, when nobody knows it.
const EXPECTED: Duration = Duration::from_secs(60 * 60);

const SINCE: &str = "since";
const FOLDER: &str = "folder";
const FILE: &str = "file";
const KIND: &str = "kind";
const IS_OVER: &str = "over";
const PROVIDER: &str = "provider";
const RAN: &str = "ran";
const ARCHIVES: &str = "archives";
const ACTOR: &str = "actor";
const WITHOUT: &str = "without";
const ARCHIVE: &str = "archive";
const BACKUP: &str = "backup";

impl Restoring {
    fn parameters(&self) -> Option<Parameters> {
        let kind = match self.source.kind {
            Kind::Archive | Kind::Partial => ARCHIVE,
            Kind::Backup => BACKUP,
        };
        let parameters = [
            (SINCE, self.since.written()),
            (FOLDER, self.source.folder.to_str()?.to_owned()),
            (FILE, self.source.file.as_str().to_owned()),
            (KIND, kind.to_owned()),
            (IS_OVER, self.before.is_over.to_string()),
            (PROVIDER, self.before.has_provider.to_string()),
            (RAN, self.before.ran.join(",")),
            (ARCHIVES, self.before.archives.to_string()),
            (WITHOUT, self.before.without.join(",")),
            (ACTOR, serde_json::to_string(&self.actor).ok()?),
        ];
        Some(parameters.map(|(name, value)| (name.to_owned(), value)).into())
    }

    /// The restore of a journal, which was cut: nobody knows any more what a person typed, nor its link.
    pub fn read((doors, waits, engine): (&RestoreDoors, &Waits, &Engine), parameters: &Parameters) -> Option<Self> {
        let text = |name: &str| parameters.get(name).map(String::as_str);
        let kind = match text(KIND)? {
            ARCHIVE => Kind::Archive,
            BACKUP => Kind::Backup,
            _ => return None,
        };
        let names = |name| -> Option<Vec<String>> {
            let names = text(name)?.split(',').filter(|name| !name.is_empty());
            Some(names.map(str::to_owned).collect())
        };
        Some(Self {
            doors: doors.clone(),
            engine: engine.clone(),
            source: Source {
                folder: PathBuf::from(text(FOLDER)?),
                file: FileName::new(text(FILE)?)?,
                kind,
            },
            since: BackupInstant::read(text(SINCE)?)?,
            before: Before {
                is_over: text(IS_OVER)?.parse().ok()?,
                has_provider: text(PROVIDER)?.parse().ok()?,
                ran: names(RAN)?,
                without: names(WITHOUT)?,
                archives: text(ARCHIVES)?.parse().ok()?,
            },
            actor: serde_json::from_str(text(ACTOR)?).ok()?,
            link: None,
            waits: waits.clone(),
            known: std::sync::Mutex::default(),
        })
    }

    /// The task, with the `room` that it needs. After a cut it is only gone on with (BKP-5.7).
    pub fn assistant(self: &Arc<Self>, room: Vec<RoomNeeded>) -> Option<Assistant> {
        Some(Assistant {
            identifier: RESTORE_TASK,
            parameters: self.parameters()?,
            action: Action::Restore,
            target: self.target(),
            steps: steps(self),
            room,
            expected: EXPECTED,
            finish_from: 0,
        })
    }
}
