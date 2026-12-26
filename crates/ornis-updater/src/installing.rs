//! The first row, the uninstallation, and what a power cut left of both (PRC-5.5, PRC-5.8).

use crate::refusal::Refusal;
use crate::staged::{Leftovers, RowSource};
use crate::updater::Updater;
use ornis_durable::Version as DocumentVersion;
use ornis_findings::Version;
use ornis_module::{Folder, Installation, Owner, Purpose, Role, Service, ServiceName, folders_of};
use ornis_random::TaskIdentifier;
use ornis_services::SystemError;
use ornis_updater_files::{Installed, Journal, Step, Task};
use std::io::ErrorKind;

/// The door of this version (INS-1.7).
const DOOR: &str = "system";
/// The folder of the copies, inside that of the updater.
pub const COPIES: &str = "incoming";

impl Updater {
    /// An installation of no module: what every row has.
    fn bare(&self) -> Installation {
        Installation::new(self.layout.clone(), Vec::new(), self.computer_bytes)
    }

    /// The folders that hold what the updater keeps: the first made and the last removed.
    fn own_folders(&self) -> Vec<Folder> {
        let own = [self.layout.data().to_owned(), self.layout.updater()];
        let folders = folders_of(&self.bare()).into_iter();
        folders.filter(|folder| own.contains(&folder.path)).collect()
    }

    /// Every other folder of `installation`.
    fn other_folders(&self, installation: &Installation) -> Vec<Folder> {
        let own = self.own_folders();
        let folders = folders_of(installation).into_iter();
        folders.filter(|folder| !own.contains(folder)).collect()
    }

    /// Install the first row from `source`. When any step fails, everything is as before.
    pub fn install(&self, task: TaskIdentifier, source: &dyn RowSource) -> Result<(), Refusal> {
        // An earlier try that a power cut stopped: its folders are of the updater.
        self.settle(source)?;
        if self.kept.installed()?.is_some() {
            return Err(Refusal::AlreadyInstalled);
        }
        self.check_computer()?;
        // Everything that is of another is known before the first change: what is undone is only ours.
        self.manager.check(&self.bare().services())?;
        self.ground.check(&folders_of(&self.bare()))?;
        self.ground.make(&self.own_folders())?;
        let mut journal = Journal {
            version: DocumentVersion,
            task: task.to_string(),
            operation: Task::Install,
            from: None,
            path: Vec::new(),
            row: None,
            step: Step::Verify,
            committed: false,
        };
        let first = journal.clone();
        let Err(refusal) = self.place(&mut journal, source) else {
            return self.finish_install(&journal, source);
        };
        // A write that failed may be on the disk all the same: the disk says how far it came.
        let journal = self.kept.journal()?.unwrap_or(first);
        if journal.committed {
            return self.finish_install(&journal, source);
        }
        // What cannot be undone now stays in the journal, and is undone later.
        self.undo_install(&journal, source)?;
        Err(refusal)
    }

    /// The steps before the commit, each in the journal before it begins, and the commit.
    fn place(&self, journal: &mut Journal, source: &dyn RowSource) -> Result<(), Refusal> {
        self.kept.write_journal(journal)?;
        let row = source.verified()?;
        let sheets = row.files.parts.iter().filter(|part| part.owner != Owner::Ornis);
        let sheets = sheets.map(|part| part.sheet.clone()).collect();
        let installation = Installation::new(self.layout.clone(), sheets, self.computer_bytes);
        self.manager.check(&installation.services())?;
        self.ground.check(&self.other_folders(&installation))?;
        journal.path = vec![row.version.as_str().to_owned()];
        journal.row = Some(row.version.as_str().to_owned());
        journal.step = Step::Programs;
        self.kept.write_journal(journal)?;
        self.ground.make(&programs_only(&self.other_folders(&installation)))?;
        self.rows.unpack(&row.version, &row.files)?;
        let installation = installation.with_provider(self.rows.has_provider(&row.version).then_some(false));
        self.manager.check(&installation.services())?;
        journal.step = Step::Services;
        self.kept.write_journal(journal)?;
        self.rows.describe(&row.version, &installation)?;
        self.manager.install(&installation.services())?;
        self.ground.make(&self.other_folders(&installation))?;
        for (module, sheet) in installation.modules() {
            self.generate_missing(&installation, *module, sheet)?;
        }
        self.kept.write_table(&row.files.table)?;
        self.rows.switch(&row.version)?;
        journal.committed = true;
        Ok(self.kept.write_journal(journal)?)
    }

