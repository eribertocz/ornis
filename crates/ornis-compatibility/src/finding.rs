//! The findings of the table (`spec/platform/compatibility-table.md`, "Codes").

use ornis_findings::Module;
use ornis_release_sheet::{ContractName, StateName};

/// A finding code of the compatibility table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CompatibilityCode {
    /// A release is outside another's accepted range (CMP-2.1).
    NotFitting,
    /// An accepted contract is not provided (CMP-2.3).
    ContractAbsent,
    /// A place read by another module is not in the sheet of its owner (CMP-2.4).
    PlaceAbsent,
    /// A row lacks Mergus, Menura, Accipiter or Ceyx (CMP-1.3).
    RowIncomplete,
}

impl CompatibilityCode {
    /// The code of the registry, for example `ORN_CMP_NOT_FITTING`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NotFitting => "ORN_CMP_NOT_FITTING",
            Self::ContractAbsent => "ORN_CMP_CONTRACT_ABSENT",
            Self::PlaceAbsent => "ORN_CMP_PLACE_ABSENT",
            Self::RowIncomplete => "ORN_CMP_ROW_INCOMPLETE",
        }
    }
}

/// Two releases of a row that do not fit (CMP-2): the release that needs something of another
/// module, that module and, when a contract or a place fails, which one.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FitFinding {
    /// `ORN_CMP_NOT_FITTING`, `ORN_CMP_CONTRACT_ABSENT` or `ORN_CMP_PLACE_ABSENT`.
    pub code: CompatibilityCode,
    /// The module whose release has the `accepts` or the `peer_places` entry.
    pub release: ModuleName,
    /// The module the entry names.
    pub accepted: ModuleName,
    /// The contract that fails, when one does.
    pub contract: Option<ContractName>,
    /// The place that fails, when one does.
    pub place: Option<StateName>,
}

/// A module, ordered by its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ModuleName(pub Module);

impl PartialOrd for ModuleName {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ModuleName {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.as_str().cmp(other.0.as_str())
    }
}

/// A row that lacks one of the modules every offered row includes (CMP-1.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RowFinding {
    /// `ORN_CMP_ROW_INCOMPLETE`.
    pub code: CompatibilityCode,
    /// The module the row lacks.
    pub missing: ModuleName,
}
