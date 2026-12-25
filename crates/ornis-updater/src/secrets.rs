//! Operation 7: writing one secret or one certificate (PRC-5.7), in the place that the sheet of the
//! installed row declares and never in one that `ornis` gives.

use crate::kept::Installed;
use crate::message::Secret;
use crate::refusal::Refusal;
use crate::updater::Updater;
use ornis_findings::Module;
use ornis_module::{
    Folder, Installation, IssuerIdentifier, Owner, Purpose, SecretKind, SecretPlace, folders_of, issuer_secret,
    provider_secret, secret_places,
};
use ornis_release_sheet::ReleaseSheet;

/// The secret folder of `owner`.
pub(crate) fn folder_of(installation: &Installation, owner: Owner) -> Result<Folder, Refusal> {
    let is_it = |folder: &Folder| folder.owner == owner && folder.purpose == Purpose::Secrets;
    folders_of(installation).into_iter().find(is_it).ok_or(Refusal::Unknown)
}

impl Updater {
    /// Write what `secret` says for the module `name`.
    pub(crate) fn write_secret(&self, installed: &Installed, name: &str, secret: &Secret) -> Result<(), Refusal> {
        let installation = self.installation(installed)?;
        if name == Owner::Provider.as_str() {
            return self.write_preparation_key(&installation, secret);
        }
        let module = Module::ALL.into_iter().find(|module| module.as_str() == name);
        let module = module.ok_or(Refusal::Unknown)?;
        let sheet = installation.sheet(module).ok_or(Refusal::Unknown)?;
        let owner = Owner::Module(module);
        let folder = folder_of(&installation, owner)?;
        let places = secret_places(sheet, owner, &self.layout);
        let place_of = |kind| places.iter().find(|place| place.kind == kind).ok_or(Refusal::Unknown);
        match secret {
            Secret::Generated { key } => {
                let place = places.iter().find(|place| place.key == *key).ok_or(Refusal::Unknown)?;
                match place.kind {
                    // A module may protect its data with it (PRC-5.7, 1).
                    SecretKind::Generated(_) if self.ground.has_secret(&place.path)? => Err(Refusal::SecretExists),
                    SecretKind::Generated(bytes) => self.generate(&folder, place, bytes),
                    _ => Err(Refusal::Unknown),
                }
            }
            Secret::Client { issuer, value } => {
                let issuer = IssuerIdentifier::new(issuer).ok_or(Refusal::Unknown)?;
                let place = issuer_secret(sheet, owner, &self.layout, &issuer).ok_or(Refusal::Unknown)?;
                Ok(self.ground.write_secrets(&folder, &[(&place.key, value.bytes())])?)
            }
            Secret::Certificate { certificate, key } => {
                // Both places are known before the first write.
                let (certificates, keys) = (
                    place_of(SecretKind::Certificate)?,
                    place_of(SecretKind::CertificateKey)?,
                );
                // Neither takes its place before both are written: a full disk leaves the old pair.
                let files = [
                    (keys.key.as_str(), key.bytes()),
                    (&certificates.key, certificate.bytes()),
                ];
                Ok(self.ground.write_secrets(&folder, &files)?)
            }
            // It has its own way, because it answers more than the others.
            Secret::Leaf { .. } | Secret::Preparation { .. } => Err(Refusal::Unknown),
        }
    }

    /// The one secret of the provider that `ornis` gives and takes away (IDP-4.4).
    fn write_preparation_key(&self, installation: &Installation, secret: &Secret) -> Result<(), Refusal> {
        let Secret::Preparation { value } = secret else {
            return Err(Refusal::Unknown);
        };
        let (folder, name) = (
            folder_of(installation, Owner::Provider)?,
            provider_secret::PREPARATION_KEY,
        );
        let written = match value {
            Some(value) => self.ground.write_secrets(&folder, &[(name, value.bytes())]),
            None => self.ground.remove_secret(&folder, name),
        };
        Ok(written?)
    }

    fn generate(&self, folder: &Folder, place: &SecretPlace, bytes: u8) -> Result<(), Refusal> {
        self.make_secret(folder, &place.key, bytes)
    }

    /// Make the secret `name` of `folder`: so many random bytes, in hexadecimal (DLV-6.7).
    pub(crate) fn make_secret(&self, folder: &Folder, name: &str, bytes: u8) -> Result<(), Refusal> {
        let mut random = vec![0; usize::from(bytes)];
        self.randomness.fill(&mut random)?;
        let text: String = random.iter().map(|byte| format!("{byte:02x}")).collect();
        Ok(self.ground.write_secrets(folder, &[(name, text.as_bytes())])?)
    }

    /// Make every generated secret of `sheet` that does not exist yet.
    pub(crate) fn generate_missing(
        &self,
        installation: &Installation,
        module: Module,
        sheet: &ReleaseSheet,
    ) -> Result<(), Refusal> {
        let owner = Owner::Module(module);
        let folder = folder_of(installation, owner)?;
        for place in secret_places(sheet, owner, &self.layout) {
            if let SecretKind::Generated(bytes) = place.kind
                && !self.ground.has_secret(&place.path)?
            {
                self.generate(&folder, &place, bytes)?;
            }
        }
        Ok(())
    }
}
