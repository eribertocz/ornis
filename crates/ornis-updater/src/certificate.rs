//! The certificates that the installation does not sign (PRC-5.7, NET-3.6, NET-3.9): `ornis` brings them, and it was
//! maybe taken over, so each is checked here again before it takes its place.

use crate::leaf::Places;
use crate::message::{Period, Secret, Told};
use crate::refusal::Refusal;
use crate::updater::Updater;
use ornis_certificates::{Accepted, Address, Expected, Files, Invalid, NAMES, Place, SecretFolder};
use ornis_module::{Folder, Owner};
use ornis_random::TaskIdentifier;
use ornis_services::Ground;
use ornis_updater_files::Installed;
use std::time::SystemTime;

/// The secret folder of a service.
struct OfService<'updater> {
    ground: &'updater dyn Ground,
    folder: Folder,
}

impl SecretFolder for OfService<'_> {
    type Error = Refusal;

    fn read(&self, name: &str) -> Result<Option<String>, Refusal> {
        let bytes = self.ground.read_secret(&self.folder.path.join(name))?;
        Ok(bytes.and_then(|bytes| String::from_utf8(bytes).ok()))
    }

    fn write(&self, files: &[(&str, &str)]) -> Result<(), Refusal> {
        let files: Vec<_> = files.iter().map(|(name, text)| (*name, text.as_bytes())).collect();
        Ok(self.ground.write_secrets(&self.folder, &files)?)
    }

    fn remove(&self, name: &str) -> Result<(), Refusal> {
        Ok(self.ground.remove_secret(&self.folder, name)?)
    }
}

/// What is told of the certificate `chain`, from the moment `from` until `until`.
fn told(chain: String, from: SystemTime, until: SystemTime) -> Told {
    Told {
        certificate: Some(Period::new(from, until)),
        chain: Some(chain),
        ..Told::default()
    }
}

/// What is told of one that was accepted.
fn accepted(accepted: Accepted) -> Told {
    told(accepted.chain, accepted.not_before, accepted.not_after)
}

impl Updater {
    /// Do what `secret` says with the certificate of the service `name`.
    pub(crate) fn write_certificate(
        &self,
        installed: &Installed,
        task: TaskIdentifier,
        name: &str,
        secret: &Secret,
    ) -> Result<Told, Refusal> {
        let (Secret::Certificate { address, .. }
        | Secret::PreviousCertificate { address, .. }
        | Secret::SameCertificate { address }
        | Secret::Request { address }
        | Secret::Issued { address, .. }
        | Secret::InPlace { address }) = secret
        else {
            let again = matches!(secret, Secret::Leaf { again: true });
            return self.write_leaf(installed, task, name, again);
        };
        let address = Address::parse(address).ok_or(Refusal::Unknown)?;
        let host = address.name_of(name).ok_or(Refusal::Unknown)?;
        let (folder, files) = self.folder_of_service(self.places_of(&self.installation(installed)?, name)?);
        let place = Place::new(&folder, files);
        let (roots, now) = (self.roots.as_ref(), self.clock.now());
        match secret {
            Secret::Request { .. } => Ok(Told {
                request: Some(place.request(&host)?),
                ..Told::default()
            }),
            Secret::Issued { certificate, .. } => Ok(accepted(place.issued(certificate, &host, roots, now)?)),
            Secret::InPlace { .. } => {
                let there = place.in_place(&address, &host)?;
                Ok(there.map_or_else(Told::default, |there| {
                    told(there.chain, there.not_before, there.not_after)
                }))
            }
            _ => self.write_company(installed, (task, name), (&address, &place), secret),
        }
    }

    /// Put the certificate of the company in the place of the console, or that of the console in `place`.
    fn write_company(
        &self,
        installed: &Installed,
        (task, name): (TaskIdentifier, &str),
        (address, place): (&Address, &Place<'_, OfService<'_>>),
        secret: &Secret,
    ) -> Result<Told, Refusal> {
        let (console, task) = (Owner::Ornis.as_str(), task.to_string());
        let (every, roots, now) = (Expected::EveryService(address), self.roots.as_ref(), self.clock.now());
        match secret {
            Secret::Certificate { certificate, key, .. } if name == console => Ok(accepted(place.load(
                (&task, certificate.text(), key.text()),
                every,
                roots,
                now,
            )?)),
            Secret::PreviousCertificate { loaded, .. } if name == console => {
                Ok(place.unload(&task, loaded).map(|()| Told::default())?)
            }
            Secret::SameCertificate { .. } if name != console => {
                let (folder, files) = self.folder_of_service(self.places_of(&self.installation(installed)?, console)?);
                let given = Place::new(&folder, files).in_place(address, address.as_str())?;
                let given = given.ok_or(Refusal::Certificate(Invalid::Unreadable))?;
                Ok(accepted(place.put(
                    (&given.chain, given.expose_key()),
                    every,
                    roots,
                    now,
                )?))
            }
            _ => Err(Refusal::Unknown),
        }
    }

    /// End what a cut left in the middle of the certificate of any service, before the services start (PRC-5.5).
    pub(crate) fn settle_certificates(&self) -> Result<(), Refusal> {
        let Some(installed) = self.kept.installed()? else {
            return Ok(());
        };
        // Once for all: `ornis` is refused until this ends.
        let installation = self.installation(&installed)?;
        // A service that is not installed has none.
        let places_of = |owner| self.places_of(&installation, owner).ok();
        for places in NAMES.iter().filter_map(|(owner, _)| places_of(owner)) {
            let (folder, files) = self.folder_of_service(places);
            Place::new(&folder, files).settle()?;
        }
        Ok(())
    }

    /// The folder of `places` as this program sees it, and the names of its files.
    fn folder_of_service(&self, places: Places) -> (OfService<'_>, Files) {
        let (ground, folder) = (self.ground.as_ref(), places.folder);
        (OfService { ground, folder }, places.files)
    }
}
