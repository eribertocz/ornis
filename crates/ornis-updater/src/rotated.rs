//! The client secrets of a rotation (SEC-5.3, PRC-5.7): `ornis` keeps no copy of one, so the one that a new secret replaces
//! stays here, beside it and as closed, until the task that replaced it brings it back or forgets it.

use crate::refusal::Refusal;
use crate::secrets::SecretText;
use crate::secrets::folder_of;
use crate::updater::Updater;
use ornis_durable::{Version, Wiped};
use ornis_findings::Module;
use ornis_module::{Folder, Installation, IssuerIdentifier, Owner, issuer_secret, own_secret};
use ornis_random::TaskIdentifier;
use ornis_services::SystemError;
use ornis_updater_files::Installed;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::ErrorKind;
use zeroize::Zeroizing;

/// The file of the earlier secrets of a service, in its secret folder.
const EARLIER_FILE: &str = "earlier-client-secrets.json";
/// What cannot be read there is never guessed.
const DAMAGED: Refusal = Refusal::System(SystemError::Failed(ErrorKind::InvalidData, None));

/// The document of [`EARLIER_FILE`].
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Earlier {
    version: Version<1>,
    task: String,
    /// The name of each file, and what it had; nothing for one that was not there.
    secrets: BTreeMap<String, Option<Zeroizing<String>>>,
}

/// What a rotation does with the secrets that it replaced.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum End {
    /// They come back.
    Undo,
    /// They go: the new ones work.
    Settle,
}

impl Updater {
    fn secret_text(&self, folder: &Folder, name: &str) -> Result<Option<Zeroizing<String>>, Refusal> {
        let bytes = self.ground.read_secret(&folder.path.join(name))?;
        let text = bytes.map(|bytes| String::from_utf8(bytes).map(Zeroizing::new));
        text.transpose().map_err(|_| DAMAGED)
    }

    fn earlier(&self, folder: &Folder) -> Result<Option<Earlier>, Refusal> {
        let text = self.secret_text(folder, EARLIER_FILE)?;
        let earlier = text.map(|text| serde_json::from_str(&text)).transpose();
        earlier.map_err(|_| DAMAGED)
    }

    /// The secret folder of the service `name`, and the file of its client secret in `issuer`; without one, that of `ornis`
    /// itself in the bundled provider.
    pub(crate) fn client_place(
        &self,
        installation: &Installation,
        name: &str,
        issuer: Option<&str>,
    ) -> Result<(Folder, String), Refusal> {
        let Some(issuer) = issuer else {
            let is_own = name == Owner::Ornis.as_str();
            is_own.then_some(()).ok_or(Refusal::Unknown)?;
            return Ok((
                folder_of(installation, Owner::Ornis)?,
                own_secret::PROVIDER_CLIENT.to_owned(),
            ));
        };
        let module = Module::ALL.into_iter().find(|module| module.as_str() == name);
        let module = module.ok_or(Refusal::Unknown)?;
        let (sheet, owner) = (
            installation.sheet(module).ok_or(Refusal::Unknown)?,
            Owner::Module(module),
        );
        let issuer = IssuerIdentifier::new(issuer).ok_or(Refusal::Unknown)?;
        let place = issuer_secret(sheet, owner, &self.layout, &issuer).ok_or(Refusal::Unknown)?;
        Ok((folder_of(installation, owner)?, place.key))
    }

    /// Write the new client secret `value` of the service `name`, once the one that is there is kept for `task`.
    pub(crate) fn rotate_client(
        &self,
        installed: &Installed,
        task: TaskIdentifier,
        (name, issuer): (&str, Option<&str>),
        value: &SecretText,
    ) -> Result<(), Refusal> {
        let (folder, file) = self.client_place(&self.installation(installed)?, name, issuer)?;
        let task = task.to_string();
        // What another task left is of one that has ended.
        let earlier = self.earlier(&folder)?.filter(|earlier| earlier.task == task);
        let mut earlier = earlier.unwrap_or(Earlier {
            version: Version,
            task,
            secrets: BTreeMap::new(),
        });
        if !earlier.secrets.contains_key(&file) {
            earlier.secrets.insert(file.clone(), self.secret_text(&folder, &file)?);
            let document = Wiped::json(&earlier).map_err(|_| DAMAGED)?;
            self.ground
                .write_secrets(&folder, &[(EARLIER_FILE, document.as_ref())])?;
        }
        Ok(self
            .ground
            .write_secrets(&folder, &[(&file, value.text().as_bytes())])?)
    }

    /// End what `task` rotated of the service `name`. When it rotated nothing there, nothing changes.
    pub(crate) fn end_rotation(
        &self,
        installed: &Installed,
        task: TaskIdentifier,
        name: &str,
        end: End,
    ) -> Result<(), Refusal> {
        let known = Module::ALL.into_iter().map(Owner::Module).chain([Owner::Ornis]);
        let owner = known.into_iter().find(|owner| owner.as_str() == name);
        let folder = folder_of(&self.installation(installed)?, owner.ok_or(Refusal::Unknown)?)?;
        let earlier = self
            .earlier(&folder)?
            .filter(|earlier| earlier.task == task.to_string());
        let Some(earlier) = earlier else { return Ok(()) };
        for (file, value) in earlier.secrets.iter().filter(|_| end == End::Undo) {
            match value {
                Some(value) => self.ground.write_secrets(&folder, &[(file, value.as_bytes())])?,
                None => self.ground.remove_secret(&folder, file)?,
            }
        }
        // Last: until then the same is done again.
        Ok(self.ground.remove_secret(&folder, EARLIER_FILE)?)
    }
}
