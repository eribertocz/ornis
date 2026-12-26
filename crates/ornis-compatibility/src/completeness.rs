//! The modules every row the installer offers includes (CMP-1.3).

use crate::finding::{CompatibilityCode, ModuleName, RowFinding};
use crate::row::PlatformSet;
use ornis_findings::Module;

/// The modules every offered row includes: Mergus, Menura, without which Mergus does not publish data for Accipiter,
/// Accipiter and Ceyx.
pub const REQUIRED_MODULES: [Module; 4] = [Module::Mergus, Module::Menura, Module::Accipiter, Module::Ceyx];

/// `ORN_CMP_ROW_INCOMPLETE` for each of [`REQUIRED_MODULES`] that the platform set lacks (CMP-1.3), in byte order of the names.
pub fn row_findings(set: &PlatformSet) -> Vec<RowFinding> {
    let mut findings: Vec<RowFinding> = REQUIRED_MODULES
        .into_iter()
        .filter(|module| set.release(*module).is_none())
        .map(|module| RowFinding {
            code: CompatibilityCode::RowIncomplete,
            missing: ModuleName(module),
        })
        .collect();
    findings.sort();
    findings
}
