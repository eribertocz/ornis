//! The configuration of a module: only the keys that its sheet names (DLV-6.6 to DLV-6.8).

use crate::keys::{ENTRY, Keys, Wanted};
use crate::name::Owner;
use crate::secrets::{IssuerIdentifier, SecretPlace, issuer_secret, secret_places};
use crate::services::Installation;
use crate::shared::{NotMerged, merged};
use ornis_findings::Module;
use ornis_release_sheet::{Bindings, ConfigurationKey, ReleaseSheet};
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::path::Path;
use toml::{Table, Value};

/// One issuer of the people of the installation (DLV-12.2), and the client of the module in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issuer {
    /// Its name in the file.
    pub identifier: IssuerIdentifier,
    /// The issuer identifier, an `https` address.
    pub issuer: String,
    /// The client identifier that `ornis` registered.
    pub client: String,
    /// The claim that carries the groups.
    pub groups_claim: String,
    /// The most scopes that this issuer may give.
    pub scope_ceiling: Vec<String>,
    /// The claim that carries the scopes of a person (DLV-6.8).
    pub scope_claim: Option<String>,
}

/// What an installation decides for one module (DLV-6.6).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Values {
    /// The address where the service listens.
    pub listen_address: String,
    /// The port where it listens.
    pub listen_port: u16,
    /// The address that persons and modules use.
    pub public_url: String,
    /// The issuers.
    pub issuers: Vec<Issuer>,
    /// The role of each group.
    pub roles: BTreeMap<String, String>,
    /// The address of each other module.
    pub peers: HashMap<Module, String>,
    /// The language of the texts.
    pub language: String,
}

/// Why the configuration of a module cannot be written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BindingError {
    /// Two keys of the sheet cannot be in one file: this one is also a table, or is written twice.
    Conflict(String),
    /// The module does not publish this role.
    Role(String),
    /// A path cannot be written as text.
    Path,
}

impl fmt::Display for BindingError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Conflict(key) => write!(formatter, "the key {key} is in conflict with another"),
            Self::Role(role) => write!(formatter, "the module has no role {role}"),
            Self::Path => formatter.write_str("a path is not text"),
        }
    }
}

impl std::error::Error for BindingError {}

fn text(path: &Path) -> Result<Value, BindingError> {
    path.to_str()
        .map(|path| Value::String(path.to_owned()))
        .ok_or(BindingError::Path)
}

/// The reference to the secret file `place` (DLV-6.4).
fn reference(place: &SecretPlace) -> Result<Value, BindingError> {
    let file = ("file".to_owned(), text(&place.path)?);
    Ok(Value::Table(Table::from_iter([file])))
}

/// What `ornis` writes in the configuration of a module: the bindings of its sheet and the keys of its state, and nothing
/// else.
#[derive(Clone, Debug, PartialEq)]
pub struct Configuration {
    keys: Keys,
    is_shared: bool,
}

impl Configuration {
    /// Whether the module writes in the same file, because the folder of it is one of its places (DLV-9.6, DLV-6.11).
    pub const fn is_shared(&self) -> bool {
        self.is_shared
    }

    /// A whole new file, as TOML.
    pub fn whole(&self) -> String {
        self.keys.table().to_string()
    }

    /// The file `text` of the module with these keys, and everything else as it was, byte for byte (DLV-6.11); `None` when
    /// they all have their values already.
    pub fn merged_into(&self, text: &str) -> Result<Option<String>, NotMerged> {
        merged(text, &self.keys)
    }
}

/// The one key that says where the service of `module` listens, to change it alone: `None` for a module that does not have it.
pub fn listening_of(
    installation: &Installation,
    module: Module,
    listen_address: &str,
) -> Result<Option<Configuration>, BindingError> {
    let sheet = installation.sheet(module);
    let configuration = sheet.and_then(|sheet| Some((sheet, sheet.configuration()?)));
    let Some((sheet, configuration)) = configuration else {
        return Ok(None);
    };
    let Some(key) = &configuration.bindings.listen_address else {
        return Ok(None);
    };
    let mut keys = Keys::default();
    set(&mut keys, key.as_str(), Value::String(listen_address.to_owned()))?;
    Ok(Some(Configuration {
        keys,
        is_shared: is_shared(sheet),
    }))
}

/// The configuration of `module`. A key that the module does not have is not written. `None` for a module without
/// a configuration, or that the row does not include.
pub fn configuration_of(
    installation: &Installation,
    module: Module,
    values: &Values,
) -> Result<Option<Configuration>, BindingError> {
    let Some(sheet) = installation.sheet(module) else {
        return Ok(None);
    };
    let Some(configuration) = sheet.configuration() else {
        return Ok(None);
    };
    let bindings = &configuration.bindings;
    let mut file = Keys::default();
    let plain = [
        (&bindings.listen_address, Value::String(values.listen_address.clone())),
        (&bindings.listen_port, Value::Integer(values.listen_port.into())),
        (&bindings.public_url, Value::String(values.public_url.clone())),
        (&bindings.language, Value::String(values.language.clone())),
    ];
    for (key, value) in plain {
        set_present(&mut file, key.as_ref(), value)?;
    }
    write_files(&mut file, installation, module, sheet)?;
    write_issuers(&mut file, installation, module, sheet, values)?;
    write_roles(&mut file, bindings, values)?;
    for peer in &bindings.peers {
        if let Some(address) = values.peers.get(&peer.module) {
            set(&mut file, peer.key.as_str(), Value::String(address.clone()))?;
        }
    }
    Ok(Some(Configuration {
        keys: file,
        is_shared: is_shared(sheet),
    }))
}

