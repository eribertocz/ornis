//! The parts of the typed sheet (the "Fields" table of `spec/delivery/release-sheet.md`).

use crate::de;
use crate::range::VersionRange;
use crate::text::{
    CommitId, ConfigurationKey, ContractName, ExitMeaning, FileName, ImageDigest, ImageUser, ProgramPath,
    RepositoryUrl, StateName, Tag, WorkflowPath,
};
use ornis_findings::{Module, Version};
use ornis_release_files::{Platform, ProgramName, Sha256};
use serde::Deserialize;
use std::num::NonZeroU64;

/// `source`: where the release was built and signed (DLV-4.2, DLV-4.3).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Source {
    /// `https://github.com/<owner>/<module>`.
    pub repository: RepositoryUrl,
    /// `v<version>`.
    pub tag: Tag,
    /// The commit of the tag.
    pub commit: CommitId,
    /// The path of the workflow that signs.
    pub release_workflow: WorkflowPath,
}

/// What a listed file is; an image carries what only an image has (DLV-2.5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileRole {
    /// An archive.
    Archive,
    /// A bill of materials.
    BillOfMaterials,
    /// An OCI image.
    Image(ImageDetails),
}

/// `files[].image_digest`, `.program_path` and `.user` of an image.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageDetails {
    /// The digest of the image manifest.
    pub digest: ImageDigest,
    /// Where the main program is inside the image.
    pub program_path: ProgramPath,
    /// The user the image runs as.
    pub user: ImageUser,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum RawRole {
    Archive,
    BillOfMaterials,
    Image,
}

#[derive(Deserialize)]
struct RawFileEntry {
    name: FileName,
    role: RawRole,
    #[serde(deserialize_with = "de::platform")]
    platform: Platform,
    #[serde(deserialize_with = "de::sha256")]
    sha256: Sha256,
    size: NonZeroU64,
    image_digest: Option<ImageDigest>,
    program_path: Option<ProgramPath>,
    user: Option<ImageUser>,
}

/// One entry of `files[]` (DLV-5.4).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "RawFileEntry")]
pub struct FileEntry {
    /// The file name.
    pub name: FileName,
    /// What the file is.
    pub role: FileRole,
    /// The platform of the file.
    pub platform: Platform,
    /// Its SHA-256.
    pub sha256: Sha256,
    /// Its size in bytes.
    pub size: NonZeroU64,
}

impl TryFrom<RawFileEntry> for FileEntry {
    type Error = &'static str;

    fn try_from(raw: RawFileEntry) -> Result<Self, Self::Error> {
        let role = match (raw.role, raw.image_digest, raw.program_path, raw.user) {
            (RawRole::Archive, None, None, None) => FileRole::Archive,
            (RawRole::BillOfMaterials, None, None, None) => FileRole::BillOfMaterials,
            (RawRole::Image, Some(digest), Some(program_path), Some(user)) => FileRole::Image(ImageDetails {
                digest,
                program_path,
                user,
            }),
            _ => return Err("image members on a file that is not an image, or missing on an image"),
        };
        Ok(Self {
            name: raw.name,
            role,
            platform: raw.platform,
            sha256: raw.sha256,
            size: raw.size,
        })
    }
}

/// `programs[].role` (DLV-5.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProgramRole {
    /// The one program `ornis` runs.
    Main,
    /// Started by the main program.
    Helper,
    /// A local MCP server.
    Mcp,
}

/// One entry of `programs[]` (DLV-3.6, DLV-5.5).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Program {
    /// The program name, without `.exe`.
    #[serde(deserialize_with = "de::program_name")]
    pub name: ProgramName,
    /// Its role.
    pub role: ProgramRole,
}

/// A placeholder of a command (DLV-5.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Placeholder {
    /// `{configuration}`: the path of the configuration file.
    Configuration,
    /// `{destination}`: a directory to back up to.
    Destination,
    /// `{source}`: a directory to restore or verify from.
    Source,
}

impl Placeholder {
    /// Every placeholder with its text.
    pub const ALL: [(Self, &'static str); 3] = [
        (Self::Configuration, "{configuration}"),
        (Self::Destination, "{destination}"),
        (Self::Source, "{source}"),
    ];

    /// The placeholder this whole argument is, if it is one.
    pub fn of_argument(text: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find_map(|(placeholder, written)| (written == text).then_some(placeholder))
    }
}

/// One argument of a command: a text passed as it is, or a placeholder (DLV-5.6).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(try_from = "String")]
pub enum Argument {
    /// A text without `{` or `}`.
    Text(String),
    /// A whole-argument placeholder.
    Placeholder(Placeholder),
}

impl TryFrom<String> for Argument {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        if let Some(placeholder) = Placeholder::of_argument(&text) {
            Ok(Self::Placeholder(placeholder))
        } else if text.contains(['{', '}']) {
            Err("a placeholder that is not a whole argument")
        } else {
            Ok(Self::Text(text))
        }
    }
}

/// A command: the arguments passed to the main program, without the program (DLV-5.6).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(transparent)]
pub struct Arguments(pub Vec<Argument>);

