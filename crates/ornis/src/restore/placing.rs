//! The address of what was restored, and the way back of everything (BKP-5.7).

use super::doors::{FAILED, failed};
use super::putting::Restoring;
use crate::backup::Ask;
use crate::network::address::{Address, undo};
use crate::network::issuing_call::{self, Ask as AskIssuing};
use crate::updater_call::{Operation, Secret, ask as ask_updater};
use ornis_durable::FileName;
use ornis_module::Owner;
use ornis_names::Service;
use ornis_random::TaskIdentifier;
use ornis_record::{HEAD_FILE, RECORD_FILE};
use ornis_task::Failure;

impl Restoring {
    /// Let this computer trust the root in force, and write the firewall, the names and the leaves of the address that the
    /// configuration has now. The same again changes nothing.
    pub fn prepare_address(&self, task: TaskIdentifier) -> Result<(), Failure> {
        let configuration = self.doors.configuration()?;
        let updater = self.doors.backups.office.updater.as_ref();
        if let Some(address) = Address::of_domain(&configuration) {
            return ask_updater(updater, task, &address.preparation(None)).map_err(failed);
        }
        let Some(address) = Address::of(&configuration) else {
            return Ok(());
        };
        let authority = issuing_call::ask(self.doors.issuing.as_ref(), task, &AskIssuing::Describe {});
        let authority = authority.map_err(failed)?.ok_or(FAILED)?;
        ask_updater(updater, task, &address.preparation(Some(&authority.root))).map_err(failed)?;
        for module in self.owners()? {
            let secret = Secret::Leaf { again: false };
            ask_updater(updater, task, &Operation::WriteSecret { module, secret }).map_err(failed)?;
        }
        Ok(())
    }

    /// The services with a leaf, by the names of their folders.
    fn owners(&self) -> Result<Vec<String>, Failure> {
        let installation = self.doors.installation()?;
        let modules = installation.modules().iter().map(|(module, _)| module.as_str());
        let provider = self.has_provider_now().then_some(Owner::Provider.as_str());
        let owners = modules.chain(provider).chain([Owner::Ornis.as_str()]);
        let owners = owners.filter(|owner| Service::of_owner(owner).is_some());
        Ok(owners.map(str::to_owned).collect())
    }

    /// Bring back everything that was before the file was put in its place, whatever an interruption left.
    pub fn bring_back(&self, task: TaskIdentifier) -> Result<(), Failure> {
        self.stop_everything(task)?;
        self.doors.end_permission(task)?;
        let restored = self.doors.address().ok().flatten();
        self.doors.ask(task, &Ask::UndoRestore {})?;
        self.forget();
        if !self.before.is_over {
            self.leave_nothing(task, restored.as_ref())?;
        }
        self.read_record_again()?;
        self.read_backups_again()?;
        if !self.before.has_provider && self.has_provider_now() {
            self.turn_provider(task, false)?;
        }
        if self.before.is_over {
            self.prepare_address(task)?;
            self.open_provider(task)?;
        }
        Ok(())
    }

    /// There was no installation: its record and its address go with the rest.
    fn leave_nothing(&self, task: TaskIdentifier, restored: Option<&Address>) -> Result<(), Failure> {
        for name in [RECORD_FILE, HEAD_FILE] {
            let name = FileName::new(name).ok_or(FAILED)?;
            self.doors.state.remove(&name)?;
        }
        let updater = self.doors.backups.office.updater.as_ref();
        restored.map_or(Ok(()), |address| undo(updater, task, address).map_err(failed))
    }

    /// Let the provider, when there is one, answer everybody again.
    pub fn open_provider(&self, task: TaskIdentifier) -> Result<(), Failure> {
        match self.reopened()? {
            Some(reopened) => reopened.keys.open(task).map_err(failed),
            None => Ok(()),
        }
    }
}