/// Whether the folder of its configuration is one of the places of the module of `sheet`.
fn is_shared(sheet: &ReleaseSheet) -> bool {
    sheet.state().iter().any(|place| place.configuration_key.is_none())
}

/// Write `value` at the dotted `key`.
fn set(file: &mut Keys, key: &str, value: Value) -> Result<(), BindingError> {
    file.set(key, Wanted::Whole(value))
}

fn set_present(file: &mut Keys, key: Option<&ConfigurationKey>, value: Value) -> Result<(), BindingError> {
    key.map_or(Ok(()), |key| set(file, key.as_str(), value))
}

/// The secret places, the places of the state and those of other modules that this one reads.
fn write_files(
    file: &mut Keys,
    installation: &Installation,
    module: Module,
    sheet: &ReleaseSheet,
) -> Result<(), BindingError> {
    use crate::secrets::SecretKind;
    let (layout, owner) = (installation.layout(), Owner::Module(module));
    for place in secret_places(sheet, owner, layout) {
        // The certificate, its key and the authorities are a path, never a reference (DLV-6.7).
        let value = match place.kind {
            SecretKind::Generated(_) | SecretKind::ClientSecret => reference(&place)?,
            SecretKind::CertificateKey | SecretKind::Certificate | SecretKind::Authorities => text(&place.path)?,
        };
        set(file, &place.key, value)?;
    }
    for place in sheet.state() {
        let path = layout.state(owner).join(place.name.as_str());
        set_present(file, place.configuration_key.as_ref(), text(&path)?)?;
    }
    let peers = sheet
        .configuration()
        .map(|configuration| &configuration.bindings.peer_places);
    for peer in peers.into_iter().flatten() {
        if installation.sheet(peer.module).is_some() {
            let path = layout.state(Owner::Module(peer.module)).join(peer.place.as_str());
            set(file, peer.key.as_str(), text(&path)?)?;
        }
    }
    Ok(())
}

/// The array of the issuers, with the keys inside each that the module has.
fn write_issuers(
    file: &mut Keys,
    installation: &Installation,
    module: Module,
    sheet: &ReleaseSheet,
    values: &Values,
) -> Result<(), BindingError> {
    let bindings = sheet.configuration().map(|configuration| &configuration.bindings);
    let Some((bindings, key)) = bindings.and_then(|bindings| Some((bindings, bindings.issuers.as_ref()?))) else {
        return Ok(());
    };
    let mut entries = Vec::new();
    for issuer in &values.issuers {
        let mut entry = Keys::default();
        set(&mut entry, ENTRY, Value::String(issuer.identifier.to_string()))?;
        set(&mut entry, "issuer", Value::String(issuer.issuer.clone()))?;
        if let Some(keys) = &bindings.issuer_keys {
            let ceiling = issuer.scope_ceiling.iter().cloned().map(Value::String).collect();
            set_present(
                &mut entry,
                keys.client_id.as_ref(),
                Value::String(issuer.client.clone()),
            )?;
            let groups = Value::String(issuer.groups_claim.clone());
            set_present(&mut entry, keys.groups_claim.as_ref(), groups)?;
            set_present(&mut entry, keys.scope_ceiling.as_ref(), Value::Array(ceiling))?;
            if let Some(claim) = &issuer.scope_claim {
                set_present(&mut entry, keys.scope_claim.as_ref(), Value::String(claim.clone()))?;
            }
            let owner = Owner::Module(module);
            if let Some(place) = issuer_secret(sheet, owner, installation.layout(), &issuer.identifier) {
                set_present(&mut entry, keys.client_secret.as_ref(), reference(&place)?)?;
            }
        }
        entries.push(entry);
    }
    file.set(key.as_str(), Wanted::Entries(entries))
}

/// The table from each group to a role that the module publishes.
fn write_roles(file: &mut Keys, bindings: &Bindings, values: &Values) -> Result<(), BindingError> {
    let Some(mapping) = &bindings.role_mapping else {
        return Ok(());
    };
    let published = |role: &String| mapping.roles.iter().any(|known| known.as_str() == role);
    if let Some(unknown) = values.roles.values().find(|role| !published(role)) {
        return Err(BindingError::Role(unknown.clone()));
    }
    let roles = values.roles.iter();
    let roles = roles.map(|(group, role)| (group.clone(), Value::String(role.clone())));
    set(file, mapping.key.as_str(), Value::Table(roles.collect()))
}
