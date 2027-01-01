//! Operation 10: held services opened for `ornis` only, and the end of that (PRC-7.8).

use crate::refusal::Refusal;
use crate::updater::Updater;
use ornis_module::{Hold, Owner};
use ornis_random::TaskIdentifier;
use ornis_services::{FOREIGN_LIMIT, read_foreign};
use ornis_updater_files::Installed;
use std::collections::BTreeSet;

impl Updater {
    /// Open `services` for `ornis` only: the firewall first refuses every other computer, and only then
    /// they may start. Without services, end that.
    pub(crate) fn open_for_ornis(
        &self,
        installed: &Installed,
        task: TaskIdentifier,
        services: &[String],
    ) -> Result<(), Refusal> {
        if services.is_empty() {
            self.kept.remove_permission()?;
            return self.open_what_no_hold_names();
        }
        let known = self.installation(installed)?.services();
        let known: BTreeSet<&String> = known
            .iter()
            .filter_map(|service| service.hosted.held_as.as_ref())
            .collect();
        if !services.iter().all(|service| known.contains(service)) {
            return Err(Refusal::Unknown);
        }
        // Those of an earlier permission are closed too, and stay so until no hold names them.
        for service in services {
            self.let_arrive(service, false)?;
        }
        let services = services.iter().cloned().collect();
        Ok(self.kept.write_permission(&Hold::new(task.to_string(), services))?)
    }

    /// The services that the hold of `ornis` names. A hold that cannot be read names every one.
    fn is_held(&self, service: &str) -> bool {
        let file = self.layout.state(Owner::Ornis).join("hold.json");
        match read_foreign(&file, FOREIGN_LIMIT) {
            Ok(None) => false,
            Ok(Some(bytes)) => {
                let hold: Result<Hold, _> = serde_json::from_slice(&bytes);
                hold.map_or(true, |hold| hold.services.contains(service))
            }
            Err(_) => true,
        }
    }

    /// Let the devices arrive again at each closed service that no hold names.
    pub(crate) fn open_what_no_hold_names(&self) -> Result<(), Refusal> {
        for service in self.address()?.closed {
            if !self.is_held(&service) {
                self.let_arrive(&service, true)?;
            }
        }
        Ok(())
    }
}
