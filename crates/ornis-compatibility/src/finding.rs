//! The findings of the table (`spec/platform/compatibility-table.md`, "Codes").

use ornis_findings::Module;
use ornis_release_sheet::ContractName;

/// A finding code of the compatibility table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CompatibilityCode {
    /// A release is outside another's accepted range (CMP-2.1).
    NotFitting,
    /// An accepted contract is not provided (CMP-2.3).
    ContractAbsent,
    /// A row lacks Mergus, Accipiter or Ceyx (CMP-1.3).
    RowIncomplete,
}

impl CompatibilityCode {
    /// The code of the registry, for example `ORN_CMP_NOT_FITTING`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NotFitting => "ORN_CMP_NOT_FITTING",
            Self::ContractAbsent => "ORN_CMP_CONTRACT_ABSENT",
            Self::RowIncomplete => "ORN_CMP_ROW_INCOMPLETE",
        }
    }
}

/// Two releases of a row that do not fit (CMP-2): the release whose `accepts` entry fails, the
/// module it accepts and, when a contract fails, that contract.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FitFinding {
    /// `ORN_CMP_NOT_FITTING` or `ORN_CMP_CONTRACT_ABSENT`.
    pub code: CompatibilityCode,
    /// The module whose release has the `accepts` entry.
    pub release: ModuleName,
    /// The module the entry accepts.
    pub accepted: ModuleName,
    /// The contract that fails, when one does.
    pub contract: Option<ContractName>,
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
