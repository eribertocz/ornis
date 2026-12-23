//! The release sheet of the delivery contract C6 (DLV-5): read as UTF-8 without a byte order
//! mark, validated against the schema of its major version embedded from
//! `spec/contracts/schemas/`, checked for the rules the schema cannot express, and returned as a
//! typed sheet. A sheet that declares a C6 version this crate does not know is only
//! `ORN_DLV_CONTRACT_UNKNOWN` (DLV-14.3).
#![forbid(unsafe_code)]

mod configuration;
mod de;
mod finding;
mod model;
mod parts;
mod range;
mod reader;
mod rules;
mod schema;
mod text;
mod versions;

pub use configuration::{
    Bindings, Configuration, ConfigurationFormat, GeneratedSecret, IssuerKeys, Peer, PeerPlace, RoleMapping,
    SecretReference, TlsReload,
};
pub use finding::{SheetFinding, SheetRule};
pub use model::{DeliveryKind, ReleaseSheet};
pub use parts::{
    Accept, Argument, Arguments, BackupMethod, BackupWhile, ChangeKind, Commands, ConfigurationChange, ContractRange,
    Downgrade, ExitCode, FileEntry, FileRole, Identity, ImageDetails, Migration, PlaceKind, Placeholder, Program,
    ProgramRole, Provided, Resources, Source, StatePlace, StateRole, Upgrade,
};
pub use range::{Comparator, Operator, ReleaseVersion, VersionRange};
pub use reader::{SchemaError, SheetReader, schema_for};
pub use text::{
    AdvisoryId, ArchivePath, CommitId, ConfigurationKey, ContractName, ExitMeaning, FileName, ImageDigest, ImageUser,
    ProgramPath, RepositoryUrl, RoleName, StateName, Tag, Url, WorkflowPath,
};
