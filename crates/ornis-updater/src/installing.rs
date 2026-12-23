//! The first row, the uninstallation, and what a power cut left of both (PRC-5.5, PRC-5.8).

use crate::kept::{Installed, Journal, Step, Task};
use crate::refusal::Refusal;
use crate::staged::{Leftovers, RowSource};
use crate::updater::Updater;
use ornis_durable::Version as DocumentVersion;
use ornis_findings::Version;
use ornis_module::{Folder, Installation, Owner, Purpose, Role, Service, folders_of};
use ornis_random::TaskIdentifier;
use ornis_services::SystemError;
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
        let installed = self.place(&mut journal, source);
        match installed {
            Ok(()) => self.finish_install(&journal, source),
            Err(refusal) => {
                // What cannot be undone now stays in the journal, and is undone later.
                self.undo_install(&journal, source)?;
                Err(refusal)
            }
        }
    }

    /// The steps before the commit, each in the journal before it begins, and the commit.
    fn place(&self, journal: &mut Journal, source: &dyn RowSource) -> Result<(), Refusal> {
        self.kept.write_journal(journal)?;
        let row = source.verified()?;
        let sheets = row.parts.iter().filter(|part| part.owner != Owner::Ornis);
        let sheets = sheets.map(|part| part.sheet.clone()).collect();
        let installation = Installation::new(self.layout.clone(), sheets, self.computer_bytes);
        self.ground.check(&self.other_folders(&installation))?;
        journal.path = vec![row.version.as_str().to_owned()];
        journal.row = Some(row.version.as_str().to_owned());
        journal.step = Step::Programs;
        self.kept.write_journal(journal)?;
        self.ground.make(&programs_only(&self.other_folders(&installation)))?;
        self.rows.unpack(&row.version, &row.parts)?;
        journal.step = Step::Services;
        self.kept.write_journal(journal)?;
        self.rows.describe(&row.version, &installation)?;
        self.manager.install(&installation.services())?;
        self.ground.make(&self.other_folders(&installation))?;
        for (module, sheet) in installation.modules() {
            self.generate_missing(&installation, *module, sheet)?;
        }
        self.kept.write_table(&row.table)?;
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
        if journal.step == Step::Services {
            self.manager.remove(&installation.services())?;
        }
        self.remove_rest(&installation, source)
    }

    /// The installation of `row` as far as its programs are still there.
    fn left(&self, row: Option<&str>) -> Result<Installation, Refusal> {
        let row = row.and_then(Version::parse).ok_or(Refusal::Unsettled)?;
        let sheets = match self.rows.sheets(&row) {
            // The programs are the last to go: without them, all that needs the sheets is gone.
            Err(SystemError::Failed(ErrorKind::NotFound)) => Vec::new(),
            sheets => sheets?,
        };
        Ok(Installation::new(self.layout.clone(), sheets, self.computer_bytes))
    }

    /// Remove the folders, then the programs, whose sheets say which folders there are, and last what
    /// says that this is not finished.
    fn remove_rest(&self, installation: &Installation, source: &dyn RowSource) -> Result<(), Refusal> {
        let folders = self.other_folders(installation);
        let (programs, others): (Vec<Folder>, Vec<Folder>) = folders
            .into_iter()
            .partition(|folder| folder.purpose == Purpose::Programs);
        self.ground.remove(&others)?;
        self.rows.remove_all()?;
        self.ground.remove(&programs)?;
        source.clear()?;
        self.kept.forget()?;
        self.kept.remove_journal()?;
        // From here on nothing is left but empty folders of the system, which an installation accepts.
        Ok(self.ground.remove(&self.own_folders())?)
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
        let installation = self.left(journal.from.as_deref())?;
        self.kept.remove_permission()?;
        let services = installation.services();
        let (own, others): (Vec<Service>, Vec<Service>) =
            services.into_iter().partition(|service| service.role == Role::Updater);
        self.manager.remove(&others)?;
        self.network.clear()?;
        // Its own service goes when the rest is gone: until then the next start of the computer goes on.
        let folders: Vec<Folder> = self.other_folders(&installation);
        let kept = |folder: &Folder| folder.purpose != Purpose::Programs;
        self.ground
            .remove(&folders.into_iter().filter(kept).collect::<Vec<_>>())?;
        self.manager.remove(&own)?;
        self.remove_rest(&installation, source)
    }

    /// Finish or undo the operation that a power cut or a failure stopped. Without one, nothing.
    pub fn settle(&self, source: &dyn RowSource) -> Result<(), Refusal> {
        let Some(journal) = self.kept.journal()? else {
            return Ok(());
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
        self.kept.remove_permission()?;
        self.settle(source)?;
        self.open_what_no_hold_names()
    }

    /// Start every service that starts with the computer: they did not while the operation was not
    /// settled. One that is held, or that runs already, is as it was.
    pub fn start_services(&self) -> Result<(), Refusal> {
        let Some(installed) = self.kept.installed()? else {
            return Ok(());
        };
        for service in self.installation(&installed)?.services() {
            if service.role == Role::Module {
                self.manager.start(&service.name)?;
            }
        }
        Ok(())
    }
}

/// The folders of the programs among `folders`.
fn programs_only(folders: &[Folder]) -> Vec<Folder> {
    let programs = folders.iter().filter(|folder| folder.purpose == Purpose::Programs);
    programs.cloned().collect()
}
