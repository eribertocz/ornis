//! The bill of materials of each archive of a release (DLV-4.5): a CycloneDX document in JSON,
//! specification version 1.5 or later, that describes the programs of the archive and every
//! component compiled or embedded into them, each with its name, its version and its licence
//! as an SPDX expression. SPDX expressions are parsed, never matched as text.
#![forbid(unsafe_code)]

mod check;
mod missing;
mod reader;

pub use check::bill_findings;
pub use missing::missing_bill_findings;
pub use reader::{BillError, read_bill};