/// `commands` (DLV-5.6, and the rule of each command).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Commands {
    /// Starts the service in the foreground (DLV-7.1).
    pub start: Option<Arguments>,
    /// Checks the configuration without starting (DLV-6.5).
    pub check_configuration: Option<Arguments>,
    /// Prints the version and ends (DLV-7.7).
    pub version: Arguments,
    /// Backs up to `{destination}` (DLV-10.2).
    pub backup: Option<Arguments>,
    /// Restores from `{source}` (DLV-10.2).
    pub restore: Option<Arguments>,
    /// Migrates the state of an earlier version (DLV-11.2).
    pub migrate: Option<Arguments>,
    /// A long-running mode of a tool (DLV-1.7).
    pub serve: Option<Arguments>,
    /// Ends with 0 when `/readyz` answers 200 (DLV-8.4).
    pub probe: Option<Arguments>,
    /// Checks a backup at `{source}` (DLV-10.6).
    pub verify_backup: Option<Arguments>,
}

/// One entry of `exit_codes[]` (DLV-7.6).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct ExitCode {
    /// The exit code.
    pub code: u8,
    /// What it means.
    pub meaning: ExitMeaning,
}

/// A kind of place a state key accepts (DLV-9.1, DLV-9.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaceKind {
    /// A directory.
    Directory,
    /// An object store.
    ObjectStore,
}

/// `state[].role` (DLV-9.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StateRole {
    /// Losing it loses something.
    Durable,
    /// It can be rebuilt.
    Cache,
    /// It is only needed while running.
    Temporary,
}

/// One entry of `state[]` (DLV-9.1, DLV-9.6).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct StatePlace {
    /// A name unique in the sheet.
    pub name: StateName,
    /// The kinds of place the key accepts.
    pub places: Vec<PlaceKind>,
    /// Whether losing it loses something.
    pub role: StateRole,
    /// The key that sets the place; `None` for the directory that holds `{configuration}`.
    pub configuration_key: Option<ConfigurationKey>,
}

/// `backup.method` (DLV-10.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackupMethod {
    /// No durable state to back up.
    None,
    /// `commands.backup` and `commands.restore`.
    Commands,
    /// A copy of the stopped state.
    StoppedCopy,
}

/// `backup.while` (DLV-10.8, from C6 1.1): the state of the service in which `commands.backup`
/// works.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackupWhile {
    /// Only while the service runs.
    Running,
    /// Only while it is stopped; also when the sheet does not say.
    #[default]
    Stopped,
    /// In both.
    Both,
}

/// `upgrade.migration` (DLV-11.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Migration {
    /// Nothing to migrate.
    None,
    /// The program migrates on start.
    Automatic,
    /// `commands.migrate`.
    Command,
}

/// `upgrade.downgrade` (DLV-11.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Downgrade {
    /// The previous version reads the state this one writes.
    Supported,
    /// Going back means restoring a backup.
    RestoreOnly,
}

/// `upgrade.configuration_changes[].change` (DLV-11.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    /// The key has a new name.
    Renamed,
    /// The key is gone.
    Removed,
}

/// One entry of `upgrade.configuration_changes[]` (DLV-11.4).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct ConfigurationChange {
    /// The key of the previous minor version.
    pub key: ConfigurationKey,
    /// What happened to it.
    pub change: ChangeKind,
    /// Its replacement, if any.
    pub replacement: Option<ConfigurationKey>,
}

/// `upgrade` (DLV-11).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Upgrade {
    /// The earlier versions whose state this release reads.
    #[serde(deserialize_with = "de::range")]
    pub reads_state_from: VersionRange,
    /// How that state is migrated.
    pub migration: Migration,
    /// Whether the previous version reads the state this one writes.
    pub downgrade: Downgrade,
    /// Every key renamed or removed.
    pub configuration_changes: Vec<ConfigurationChange>,
}

/// A contract of another module and the range of its versions (DLV-5.8).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct ContractRange {
    /// The contract, by its own name.
    pub name: ContractName,
    /// Its versions this release reads.
    #[serde(deserialize_with = "de::range")]
    pub versions: VersionRange,
}

/// One entry of `accepts[]`: another module this release talks to (DLV-5.8).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Accept {
    /// The other module.
    #[serde(deserialize_with = "de::module")]
    pub module: Module,
    /// Its versions this release works with.
    #[serde(deserialize_with = "de::range")]
    pub versions: VersionRange,
    /// The contracts of that module this release reads.
    pub contracts: Vec<ContractRange>,
}

/// One entry of `provides[]`: a contract this release publishes (DLV-5.8).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Provided {
    /// The contract, by its own name.
    pub name: ContractName,
    /// Its version.
    #[serde(deserialize_with = "de::version")]
    pub version: Version,
}

/// `resources`: the minimum for the smallest installation (DLV-5.9).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct Resources {
    /// Minimum memory, in MiB.
    pub memory_mib: NonZeroU64,
    /// Minimum free disk, state included, in MiB.
    pub disk_mib: NonZeroU64,
}

/// `identity` (DLV-12.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct Identity {
    /// Whether the module accepts more than one issuer.
    pub several_issuers: bool,
}