    /// What is left after the commit: it may run again after a power cut.
    fn finish_install(&self, journal: &Journal, source: &dyn RowSource) -> Result<(), Refusal> {
        let row = journal.row.clone().ok_or(Refusal::Unsettled)?;
        self.kept.write_installed(&Installed {
            version: DocumentVersion,
            row,
            previous: None,
            door: DOOR.to_owned(),
            provider: false,
            complete: false,
            trust: None,
        })?;
        source.clear()?;
        Ok(self.kept.remove_journal()?)
    }

    /// Bring back what was before the installation: nothing. It may run again after a power cut.
    fn undo_install(&self, journal: &Journal, source: &dyn RowSource) -> Result<(), Refusal> {
        // Before that step no service, account nor folder of a module exists.
        let installation = if journal.step == Step::Services {
            self.left(journal.row.as_deref())?
        } else {
            self.bare()
        };
        self.remove(&installation, journal.step == Step::Services, source)
    }

    /// The installation of `row` as far as its programs are still there.
    fn left(&self, row: Option<&str>) -> Result<Installation, Refusal> {
        let row = row.and_then(Version::parse).ok_or(Refusal::Unsettled)?;
        let sheets = match self.rows.sheets(&row) {
            // The programs are the last to go: without them, all that needs the sheets is gone.
            Err(SystemError::Failed(ErrorKind::NotFound, _)) => Vec::new(),
            sheets => sheets?,
        };
        let installation = Installation::new(self.layout.clone(), sheets, self.computer_bytes);
        // On, whatever is kept: a cut may have left its folders.
        Ok(installation.with_provider(self.rows.has_provider(&row).then_some(true)))
    }

    /// Remove `installation`, with its services when it `has_services`. The programs are the last, because
    /// their sheets say which folders there are and because the updater runs from them: whenever the power
    /// is cut, the next start of the computer goes on.
    fn remove(&self, installation: &Installation, has_services: bool, source: &dyn RowSource) -> Result<(), Refusal> {
        if has_services {
            let others = installation.services().into_iter();
            self.manager
                .remove(&others.filter(|service| !is_updater(service)).collect::<Vec<_>>())?;
            self.clear_network()?;
        }
        let folders = self.other_folders(installation).into_iter();
        let folders: Vec<Folder> = folders.filter(|folder| folder.purpose != Purpose::Programs).collect();
        self.ground.remove(&folders)?;
        if matches!(self.manager.status(&ServiceName::updater()), Err(SystemError::Unknown)) {
            // No service goes on after a cut: only the journal says that this is not finished, so that
            // nothing but empty folders outlives it.
            self.rows.remove_all()?;
            self.ground.remove(&programs_only(&folders_of(installation)))?;
        }
        source.clear()?;
        self.kept.forget()?;
        self.kept.remove_journal()?;
        self.remove_last()
    }

    /// Remove what is left once the updater keeps nothing any more: its folder, the programs and its own
    /// service. A service of the updater that keeps nothing says that this did not end.
    fn remove_last(&self) -> Result<(), Refusal> {
        self.ground.remove(&self.own_folders())?;
        let bare = self.bare();
        let own: Vec<Service> = bare.services().into_iter().filter(is_updater).collect();
        // From here on its program may be gone: the service manager ends it alone after a cut.
        self.manager.retire(&own, &self.layout.programs_parent())?;
        self.rows.remove_all()?;
        self.ground.remove(&programs_only(&folders_of(&bare)))?;
        Ok(self.manager.remove(&own)?)
    }

