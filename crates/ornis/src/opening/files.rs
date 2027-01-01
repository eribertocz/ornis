//! Where the services listen, in the files that say it: that of the configuration, that of each module, and that of the bundled
//! provider. Every service is stopped meanwhile.

use super::openings::{FAILED, OpeningDoors, failed};
use crate::identity::{OfficeProvider, ProviderHost};
use crate::network::address::Address;
use ornis_configuration::{CONFIGURATION_FILE, Configuration, Devices, devices_written, with_devices};
use ornis_durable::{DiskError, FileName, replace};
use ornis_task::Failure;

/// The setting of the bundled provider with the address where it listens (IDP-4.7).
pub(super) const PROVIDER_LISTENS: &str = "HOST";

fn file() -> Result<FileName, DiskError> {
    FileName::new(CONFIGURATION_FILE).ok_or(DiskError::Refused)
}

impl OpeningDoors {
    fn configuration_bytes(&self) -> Result<Vec<u8>, Failure> {
        Ok(self.configuration.read(&file()?)?.ok_or(DiskError::Missing)?)
    }

    /// The address of the installation, for other devices when `is_for_others`, whatever its file says of them now.
    pub(super) fn address(&self, is_for_others: bool) -> Result<Address, Failure> {
        let devices = if is_for_others {
            Devices::OtherDevices
        } else {
            Devices::ThisComputer
        };
        let bytes = with_devices(&self.configuration_bytes()?, Some(devices)).map_err(failed)?;
        let configuration = Configuration::parse(&bytes).map_err(failed)?;
        let address = Address::of(&configuration).or_else(|| Address::of_domain(&configuration));
        address.ok_or(FAILED)
    }

    /// Whether the file of the configuration says which devices use the installation.
    pub(super) fn is_written(&self) -> Result<bool, Failure> {
        devices_written(&self.configuration_bytes()?).map_err(failed)
    }

    /// Let everything be for `devices` from its next start. The same again changes nothing.
    pub(super) fn listen(&self, address: &Address, devices: Option<Devices>) -> Result<(), Failure> {
        let listen = address.listen().to_string();
        let office = &self.backups.office;
        let installation = (self.backups.installation)().ok_or(FAILED)?;
        for (module, _) in installation.modules() {
            office.listen(&installation, *module, &listen).map_err(failed)?;
        }
        let provider = OfficeProvider::new(office.clone());
        if let Some(mut settings) = provider.settings() {
            let before = settings.insert(PROVIDER_LISTENS.to_owned(), listen.clone());
            if before.as_ref() != Some(&listen) {
                provider.configure(settings).map_err(failed)?;
            }
        }
        // The last one: until it says it, everything else goes back.
        let there = self.configuration_bytes()?;
        let wanted = with_devices(&there, devices).map_err(failed)?;
        if wanted != there {
            replace(self.configuration.as_ref(), &file()?, &wanted)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::PROVIDER_LISTENS;
    use ornis_identity::Settings;
    use std::net::Ipv4Addr;
    use std::path::Path;

    #[test]
    fn net_1_6_the_setting_that_changes_is_the_one_where_the_provider_listens() {
        let of = |address: Ipv4Addr| {
            let nothing = Path::new("x");
            let settings = Settings {
                address: "https://x.local:8443",
                listens_on: address.into(),
                port: 8443,
                own_port: 1,
                notified: Default::default(),
                state: nothing,
                encryption_key: nothing,
                certificate: nothing,
                certificate_key: nothing,
                roots: None,
                preparation_key: None,
                images: None,
            };
            settings.environment()
        };
        let mut here = of(Ipv4Addr::LOCALHOST);
        here.insert(PROVIDER_LISTENS.to_owned(), "0.0.0.0".to_owned());
        assert_eq!(here, of(Ipv4Addr::UNSPECIFIED));
    }
}
