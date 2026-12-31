//! Operation 7: writing one secret or one certificate (PRC-5.7), in the place that the sheet of the
//! installed row declares and never in one that `ornis` gives.

use crate::message::Secret;
use crate::refusal::Refusal;
use crate::updater::Updater;
use ornis_findings::Module;
use ornis_module::{
    Folder, Installation, Owner, Purpose, SecretKind, SecretPlace, folders_of, own_secret, provider_secret,
    secret_places,
};
use ornis_release_sheet::ReleaseSheet;
use ornis_updater_files::Installed;
use serde::Deserialize;
use std::fmt;
use zeroize::Zeroizing;

/// The most bytes of a secret or of a certificate.
const SECRET_LIMIT: usize = 64 * 1024;

/// A text that is never shown (PRI-6), and is overwritten when it is dropped, also one that is refused.
#[derive(Clone, Deserialize)]
#[serde(try_from = "Zeroizing<String>")]
pub struct SecretText(Zeroizing<String>);

impl TryFrom<Zeroizing<String>> for SecretText {
    type Error = &'static str;

    fn try_from(text: Zeroizing<String>) -> Result<Self, Self::Error> {
        if text.is_empty() || text.len() > SECRET_LIMIT || text.contains('\0') {
            // The error does not say what the text was.
            Err("not a secret")
        } else {
            Ok(Self(text))
        }
    }
}

impl SecretText {
    /// The text, only to be written in its place or read as a certificate or a key.
    pub fn text(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SecretText {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SecretText")
    }
}

/// The secret folder of `owner`.
pub(crate) fn folder_of(installation: &Installation, owner: Owner) -> Result<Folder, Refusal> {
    let is_it = |folder: &Folder| folder.owner == owner && folder.purpose == Purpose::Secrets;
    folders_of(installation).into_iter().find(is_it).ok_or(Refusal::Unknown)
}

impl Updater {
    /// Write what `secret` says for the module `name`.
    pub(crate) fn write_secret(&self, installed: &Installed, name: &str, secret: &Secret) -> Result<(), Refusal> {
        let installation = self.installation(installed)?;
        if let Secret::Given { key, value } = secret {
            return self.write_given(&installation, (name, key), value.as_ref());
        }
        let module = Module::ALL.into_iter().find(|module| module.as_str() == name);
        let module = module.ok_or(Refusal::Unknown)?;
        let sheet = installation.sheet(module).ok_or(Refusal::Unknown)?;
        let owner = Owner::Module(module);
        match secret {
            Secret::Generated { key } => {
                let folder = folder_of(&installation, owner)?;
                let places = secret_places(sheet, owner, &self.layout);
                let place = places.iter().find(|place| place.key == *key).ok_or(Refusal::Unknown)?;
                match place.kind {
                    // A module may protect its data with it (PRC-5.7, 1).
                    SecretKind::Generated(_) if self.ground.has_secret(&place.path)? => Err(Refusal::SecretExists),
                    SecretKind::Generated(bytes) => self.generate(&folder, place, bytes),
                    _ => Err(Refusal::Unknown),
                }
            }
            Secret::Client { issuer, value } => {
                let (folder, file) = self.client_place(&installation, name, Some(issuer))?;
                Ok(self
                    .ground
                    .write_secrets(&folder, &[(&file, value.text().as_bytes())])?)
            }
            // The certificates have their own ways, because they answer more than the others.
            _ => Err(Refusal::Unknown),
        }
    }

    /// Write the secret `key` of `owner`, or delete it without a `value`.
    fn write_given(
        &self,
        installation: &Installation,
        (owner, key): (&str, &str),
        value: Option<&SecretText>,
    ) -> Result<(), Refusal> {
        let known = [
            (Owner::Ornis, &own_secret::ALL[..]),
            (Owner::Provider, &[provider_secret::PREPARATION_KEY]),
        ];
        let known = known
            .into_iter()
            .find(|(known, keys)| known.as_str() == owner && keys.contains(&key));
        let folder = folder_of(installation, known.ok_or(Refusal::Unknown)?.0)?;
        let written = match value {
            Some(value) => self.ground.write_secrets(&folder, &[(key, value.text().as_bytes())]),
            None => self.ground.remove_secret(&folder, key),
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
