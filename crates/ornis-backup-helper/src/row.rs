//! What is installed, as the updater recorded it and as its sheets say: nothing of it comes from who calls.

use crate::refusal::Refusal;
use ornis_compatibility::Table;
use ornis_findings::{Module, Version};
use ornis_module::{Folder, Installation, Layout, Owner, ProviderPlace, Purpose, folders_of};
use ornis_release_sheet::{BackupMethod, ReleaseSheet, StateRole};
use ornis_services::Rows;
use ornis_updater_files::Kept;

/// Every exchange folder that an installation in `layout` may have, for who does not know which row it is.
pub(crate) fn possible_exchanges(layout: &Layout) -> Vec<Folder> {
    let modules = Module::ALL.into_iter().map(Owner::Module);
    let owners = modules.chain([Owner::Provider, Owner::Ornis]);
    let folder = |owner: Owner| Folder {
        path: layout.exchange(owner),
        owner,
        purpose: Purpose::Exchange,
        accounts: vec![owner.service()],
        readers: Vec::new(),
        is_written: false,
    };
    owners.map(folder).collect()
}

/// The installed row.
pub(crate) struct Row {
    /// Its version.
    pub version: Version,
    /// The label of the installation (NET-2.1).
    pub name: String,
    /// That of the bundled provider, while it is on.
    pub provider: Option<Version>,
    installation: Installation,
    folders: Vec<Folder>,
}

/// One durable place of a module: its name, and its folder.
pub(crate) type Place<'row> = (&'row str, &'row Folder);

impl Row {
    /// What `kept`, the folder of the updater, and `rows`, the programs, say; `None` only when nothing is installed.
    pub fn read(layout: &Layout, kept: &Kept, rows: &dyn Rows) -> Result<Option<Self>, Refusal> {
        let Some(installed) = kept.installed()? else {
            return Ok(None);
        };
        let version = Version::parse(&installed.row).ok_or(Refusal::Row)?;
        let sheets = rows.sheets(&version).map_err(|_| Refusal::Row)?;
        let has_provider = rows.has_provider(&version) && installed.provider;
        let provider = has_provider.then(|| provider_of(kept, &version)).transpose()?;
        // The memory of the computer decides nothing about the folders.
        let installation = Installation::new(layout.clone(), sheets, 0).with_provider(has_provider.then_some(true));
        Ok(Some(Self {
            name: kept.address()?.map(|address| address.installation).unwrap_or_default(),
            version,
            provider,
            folders: folders_of(&installation),
            installation,
        }))
    }

    /// The modules, each with its sheet.
    pub fn modules(&self) -> &[(Module, ReleaseSheet)] {
        self.installation.modules()
    }

    /// The module `name` and its sheet.
    pub fn module(&self, name: &str) -> Result<(Module, &ReleaseSheet), Refusal> {
        let known = self.modules().iter().find(|(module, _)| module.as_str() == name);
        known.map(|(module, sheet)| (*module, sheet)).ok_or(Refusal::Unknown)
    }

    fn folder(&self, owner: Owner, purpose: &Purpose) -> Result<&Folder, Refusal> {
        let mut folders = self.folders.iter();
        let found = folders.find(|folder| folder.owner == owner && folder.purpose == *purpose);
        found.ok_or(Refusal::Unknown)
    }

    /// The configuration of `ornis`, and its state.
    pub fn of_ornis(&self) -> Result<[&Folder; 2], Refusal> {
        Ok([
            self.folder(Owner::Ornis, &Purpose::Configuration)?,
            self.folder(Owner::Ornis, &Purpose::OwnState)?,
        ])
    }

    /// Every secret folder, in byte order of the name of its owner as a folder.
    pub fn secrets(&self) -> Vec<&Folder> {
        let is_secret = |folder: &&Folder| match folder.purpose {
            Purpose::Secrets | Purpose::OwnSecrets => true,
            _ => folder.path == self.installation.layout().secrets(Owner::BackupHelper),
        };
        let mut secrets: Vec<&Folder> = self.folders.iter().filter(is_secret).collect();
        secrets.sort_by_key(|folder| format!("{}/", folder.owner.as_str()));
        secrets
    }

