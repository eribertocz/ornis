//! An invented row whose Ceyx is a service with a certificate, as the one that is published will be: its page of a pause has its
//! name (NET-4.7).

use super::row::{releases, signer};
use ornis_compatibility::Project;
use ornis_findings::Module;
use ornis_test_fixtures::{Release, ReleaseFiles};
use serde_json::{Value, json};

/// The releases of the invented row, with that service in the place of the tool.
pub fn files_with_ceyx() -> Vec<ReleaseFiles> {
    let service = include_str!("../../../../spec/contracts/examples/release-sheet-1/service-1-1.json");
    let service: Value = serde_json::from_str(service).expect("JSON");
    let ceyx = Project::Module(Module::Ceyx);
    let mut bindings = service["configuration"]["bindings"].clone();
    bindings["peers"] = json!({});
    bindings["peer_places"] = json!([]);
    let release = Release::service()
        .with_module("ceyx")
        .with_sheet_value("/configuration/bindings", bindings)
        .with_sheet_value("/commands/start", json!(["serve"]))
        .with_sheet_value("/accepts", json!([]))
        .with_sheet_value("/provides", json!([]))
        .signed_by(signer(ceyx));
    let releases = releases().into_iter().map(|(project, invented)| {
        let release = if project == ceyx { &release } else { &invented };
        release.build().expect("built")
    });
    releases.collect()
}
