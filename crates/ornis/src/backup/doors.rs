//! What the backups take from the rest of this computer, and which folder is theirs (BKP-1.7, BKP-1.10).

use super::call::{Answer, Ask, HelperError, NoPieces, ask};
use super::kept::{BackupsFile, KeptFolder};
use super::plan::{Paused, Plan};
use super::volumes::Volumes;
use crate::office::{Office, OfficeError};
use crate::pause::{CEYX, Page};
use crate::updater_call::{Action, Operation};
use ornis_catalog::{ErrorKey, ErrorMessage};
use ornis_clock::{Clock, Monotonic, ZoneSource};
use ornis_durable::{Disk, DiskError, DocumentError, FileName, RoomSource, Sync as When, Version, replace_document};
use ornis_findings::Code;
use ornis_local_call::Caller;
use ornis_module::{Hosted, Installation, ServiceName};
use ornis_random::{Randomness, TaskIdentifier};
use ornis_record::{HEAD_FILE, RECORD_FILE, Record};
use ornis_services::{Phase, SystemError};
use ornis_task::Failure;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// The file that says which folder it is.
pub const FOLDER_FILE: &str = "ornis-folder.json";
/// How long a service that is started for `ornis` only may take to be ready (PRC-2.6).
const LONGEST_START: Duration = Duration::from_secs(120);
/// How often `ornis` looks at what a command does.
const LOOK: Duration = Duration::from_millis(500);

/// The document of [`FOLDER_FILE`].
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FolderFile {
    version: Version<1>,
    identifier: String,
}

/// What is installed now; `None` when it cannot be read.
pub type AskInstallation = Arc<dyn Fn() -> Option<Installation> + Send + Sync>;

/// What the backups take from the rest of this computer.
#[derive(Clone)]
pub struct BackupDoors {
    /// The services and the updater.
    pub office: Office,
    /// The way to the backup helper.
    pub helper: Arc<dyn Caller>,
    /// The folders of a person.
    pub volumes: Arc<dyn Volumes>,
    /// The page in the name of Ceyx while it is stopped (NET-4.4).
    pub page: Arc<dyn Page>,
    /// What is known of the backups.
    pub kept: BackupsFile,
    /// The installed row.
    pub installation: AskInstallation,
    /// The disk of the exchange folders.
    pub exchange: Arc<dyn RoomSource>,
    /// The record, which writes nothing while it is copied.
    pub record: Arc<Mutex<Record>>,
    /// The exchange folder of `ornis`.
    pub own_exchange: Arc<dyn Disk>,
    /// Whether an exchange folder may still hold a copy.
    pub has_copies: Arc<AtomicBool>,
    /// The clock.
    pub clock: Arc<dyn Clock + Send + Sync>,
    /// The clock of the waits.
    pub monotonic: Arc<dyn Monotonic + Send + Sync>,
    /// The time zone, for the days of BKP-1.1.
    pub zone: Arc<dyn ZoneSource + Send + Sync>,
    /// The source of the identifiers.
    pub randomness: Arc<dyn Randomness + Send + Sync>,
    /// How long the last backup of this program stopped the services.
    pub stopped: Stopped,
}

/// How long the services were stopped by the last backup, on the clock of the waits. Its copies are the same.
#[derive(Clone, Debug, Default)]
pub struct Stopped(Arc<Mutex<(Option<Duration>, Option<Duration>)>>);

impl Stopped {
    /// The services stop at `now`.
    pub(super) fn begin(&self, now: Duration) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).0 = Some(now);
    }

    /// They start again at `now`.
    pub(super) fn end(&self, now: Duration) {
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(began) = known.0.take() {
            known.1 = Some(now.saturating_sub(began));
        }
    }

    /// For how long, once a backup ended its pause.
    pub fn last(&self) -> Option<Duration> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).1
    }
}

/// The failure of a backup, for `item`: a file, a part or a module.
pub(crate) fn incomplete(item: impl Into<String>) -> Failure {
    let error = ErrorMessage::new(ErrorKey::BACKUP_INCOMPLETE, Some(Code::BackupIncomplete.as_str()));
    Failure::Error(error.with("item", item))
}