    /// The exchange folder of `owner`.
    pub fn exchange(&self, owner: Owner) -> Result<&Folder, Refusal> {
        self.folder(owner, &Purpose::Exchange)
    }

    /// The exchange folder of the module or of the provider `name`.
    pub fn exchange_of(&self, name: &str) -> Result<&Folder, Refusal> {
        if name == Owner::Provider.as_str() {
            return self.exchange(Owner::Provider);
        }
        self.exchange(Owner::Module(self.module(name)?.0))
    }

    /// Every exchange folder.
    pub fn exchanges(&self) -> impl Iterator<Item = &Folder> {
        self.folders.iter().filter(|folder| folder.purpose == Purpose::Exchange)
    }

    /// The durable places of `module`: one that names the file of its configuration is the folder of that file (DLV-9.6).
    pub fn places<'row>(&'row self, module: Module, sheet: &'row ReleaseSheet) -> Result<Vec<Place<'row>>, Refusal> {
        let layout = self.installation.layout();
        let owner = Owner::Module(module);
        let durable = sheet.state().iter().filter(|place| place.role == StateRole::Durable);
        let places = durable.map(|place| {
            let name = place.name.as_str();
            let path = match place.configuration_key {
                Some(_) => layout.state(owner).join(name),
                None => layout.configuration(owner),
            };
            let folder = self.folders.iter().find(|folder| folder.path == path);
            folder.map(|folder| (name, folder)).ok_or(Refusal::Unknown)
        });
        places.collect()
    }

    /// Every place of `module`, also those that no backup has: what a cache holds is of the state that goes.
    pub fn all_places(&self, module: Module, sheet: &ReleaseSheet) -> Vec<&Folder> {
        let (layout, owner) = (self.installation.layout(), Owner::Module(module));
        let is_beside = sheet.state().iter().any(|place| place.configuration_key.is_none());
        let is_place = |folder: &&Folder| match folder.purpose {
            Purpose::Place(_) => folder.owner == owner,
            // One that names the folder of its configuration (DLV-9.6).
            Purpose::Configuration => is_beside && folder.path == layout.configuration(owner),
            _ => false,
        };
        self.folders.iter().filter(is_place).collect()
    }

    /// The folder `place` of the bundled provider, while it is on.
    pub fn provider_place(&self, place: ProviderPlace) -> Result<&Folder, Refusal> {
        let path = self.installation.layout().provider_place(place);
        self.folders
            .iter()
            .find(|folder| folder.path == path)
            .ok_or(Refusal::Unknown)
    }

    /// The folders of the state that a backup would copy, to know how much there is.
    pub fn measured(&self) -> Result<Vec<&Folder>, Refusal> {
        let mut folders = self.of_ornis()?.to_vec();
        folders.extend(self.secrets());
        for (module, sheet) in self.modules() {
            if sheet.backup() != BackupMethod::None {
                folders.extend(self.places(*module, sheet)?.into_iter().map(|(_, folder)| folder));
            }
        }
        if self.provider.is_some() {
            folders.push(self.provider_place(ProviderPlace::Current)?);
        }
        Ok(folders)
    }
}

/// The version of the bundled provider of `row`, in the table that the updater verified.
fn provider_of(kept: &Kept, row: &Version) -> Result<Version, Refusal> {
    let table = kept.table()?.ok_or(Refusal::Row)?;
    let table = Table::read(&table).map_err(|_| Refusal::Row)?;
    let provider = table.row(row).and_then(|row| row.set.bundled_provider.as_ref());
    let version = provider.and_then(|provider| Version::parse(provider.version.as_str()));
    version.ok_or(Refusal::Row)
}
