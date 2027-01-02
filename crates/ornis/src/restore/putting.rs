//! What the steps of one restore share, and how the file comes to its places.

use super::after::After;
use super::doors::{FAILED, Reopened, RestoreDoors, failed};
use super::file::{Found, OF_ORNIS, Source, Typed};
use super::waits::Waits;
use crate::backup::{Ask, KeptBackups, Kind, NoPieces, ask};
use crate::updater_call::{Operation, ask as ask_updater};
use ornis_access::Subject;
use ornis_backup::BackupInstant;
use ornis_configuration::{CONFIGURATION_FILE, restored};
use ornis_durable::{DiskError, DocumentError, FileName, replace};
use ornis_module::Owner;
use ornis_one_time_link::Kept;
use ornis_random::TaskIdentifier;
use ornis_record::{Actor, HEAD_FILE, RECORD_FILE, Record, Target, TargetMember};
use ornis_release_sheet::BackupMethod;
use ornis_task::{Engine, Failure};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// How everything was before the restore: its journal has it, so that a cut forgets nothing of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Before {
    /// Whether there was an installation, which is archived first.
    pub is_over: bool,
    /// Whether the bundled provider was on.
    pub has_provider: bool,
    /// The modules whose services ran.
    pub ran: Vec<String>,
    /// How many archives the list had.
    pub archives: usize,
    /// The parts that nobody can read, and that a person said that the archive goes without (BKP-5.13).
    pub without: Vec<String>,
}

/// What the memory has, and a cut forgets.
#[derive(Default)]
pub(super) struct Known {
    /// What a person typed of the sheet: it is dropped once the file was read.
    pub typed: Option<Typed>,
    pub found: Option<Found>,
    pub reopened: Option<Arc<Reopened>>,
    /// Whether the keys that were rotated after the backup were rotated again.
    pub has_rotated: bool,
    /// Whether what was open in the backup is void.
    pub has_ended: bool,
    /// What was done after the backup, once the file is in its place.
    pub after: Option<After>,
    /// The part of now that the archive could not have (BKP-5.13).
    pub unreadable: Option<String>,
    /// The list of the backups before the file changed it: the one that counts when that of the disk cannot be read.
    pub list: Option<KeptBackups>,
    /// Who had something that was given after the backup, and has it no more (BKP-5.12).
    pub not_given: Vec<Subject>,
    /// What came from the file although an installation keeps it, because it could not be read (BKP-5.11).
    pub from_backup: Vec<String>,
}

/// One restore.
pub(super) struct Restoring {
    pub doors: RestoreDoors,
    pub engine: Engine,
    pub source: Source,
    pub since: BackupInstant,
    pub before: Before,
    pub actor: Actor,
    /// The link with which a person drives it, when nobody is signed in.
    pub link: Option<Kept>,
    pub waits: Waits,
    pub known: Mutex<Known>,
}

/// The name of a file.
fn file(name: &str) -> Result<FileName, DiskError> {
    FileName::new(name).ok_or(DiskError::Refused)
}