/// The failure of a folder that is not there.
pub(super) fn absent(folder: &Path) -> Failure {
    let error = ErrorMessage::new(ErrorKey::BACKUP_FOLDER_ABSENT, Some(Code::BackupFolderAbsent.as_str()));
    Failure::Error(error.with("folder", folder.display().to_string()))
}

/// What is to blame when nothing of a module is.
pub(crate) const OWN_PART: &str = "ornis";

/// The failure of something that a person cannot correct.
pub(super) const FAILED: Failure = Failure::Disk(DiskError::Refused);

fn folder_file() -> Result<FileName, DiskError> {
    FileName::new(FOLDER_FILE).ok_or(DiskError::Refused)
}

/// The bytes of the record that are in memory at once.
const PIECE: usize = 64 * 1024;

/// The most bytes of [`FOLDER_FILE`]: the disk may be of anybody.
const FOLDER_FILE_LIMIT: u64 = 1024;

/// The identifier that the content `bytes` of [`FOLDER_FILE`] gives; `None` when it is not one of this version.
pub fn folder_identifier(bytes: &[u8]) -> Option<String> {
    let file: FolderFile = serde_json::from_slice(bytes).ok()?;
    let is_digit = |byte: u8| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte);
    let is_one = file.identifier.len() == 32 && file.identifier.bytes().all(is_digit);
    is_one.then_some(file.identifier)
}

/// Which folder `disk` is; `None` when it does not say it.
fn identifier_of(disk: &dyn Disk) -> Option<String> {
    let mut bytes = Vec::new();
    let file = disk.reader(&folder_file().ok()?).ok()??;
    file.take(FOLDER_FILE_LIMIT).read_to_end(&mut bytes).ok()?;
    folder_identifier(&bytes)
}

/// Write in `disk` which folder it is.
fn write_identifier(disk: &dyn Disk, identifier: String) -> Result<(), DiskError> {
    let file = FolderFile {
        version: Version,
        identifier,
    };
    replace_document(disk, &folder_file()?, &file).map_err(|error| match error {
        DocumentError::Disk(error) => error,
        DocumentError::Format => DiskError::Refused,
    })
}

impl BackupDoors {
    /// The folder in use, when it is there and is the one that was chosen: another disk may have its place (BKP-1.10).
    pub(crate) fn folder(&self) -> Result<(KeptFolder, Arc<dyn Disk>), Failure> {
        let folder = self.kept.now().folder.ok_or(FAILED)?;
        let disk = self.volumes.folder(&folder.path).map_err(|_| absent(&folder.path))?;
        let is_it = identifier_of(disk.as_ref()).is_some_and(|found| found == folder.identifier);
        is_it.then_some(()).ok_or_else(|| absent(&folder.path))?;
        Ok((folder, disk))
    }

    /// Use the folder of the backups inside of `chosen` from now on. One that already says which it is keeps its
    /// identifier: another installation may use it too, and each deletes only what it knows.
    pub(crate) fn adopt(&self, chosen: &Path) -> Result<(), DiskError> {
        let disk = self.volumes.folder(chosen)?;
        let identifier = match identifier_of(disk.as_ref()) {
            Some(identifier) => identifier,
            None => {
                let drawn = TaskIdentifier::draw(self.randomness.as_ref()).map_err(|_| DiskError::Refused)?;
                write_identifier(disk.as_ref(), drawn.to_string())?;
                drawn.to_string()
            }
        };
        self.kept.change(|kept| {
            kept.folder = Some(KeptFolder {
                path: chosen.to_owned(),
                identifier,
            });
        })
    }

