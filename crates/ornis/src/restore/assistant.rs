//! The task "Restore a backup", and what its journal keeps so that a start builds it again: never a key.

use super::doors::RestoreDoors;
use super::file::Source;
use super::putting::{Before, Known, Restoring};
use super::steps::steps;
use super::waits::Waits;
use crate::backup::Kind;
use ornis_access::Subject;
use ornis_backup::BackupInstant;
use ornis_durable::FileName;
use ornis_record::Action;
use ornis_task::{Assistant, Engine, Parameters, RoomNeeded};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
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
/// What the outcome names, once it is known (BKP-5.11, BKP-5.12): the identifiers of the persons, and nothing else of them.
const FROM_BACKUP: &str = "from-backup";
const NOT_GIVEN: &str = "not-given";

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

    /// What the outcome names, for the journal: a cut after this forgets none of it.
    pub fn learned(&self) -> Parameters {
        let known = self.known();
        let of = |name: &str, names: Vec<&str>| (name.to_owned(), serde_json::json!(names).to_string());
        let from_backup = known.from_backup.iter().map(String::as_str).collect();
        let not_given = known.not_given.iter().map(Subject::as_str).collect();
        [of(FROM_BACKUP, from_backup), of(NOT_GIVEN, not_given)].into()
    }

    /// Whether `parameters`, those of a journal, are of this restore, whatever it learned since it began.
    pub fn is_of(&self, parameters: &Parameters) -> bool {
        let mut begun = parameters.clone();
        begun.retain(|name, _| ![FROM_BACKUP, NOT_GIVEN].contains(&name.as_str()));
        self.parameters().is_some_and(|own| own == begun)
    }

    /// What a journal says that the outcome names; nothing before it is known.
    fn known_of(parameters: &Parameters) -> Option<Known> {
        let names = |name: &str| -> Option<Vec<String>> {
            parameters
                .get(name)
                .map_or(Some(Vec::new()), |names| serde_json::from_str(names).ok())
        };
        let not_given = names(NOT_GIVEN)?.into_iter().map(Subject::try_from);
        Some(Known {
            from_backup: names(FROM_BACKUP)?,
            not_given: not_given.collect::<Result<_, _>>().ok()?,
            ..Known::default()
        })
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
            known: Mutex::new(Self::known_of(parameters)?),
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
