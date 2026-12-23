//! When the releases of a row fit together (CMP-2), from their release sheets.

use crate::finding::{CompatibilityCode, FitFinding, ModuleName};
use ornis_findings::{Deliverer, Module, Version};
use ornis_release_sheet::{Accept, PeerPlace, ReleaseSheet, ReleaseVersion, StateName, StateRole, VersionRange};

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
        place: None,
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

/// Whether the sheet of the owner has a place of this name with the role `durable` (CMP-2.4).
fn keeps(owner: &ReleaseSheet, name: &StateName) -> bool {
    owner
        .state()
        .iter()
        .any(|place| place.name == *name && place.role == StateRole::Durable)
}

/// The places of other modules that a release reads (DLV-6.8).
fn peer_places(release: &ReleaseSheet) -> &[PeerPlace] {
    release
        .configuration()
        .map_or(&[], |configuration| &configuration.bindings.peer_places)
}

/// The findings of one release against the other releases of the row.
fn release_findings(module: Module, release: &ReleaseSheet, row: &[&ReleaseSheet]) -> Vec<FitFinding> {
    let of = |owner: Module| {
        row.iter()
            .filter(move |other| other.module() == Deliverer::Module(owner))
    };
    let accepts = release
        .accepts()
        .iter()
        .flat_map(|accept| of(accept.module).flat_map(|other| accept_findings(module, accept, other)));
    let places = peer_places(release).iter().flat_map(|read| {
        of(read.module)
            .filter(|owner| !keeps(owner, &read.place))
            .map(|_| FitFinding {
                code: CompatibilityCode::PlaceAbsent,
                release: ModuleName(module),
                accepted: ModuleName(read.module),
                contract: None,
                place: Some(read.place.clone()),
            })
    });
    accepts.chain(places).collect()
}

/// The findings of CMP-2 for the releases of a row, one sheet per module: for every release and
/// every entry of its `accepts`, `ORN_CMP_NOT_FITTING` when the row's release of that module, or
/// the version it provides of a listed contract, is outside the accepted range (CMP-2.1), and
/// `ORN_CMP_CONTRACT_ABSENT` when it does not provide a listed contract (CMP-2.3); for every entry
/// of its `peer_places`, `ORN_CMP_PLACE_ABSENT` when the row's release of that module has no
/// `durable` place of that name (CMP-2.4). An entry for a module the row does not include is not
/// checked (CMP-2.2, CMP-2.4). The findings are sorted; none means the releases fit. A sheet of
/// `ornis` itself is no release of a row (DLV-14.16) and is not checked.
pub fn fit_findings(releases: &[&ReleaseSheet]) -> Vec<FitFinding> {
    let mut findings: Vec<FitFinding> = releases
        .iter()
        .filter_map(|release| match release.module() {
            Deliverer::Module(module) => Some(release_findings(module, release, releases)),
            Deliverer::Ornis => None,
        })
        .flatten()
        .collect();
    findings.sort();
    findings
}
