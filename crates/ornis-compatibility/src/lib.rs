//! The platform compatibility table of Ornis (`spec/platform/compatibility-table.md`): the typed
//! table read from `compatibility/table.json` and validated against its schema, the fit of the
//! releases of a row from their sheets (CMP-2), the modules a row must include (CMP-1.3), the kind
//! of version a new row needs (CMP-1.4), the signing identities of the modules (CMP-6) and the
//! two published files of the table (CMP-7.1). It reads only what each module published (PRI-1).
#![forbid(unsafe_code)]

mod change;
mod client;
mod completeness;
mod error;
mod finding;
mod fit;
mod identity;
mod precedence;
mod publication;
mod published;
mod reader;
mod row;
mod table;

pub use change::{OrnisChange, UnclassifiedChange, VersionKind, version_kind};
pub use client::{ClientAddresses, ClientPath, ClientScope};
pub use completeness::{REQUIRED_MODULES, row_findings};
pub use error::TableError;
pub use finding::{CompatibilityCode, FitFinding, ModuleName, RowFinding};
pub use fit::fit_findings;
pub use identity::{IDENTITIES, Identity, OWNER_IDENTIFIER, Project, identity};
pub use publication::{Publication, publish, table_json, table_page};
pub use published::{PublishedFinding, published_findings};
pub use row::{BundledProvider, CommitId, ContractVersion, PlatformSet, ProviderFile, Row, Status, Text};
pub use table::{SourceTable, Table};