impl Restoring {
    pub fn known(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What the record says that is restored (BKP-5.7).
    pub fn target(&self) -> Target {
        let item = match self.source.kind {
            Kind::Backup => "backup",
            Kind::Archive | Kind::Partial => "archive",
        };
        let target = Target::new().with(TargetMember::Since, self.since.written());
        target.with(TargetMember::Item, item)
    }

    /// What the helper says of the file, which it reads again when this program did not hear it yet.
    pub fn found(&self, task: TaskIdentifier) -> Result<Found, Failure> {
        if let Some(found) = self.known().found.clone() {
            return Ok(found);
        }
        let typed = self.known().typed.take();
        let found = self.doors.check(task, &self.source, typed.as_ref());
        let found = found.map_err(|error| error.message().map_or(FAILED, Failure::Error))?;
        (found.instant == self.since).then_some(()).ok_or(FAILED)?;
        self.known().found = Some(found.clone());
        Ok(found)
    }

    /// Stop every module, the last that starts first, and the provider.
    pub fn stop_everything(&self, task: TaskIdentifier) -> Result<(), Failure> {
        let services = self.doors.services()?;
        let mut services = services.iter().rev();
        services.try_for_each(|service| self.doors.stop(task, &service.hosted.service))?;
        if self.has_provider_now() {
            self.doors.stop(task, &Owner::Provider.service())?;
        }
        self.doors.backups.show_page(task);
        Ok(())
    }

    /// Nothing that was read of the people or done with them counts any more: their files change.
    pub fn forget(&self) {
        let mut known = self.known();
        (known.reopened, known.after) = (None, None);
        (known.has_rotated, known.has_ended) = (false, false);
    }

    pub fn has_provider_now(&self) -> bool {
        self.doors.backups.office.layout().provider_settings().exists()
    }

    pub fn turn_provider(&self, task: TaskIdentifier, on: bool) -> Result<(), Failure> {
        let updater = self.doors.backups.office.updater.as_ref();
        ask_updater(updater, task, &Operation::Provider { on }).map_err(failed)
    }

    /// Put everything of the file in its place. The same again brings the same end.
    pub fn put(&self, task: TaskIdentifier) -> Result<(), Failure> {
        let found = self.found(task)?;
        self.stop_everything(task)?;
        self.forget();
        if found.has_provider && !self.has_provider_now() {
            self.turn_provider(task, true)?;
        }
        let list = self.doors.backups.kept.now();
        self.known().list.get_or_insert(list);
        let stays = self.put_files(task)?;
        self.look_at_the_record(task, stays)?;
        self.put_configuration(stays)?;
        if !stays {
            self.put_record()?;
        }
        self.read_backups_again()?;
        self.place_modules(task)?;
        if found.has_provider {
            let module = Owner::Provider.as_str().to_owned();
            self.doors.backups.run(task, &Owner::Provider.command("import"))?;
            self.doors.ask(task, &Ask::PlaceRestored { module })?;
        }
        Ok(())
    }

    /// Give the file to the helper, which puts the small files in their places and the parts in the exchange folders.
    /// Whether there is an installation, whose evidence stays.
    fn put_files(&self, task: TaskIdentifier) -> Result<bool, Failure> {
        let doors = &self.doors;
        let operation = Ask::PutRestored { lost: self.lost()? };
        let put = || {
            let mut reading = doors.read(&self.source, None)?;
            Ok::<_, DiskError>(ask(doors.backups.helper.as_ref(), task, &operation, &mut reading))
        };
        let mut told = put()?;
        if !RestoreDoors::is_known(&told) {
            // The helper started again since it read the file.
            doors.check(task, &self.source, None).map_err(failed)?;
            told = put()?;
        }
        let told = told.map_err(|error| super::steps::incomplete_of(error, OF_ORNIS))?;
        let stays = told.from_backup.is_some();
        self.known().from_backup = told.from_backup.unwrap_or_default();
        Ok(stays)
    }

    /// The files of the state that stay (BKP-5.11), and cannot be read any more.
    fn lost(&self) -> Result<Vec<String>, Failure> {
        let mut lost = Vec::new();
        if crate::backup::BackupsFile::open(self.doors.state.clone()).is_err() {
            lost.push(crate::backup::BACKUPS_FILE.to_owned());
        }
        if crate::seals::StampsFile::new(self.doors.state.clone()).all().is_err() {
            lost.push(crate::seals::STAMPS_FILE.to_owned());
        }
        Ok(lost)
    }

    /// Read what was done after the backup. Where no installation `stays` nobody knows it, whatever the record says: after a cut
    /// it is that of the backup, with what this restore added.
    fn look_at_the_record(&self, task: TaskIdentifier, stays: bool) -> Result<(), Failure> {
        if !stays {
            self.known().after = Some(After::Unknown);
            return Ok(());
        }
        let record = self.engine.record.lock().unwrap_or_else(PoisonError::into_inner);
        let after = After::of(&record, self.doors.backups.own_exchange.as_ref(), task)?;
        drop(record);
        self.known().after = Some(after);
        Ok(())
    }

    /// The configuration of the file, with the parts that are of this computer when there is an installation.
    fn put_configuration(&self, stays: bool) -> Result<(), Failure> {
        let (from, to) = (&self.doors.backups.own_exchange, &self.doors.configuration);
        for (name, _) in from.files()? {
            if [HEAD_FILE, RECORD_FILE].contains(&name.as_str()) {
                continue;
            }
            let mut content = from.read(&name)?.ok_or(DiskError::Missing)?;
            let now = to.read(&name)?;
            if let (CONFIGURATION_FILE, true, Some(now)) = (name.as_str(), stays, now) {
                content = restored(&content, &now).map_err(failed)?;
            }
            replace(to.as_ref(), &name, &content)?;
        }
        Ok(())
    }

    /// Take the record of the file: there is no evidence of this computer to go on from.
    fn put_record(&self) -> Result<(), Failure> {
        for name in [RECORD_FILE, HEAD_FILE] {
            let name = file(name)?;
            match self.doors.backups.own_exchange.read(&name)? {
                Some(content) => replace(self.doors.state.as_ref(), &name, &content)?,
                None => self.doors.state.remove(&name)?,
            }
        }
        self.read_record_again()
    }

    /// Let every program part that has the record go on with what the disk has.
    pub fn read_record_again(&self) -> Result<(), Failure> {
        let mut record = self.engine.record.lock().unwrap_or_else(PoisonError::into_inner);
        let (opened, _) = Record::open(self.doors.state.clone()).map_err(|error| error.0)?;
        *record = opened;
        Ok(())
    }

    /// The list of the backups is the one that the disk has; what ran before starts again at the end.
    pub fn read_backups_again(&self) -> Result<(), Failure> {
        let kept = &self.doors.backups.kept;
        match (kept.read_again(), self.known().list.clone()) {
            // One that could not be read is back as it was.
            (Err(DocumentError::Format), Some(list)) => kept.remember(list),
            (read, _) => read.map_err(failed)?,
        }
        Ok(kept.change(|kept| kept.paused.clone_from(&self.before.ran))?)
    }

    /// Give each module what was backed up of it.
    fn place_modules(&self, task: TaskIdentifier) -> Result<(), Failure> {
        for (module, sheet) in self.doors.installation()?.modules() {
            let name = module.as_str();
            if sheet.backup() == BackupMethod::None {
                continue;
            }
            let operation = Ask::PlaceRestored {
                module: name.to_owned(),
            };
            let placed = ask(self.doors.backups.helper.as_ref(), task, &operation, &mut NoPieces);
            placed.map_err(|error| super::steps::incomplete_of(error, name))?;
            if sheet.backup() == BackupMethod::Commands {
                self.doors
                    .backups
                    .run(task, &Owner::Module(*module).command("restore"))?;
            }
        }
        Ok(())
    }

    /// The people and the provider of the configuration as it is now; `None` without the bundled one.
    pub fn reopened(&self) -> Result<Option<Arc<Reopened>>, Failure> {
        if let Some(reopened) = self.known().reopened.clone() {
            return Ok(Some(reopened));
        }
        if !self.has_provider_now() {
            return Ok(None);
        }
        let configuration = self.doors.configuration()?;
        let reopened = (self.doors.reopen)(&configuration, &self.engine).map(Arc::new);
        // A provider that is on and cannot be asked would open with everybody of before.
        let reopened = reopened.ok_or(FAILED)?;
        self.known().reopened = Some(reopened.clone());
        Ok(Some(reopened))
    }
}
