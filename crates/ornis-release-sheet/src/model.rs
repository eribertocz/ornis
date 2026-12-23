//! The typed release sheet (DLV-5).

use crate::configuration::Configuration;
use crate::de;
use crate::parts::{
    Accept, BackupMethod, BackupWhile, Commands, ExitCode, FileEntry, Identity, Program, ProgramRole, Provided,
    Resources, Source, StatePlace, Upgrade,
};
use crate::text::{AdvisoryId, Url};
use ornis_findings::{Deliverer, DeliveryContract, Version};
use ornis_release_files::Platform;
use serde::Deserialize;
use std::num::NonZeroU16;

/// `kind`: how the module is delivered (DLV-1.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeliveryKind {
    /// Runs without stopping and answers requests.
    Service,
    /// Runs, does its work and ends.
    Tool,
}

#[derive(Deserialize)]
struct RawBackup {
    method: BackupMethod,
    #[serde(default, rename = "while")]
    works_while: BackupWhile,
}

/// The sheet as the schema describes it, before it becomes a [`ReleaseSheet`].
#[derive(Deserialize)]
pub(crate) struct RawSheet {
    #[serde(deserialize_with = "de::deliverer")]
    module: Deliverer,
    #[serde(deserialize_with = "de::version")]
    version: Version,
    kind: DeliveryKind,
    source: Source,
    #[serde(deserialize_with = "de::platforms")]
    platforms: Vec<Platform>,
    files: Vec<FileEntry>,
    programs: Vec<Program>,
    commands: Commands,
    configuration: Option<Configuration>,
    stop_seconds: Option<NonZeroU16>,
    exit_codes: Vec<ExitCode>,
    state: Vec<StatePlace>,
    backup: RawBackup,
    upgrade: Upgrade,
    accepts: Vec<Accept>,
    provides: Vec<Provided>,
    resources: Resources,
    identity: Option<Identity>,
    advisories: Url,
    fixes_advisories: Vec<AdvisoryId>,
}

/// A release sheet that is valid against the schema of its C6 version and meets every rule of
/// DLV-5 that needs only the sheet. Only [`crate::SheetReader`] makes one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseSheet {
    delivery_contract: DeliveryContract,
    raw: Sheet,
}

/// The members of the sheet, kept apart from the C6 version that validated them.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Sheet {
    module: Deliverer,
    version: Version,
    kind: DeliveryKind,
    source: Source,
    platforms: Vec<Platform>,
    files: Vec<FileEntry>,
    programs: Vec<Program>,
    commands: Commands,
    configuration: Option<Configuration>,
    stop_seconds: Option<NonZeroU16>,
    exit_codes: Vec<ExitCode>,
    state: Vec<StatePlace>,
    backup: BackupMethod,
    backup_while: BackupWhile,
    upgrade: Upgrade,
    accepts: Vec<Accept>,
    provides: Vec<Provided>,
    resources: Resources,
    identity: Option<Identity>,
    advisories: Url,
    fixes_advisories: Vec<AdvisoryId>,
}

impl ReleaseSheet {
    pub(crate) fn new(delivery_contract: DeliveryContract, raw: RawSheet) -> Self {
        let raw = Sheet {
            module: raw.module,
            version: raw.version,
            kind: raw.kind,
            source: raw.source,
            platforms: raw.platforms,
            files: raw.files,
            programs: raw.programs,
            commands: raw.commands,
            configuration: raw.configuration,
            stop_seconds: raw.stop_seconds,
            exit_codes: raw.exit_codes,
            state: raw.state,
            backup: raw.backup.method,
            backup_while: raw.backup.works_while,
            upgrade: raw.upgrade,
            accepts: raw.accepts,
            provides: raw.provides,
            resources: raw.resources,
            identity: raw.identity,
            advisories: raw.advisories,
            fixes_advisories: raw.fixes_advisories,
        };
        Self { delivery_contract, raw }
    }

    /// `delivery_contract`: the C6 version the release meets (DLV-1.5).
    pub fn delivery_contract(&self) -> DeliveryContract {
        self.delivery_contract
    }

    /// `module` (CNV-3.3): a module, or `ornis` for its own release (DLV-14.16).
    pub fn module(&self) -> Deliverer {
        self.raw.module
    }

    /// `version`, without `v` (DLV-3.1).
    pub fn version(&self) -> &Version {
        &self.raw.version
    }

    /// `kind` (DLV-1.7).
    pub fn kind(&self) -> DeliveryKind {
        self.raw.kind
    }

    /// `source` (DLV-4.2, DLV-4.3).
    pub fn source(&self) -> &Source {
        &self.raw.source
    }

    /// `platforms`: the platforms with an archive (DLV-2.1).
    pub fn platforms(&self) -> &[Platform] {
        &self.raw.platforms
    }

    /// `files[]` (DLV-5.4).
    pub fn files(&self) -> &[FileEntry] {
        &self.raw.files
    }

    /// `programs[]` (DLV-5.5).
    pub fn programs(&self) -> &[Program] {
        &self.raw.programs
    }

    /// The one program with the role `main` (DLV-5.5).
    pub fn main_program(&self) -> Option<&Program> {
        self.raw
            .programs
            .iter()
            .find(|program| program.role == ProgramRole::Main)
    }

    /// `commands` (DLV-5.6).
    pub fn commands(&self) -> &Commands {
        &self.raw.commands
    }

    /// `configuration`, `None` when the module has no configuration file (DLV-6).
    pub fn configuration(&self) -> Option<&Configuration> {
        self.raw.configuration.as_ref()
    }

    /// `stop_seconds`, 1 to 300 (DLV-7.3).
    pub fn stop_seconds(&self) -> Option<NonZeroU16> {
        self.raw.stop_seconds
    }

    /// `exit_codes[]` (DLV-7.6).
    pub fn exit_codes(&self) -> &[ExitCode] {
        &self.raw.exit_codes
    }

    /// `state[]` (DLV-9.1).
    pub fn state(&self) -> &[StatePlace] {
        &self.raw.state
    }

    /// `backup.method` (DLV-10.1).
    pub fn backup(&self) -> BackupMethod {
        self.raw.backup
    }

    /// `backup.while`: the state of the service in which `commands.backup` works; `None` when the
    /// method is not `commands` (DLV-10.8).
    pub fn backup_while(&self) -> Option<BackupWhile> {
        (self.raw.backup == BackupMethod::Commands).then_some(self.raw.backup_while)
    }

    /// `upgrade` (DLV-11).
    pub fn upgrade(&self) -> &Upgrade {
        &self.raw.upgrade
    }

    /// `accepts[]` (DLV-5.8).
    pub fn accepts(&self) -> &[Accept] {
        &self.raw.accepts
    }

    /// `provides[]` (DLV-5.8).
    pub fn provides(&self) -> &[Provided] {
        &self.raw.provides
    }

    /// `resources` (DLV-5.9).
    pub fn resources(&self) -> Resources {
        self.raw.resources
    }

    /// `identity`, `None` when the module serves no person (DLV-12).
    pub fn identity(&self) -> Option<Identity> {
        self.raw.identity
    }

    /// `advisories` (DLV-13.1).
    pub fn advisories(&self) -> &Url {
        &self.raw.advisories
    }

    /// `fixes_advisories[]` (DLV-13.3).
    pub fn fixes_advisories(&self) -> &[AdvisoryId] {
        &self.raw.fixes_advisories
    }
}