    /// Write the file that names the folder in use again, as it is: whether `ornis` may write there.
    pub(super) fn write_in_use(&self) -> Result<(), DiskError> {
        let folder = self.kept.now().folder.ok_or(DiskError::Missing)?;
        let disk = self.volumes.folder(&folder.path)?;
        // One that cannot be read says it, and is not another disk in its place.
        let _readable = disk.reader(&folder_file()?)?;
        let is_it = identifier_of(disk.as_ref()).is_some_and(|found| found == folder.identifier);
        is_it.then_some(()).ok_or(DiskError::Missing)?;
        write_identifier(disk.as_ref(), folder.identifier)
    }

    /// Whether the folder in use can be reached now.
    pub(crate) fn is_there(&self) -> bool {
        self.folder().is_ok()
    }

    /// Ask the helper for `operation`, which has no stream.
    pub fn ask(&self, task: TaskIdentifier, operation: &Ask) -> Result<Answer, HelperError> {
        ask(self.helper.as_ref(), task, operation, &mut NoPieces)
    }

    /// The same; what fails is told as the failure of a backup because of `item`, when the helper names nothing.
    pub(super) fn ask_for(&self, task: TaskIdentifier, operation: &Ask, item: &str) -> Result<Answer, Failure> {
        self.ask(task, operation).map_err(|error| failure_of(error, item))
    }

    /// What the installed row does in a backup.
    pub fn plan(&self) -> Option<Plan> {
        (self.installation)().map(|installation| Plan::of(&installation))
    }

    pub(super) fn act(&self, task: TaskIdentifier, service: &ServiceName, action: Action) -> Result<(), OfficeError> {
        self.office.act(task, service, action)
    }

    /// Run the command `service` to its end. It has no limit of time but its own.
    pub(crate) fn run(&self, task: TaskIdentifier, service: &ServiceName) -> Result<(), Failure> {
        self.office.run(task, service).map_err(|_| incomplete(service.as_str()))
    }

    /// Start the held service `hosted` of `module` for `ornis` only (PRC-7.8), and wait until it is ready.
    pub(crate) fn open(&self, task: TaskIdentifier, module: &str, hosted: &Hosted) -> Result<(), Failure> {
        let failed = || incomplete(module);
        self.permit(task, vec![module.to_owned()]).map_err(|_| failed())?;
        if module == CEYX {
            self.hide_page(task);
        }
        self.act(task, &hosted.service, Action::Start).map_err(|_| failed())?;
        let began = self.monotonic.elapsed();
        while !self.office.services.manager.is_ready(hosted) {
            if self.monotonic.elapsed().saturating_sub(began) >= LONGEST_START {
                return Err(failed());
            }
            std::thread::sleep(LOOK);
        }
        Ok(())
    }

    /// Let `services`, and no other that is held, start. With none, those that were opened are stopped by now, and the page has
    /// the place of Ceyx again.
    pub(crate) fn permit(&self, task: TaskIdentifier, services: Vec<String>) -> Result<(), OfficeError> {
        let is_the_end = services.is_empty();
        let operation = Operation::OpenForOrnis { services };
        crate::updater_call::ask(self.office.updater.as_ref(), task, &operation).map_err(OfficeError::Updater)?;
        if is_the_end && self.kept.is_held() {
            self.show_page(task);
        }
        Ok(())
    }

    /// The names of `services` that somebody started: one that somebody stopped stays so.
    pub(crate) fn running(&self, services: &[Paused]) -> Vec<String> {
        let runs = |service: &&Paused| {
            let status = self.office.services.manager.status(&service.hosted.service);
            !status.is_ok_and(|status| status.phase == Phase::Stopped)
        };
        let running = services.iter().filter(runs);
        running.map(|service| service.module.clone()).collect()
    }

    /// Write that the services of the modules `ran` have to start again. A task does it before it holds any: a cut that starts the
    /// computer again keeps a held service from starting, and then nobody could say any more that it ran.
    pub(crate) fn remember(&self, ran: &[String]) -> Result<(), DiskError> {
        if ran.is_empty() {
            return Ok(());
        }
        self.kept.change(|kept| {
            // Those of a pause that a cut left still wait.
            let left = ran.iter().filter(|module| !kept.paused.contains(module));
            let left: Vec<String> = left.cloned().collect();
            kept.paused.extend(left);
        })
    }