    /// Operation 5 (ADM-8.1): it is never undone, and a power cut only delays its end.
    pub(crate) fn uninstall(&self, task: &str) -> Result<(), Refusal> {
        let installed = self.kept.installed()?.ok_or(Refusal::NotInstalled)?;
        let journal = Journal {
            version: DocumentVersion,
            task: task.to_owned(),
            operation: Task::Uninstall,
            from: Some(installed.row),
            path: Vec::new(),
            row: None,
            step: Step::Remove,
            committed: true,
        };
        self.kept.write_journal(&journal)?;
        self.finish_uninstall(&journal, &Leftovers(self.layout.updater().join(COPIES)))
    }

    fn finish_uninstall(&self, journal: &Journal, source: &dyn RowSource) -> Result<(), Refusal> {
        self.kept.remove_permission()?;
        self.remove(&self.left(journal.from.as_deref())?, true, source)
    }

    /// Whether the updater keeps neither an installed row nor an operation. What cannot be read counts as
    /// something.
    pub(crate) fn keeps_nothing(&self) -> bool {
        matches!((self.kept.installed(), self.kept.journal()), (Ok(None), Ok(None)))
    }

    /// Whether only the service of the updater and its programs may be left of an installation.
    fn has_a_rest(&self) -> Result<bool, Refusal> {
        if self.kept.installed()?.is_some() {
            return Ok(false);
        }
        match self.manager.status(&ServiceName::updater()) {
            Err(SystemError::Unknown) => Ok(false),
            status => Ok(status.map(|_| true)?),
        }
    }

    /// Finish or undo the operation that a power cut or a failure stopped. Without one, nothing.
    pub fn settle(&self, source: &dyn RowSource) -> Result<(), Refusal> {
        let Some(journal) = self.kept.journal()? else {
            return if self.has_a_rest()? { self.remove_last() } else { Ok(()) };
        };
        match journal.operation {
            Task::Install if journal.committed => self.finish_install(&journal, source),
            Task::Install => self.undo_install(&journal, source),
            Task::Uninstall => self.finish_uninstall(&journal, source),
        }
    }

    /// What the updater does at each of its starts, before any service (PRC-5.5, PRC-7.8): no service
    /// is open for `ornis` only any more, its own operation is settled, and the devices arrive again at
    /// every service that no hold names.
    pub fn start(&self, source: &dyn RowSource) -> Result<(), Refusal> {
        self.manager.say_settled(false)?;
        self.kept.remove_permission()?;
        self.settle(source)?;
        self.settle_provider()?;
        self.settle_certificates()?;
        // The rules are in force before any service listens (NET-5.9).
        self.keep_rules()?;
        self.open_what_no_hold_names()?;
        if self.keeps_nothing() {
            return Ok(());
        }
        // Only a permission of this start counts: one that a power cut left could not be deleted.
        Ok(self.manager.say_settled(true)?)
    }

    /// Start every service that starts with the computer: they did not while the operation was not
    /// settled. One that is held, or that runs already, is as it was, and one that cannot start does not
    /// keep the others from it.
    pub fn start_services(&self) -> Result<(), Refusal> {
        let Some(installed) = self.kept.installed()? else {
            return Ok(());
        };
        let services = self.installation(&installed)?.services().into_iter();
        let started = services
            .filter(|service| service.role == Role::Module)
            .map(|service| self.manager.start(&service.name));
        // Every one is asked before the first failure is told.
        let started: Vec<_> = started.collect();
        Ok(started.into_iter().collect::<Result<(), SystemError>>()?)
    }
}

/// Whether `service` is that of the updater itself.
fn is_updater(service: &Service) -> bool {
    service.role == Role::Updater
}

/// The folders of the programs among `folders`.
fn programs_only(folders: &[Folder]) -> Vec<Folder> {
    let programs = folders.iter().filter(|folder| folder.purpose == Purpose::Programs);
    programs.cloned().collect()
}
