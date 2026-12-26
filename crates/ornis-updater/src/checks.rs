//! What phase 1 looks at before it changes anything (INS-5.1): the version of the system, the free space, and
//! the ports, each failure with what a person needs to correct it.

use crate::refusal::Refusal;
use crate::updater::Updater;
use ornis_names::{ROOT_PORT, Service};

/// The free space that an installation needs, without that of the data [Default] (INS-7.1).
pub const NEEDED_BYTES: u64 = 20_000_000_000;

impl Updater {
    /// Refuse a computer where the installation could not work, before anything changes.
    pub(crate) fn check_computer(&self) -> Result<(), Refusal> {
        if let Some(old) = self.computer.old_system() {
            return Err(Refusal::SystemVersion(old));
        }
        if let Some(free) = self.computer.free_bytes().filter(|free| *free < NEEDED_BYTES) {
            return Err(Refusal::Space(free));
        }
        let ports = std::iter::once(ROOT_PORT).chain(Service::ALL.map(Service::port));
        for port in ports {
            // Ports that cannot be read stop nothing.
            if let Ok(Some(holder)) = self.network.ports.holder(port)
                && !holder.is_own
            {
                return Err(Refusal::PortInUse(port, holder.name));
            }
        }
        Ok(())
    }
}