    /// Stop `services`, the last that starts first, once it is written which ones have to start again.
    pub fn pause(&self, task: TaskIdentifier, services: &[Paused]) -> Result<(), Failure> {
        let manager = &self.office.services.manager;
        self.remember(&self.running(services))?;
        for service in services.iter().rev() {
            let name = &service.hosted.service;
            let stopped = self.act(task, name, Action::Stop);
            stopped.map_err(|_| incomplete(&service.module))?;
            let has_ended = manager.has_ended(name).unwrap_or(false);
            has_ended.then_some(()).ok_or_else(|| incomplete(&service.module))?;
            if service.module == CEYX {
                self.show_page(task);
            }
        }
        Ok(())
    }

    /// Start again, in their order, the services that the pause of a backup stopped (BKP-1.4). While a task holds them
    /// they stay. Each is asked for until it starts, and then never again: a person may stop it. The page of a pause goes before
    /// Ceyx starts, and is there again when a pause goes on.
    pub fn start_paused(&self) {
        let paused = self.kept.now().paused;
        let Ok(task) = TaskIdentifier::draw(self.randomness.as_ref()) else {
            return;
        };
        if self.kept.is_held() {
            return;
        }
        self.keep_page(task);
        for module in paused {
            let name = ServiceName::try_from(format!("ornis-{module}"));
            let is_done = name.is_ok_and(|service| match self.office.services.manager.status(&service) {
                // It is no longer installed.
                Err(SystemError::Unknown) => true,
                Err(_) => false,
                Ok(_) => self.act(task, &service, Action::Start).is_ok(),
            });
            if is_done {
                // On a full disk it is asked for again: a service that runs is no failure.
                let _kept = self.kept.change(|kept| kept.paused.retain(|known| *known != module));
            }
        }
    }

    /// Copy the record to the exchange folder of `ornis`, while no entry is written (BKP-1.11).
    pub(super) fn copy_record(&self) -> Result<(), DiskError> {
        // Its lock: nobody writes an entry until both files are copied.
        let record = self.record.lock().unwrap_or_else(PoisonError::into_inner);
        let has_entries = record.head().0 > 0;
        for name in [HEAD_FILE, RECORD_FILE] {
            let name = FileName::new(name).ok_or(DiskError::Refused)?;
            self.own_exchange.remove(&name)?;
            let Some(mut content) = self.kept.state().reader(&name)? else {
                // Before the first entry there is no file.
                (!has_entries).then_some(()).ok_or(DiskError::Missing)?;
                continue;
            };
            let mut piece = vec![0; PIECE];
            loop {
                let read = content.read(&mut piece)?;
                let Some(read) = piece.get(..read).filter(|read| !read.is_empty()) else {
                    break;
                };
                // A cut leaves nothing of it that counts.
                self.own_exchange.append(&name, read, When::Later)?;
            }
        }
        Ok(())
    }

    /// Empty every exchange folder. What stays is only a copy: it stops nothing, and is tried again.
    pub(crate) fn clear_copies(&self, task: TaskIdentifier) {
        let is_clear = self.ask(task, &Ask::Clear {}).is_ok();
        self.has_copies.store(!is_clear, Ordering::SeqCst);
    }

    /// The same when an earlier time failed, or `ornis` just started; not while a task uses the folders.
    pub fn clear_what_stayed(&self) {
        if !self.has_copies.load(Ordering::SeqCst) || self.kept.is_held() {
            return;
        }
        if let Ok(task) = TaskIdentifier::draw(self.randomness.as_ref()) {
            self.clear_copies(task);
        }
    }
}

/// What `error` is for a person, because of `item` when the helper names nothing.
pub(crate) fn failure_of(error: HelperError, item: &str) -> Failure {
    match error {
        HelperError::Refused(answer) => incomplete(answer.item.as_deref().unwrap_or(item)),
        HelperError::Call(_) | HelperError::Answer => incomplete(item),
    }
}
