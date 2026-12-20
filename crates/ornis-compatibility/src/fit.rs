//! When the releases of a row fit together (CMP-2), from their release sheets.

use crate::finding::{CompatibilityCode, FitFinding, ModuleName};
use ornis_findings::{Deliverer, Module, Version};
use ornis_release_sheet::{Accept, ReleaseSheet, ReleaseVersion, VersionRange};

/// Whether a version is inside a range of DLV-5.7. A range compares full versions only, so a
/// version with a pre-release or a build is inside no range.
fn inside(range: &VersionRange, version: &Version) -> bool {
    ReleaseVersion::parse(version.as_str()).is_some_and(|version| range.matches(version))
}

/// The findings of one `accepts` entry of a release against the row's release of that module.
fn accept_findings(module: Module, accept: &Accept, other: &ReleaseSheet) -> Vec<FitFinding> {
    let finding = |code, contract| FitFinding {
        code,
        release: ModuleName(module),
        accepted: ModuleName(accept.module),
        contract,
    };
    let mut findings = Vec::new();
    if !inside(&accept.versions, other.version()) {
        findings.push(finding(CompatibilityCode::NotFitting, None));
    }
    for contract in &accept.contracts {
        let provided = other.provides().iter().find(|provided| provided.name == contract.name);
        match provided {
            None => findings.push(finding(CompatibilityCode::ContractAbsent, Some(contract.name.clone()))),
            Some(provided) if !inside(&contract.versions, &provided.version) => {
                findings.push(finding(CompatibilityCode::NotFitting, Some(contract.name.clone())));
            }
            Some(_) => {}
        }
    }
    findings
}

/// The findings of CMP-2 for the releases of a row, one sheet per module: for every release and
/// every entry of its `accepts`, `ORN_CMP_NOT_FITTING` when the row's release of that module, or
/// the version it provides of a listed contract, is outside the accepted range (CMP-2.1), and
/// `ORN_CMP_CONTRACT_ABSENT` when it does not provide a listed contract (CMP-2.3). An entry for a
/// module the row does not include is not checked (CMP-2.2). The findings are sorted; none means
/// the releases fit. A sheet of `ornis` itself is no release of a row (DLV-14.16) and is not
/// checked.
pub fn fit_findings(releases: &[&ReleaseSheet]) -> Vec<FitFinding> {
    let mut findings: Vec<FitFinding> = releases
        .iter()
        .filter_map(|release| match release.module() {
            Deliverer::Module(module) => Some((module, release)),
            Deliverer::Ornis => None,
        })
        .flat_map(|(module, release)| {
            release.accepts().iter().flat_map(move |accept| {
                releases
                    .iter()
                    .filter(|other| other.module() == Deliverer::Module(accept.module))
                    .flat_map(|other| accept_findings(module, accept, other))
                    .collect::<Vec<_>>()
            })
        })
        .collect();
    findings.sort();
    findings
}
