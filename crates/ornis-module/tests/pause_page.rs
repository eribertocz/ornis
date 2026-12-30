//! The service of the page of a pause, from the sheet of an invented Ceyx (NET-4.7).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_findings::Module;
use ornis_module::{Installation, Layout, Owner, Role, Service, ServiceName, page_setting};
use ornis_release_sheet::{ReleaseSheet, SheetReader};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;

const SERVICE: &str = include_str!("../../../spec/contracts/examples/release-sheet-1/service-1-1.json");

/// `module` as an invented service that needs no other.
fn invented(module: &str) -> ReleaseSheet {
    let mut sheet: Value = serde_json::from_str(&SERVICE.replace("accipiter", module)).expect("JSON");
    sheet["configuration"]["bindings"]["peers"] = json!({});
    let reader = SheetReader::new().expect("a schema");
    let bytes = serde_json::to_vec(&sheet).expect("JSON");
    reader.read(&bytes).expect("a valid sheet")
}

/// The services of an installation of `module` alone.
fn services_of(module: &str) -> Vec<Service> {
    Installation::new(Layout::linux(Path::new("/")), vec![invented(module)], 8 << 30).services()
}

#[test]
fn net_4_7_the_page_of_a_pause_is_a_service_of_ceyx_that_reads_three_files_and_writes_none() {
    let services = services_of("ceyx");
    let page = services
        .iter()
        .find(|service| service.role == Role::PausePage)
        .expect("a page");
    assert_eq!(page.name.as_str(), "ornis-ceyx-pause-page");
    assert_eq!(
        (page.owner, &page.name),
        (Owner::Module(Module::Ceyx), &ServiceName::pause_page())
    );
    assert!(page.role.is_on_demand() && !page.role.is_a_helper() && page.hosted.held_as.is_none());
    let reads: Vec<_> = page
        .only_reads
        .iter()
        .map(|path| path.display().to_string().replace('\\', "/"))
        .collect();
    let secrets = "/var/lib/ornis/secrets/ceyx";
    let expected = [
        format!("{secrets}/server.tls.certificate"),
        format!("{secrets}/server.tls.key"),
        "/etc/ornis/ceyx/pause-page.json".to_owned(),
    ];
    assert_eq!(reads, expected);
    assert!(page.writes.is_empty() && page.groups.is_empty());
    // `ornis` gives neither the certificate nor any variable that is not of the page.
    let settings = page.hosted.settings.as_ref().expect("settings");
    let own: BTreeSet<&str> = settings.own.keys().map(String::as_str).collect();
    assert_eq!(own, BTreeSet::from([page_setting::CERTIFICATE, page_setting::KEY]));
    assert!(
        settings
            .names
            .iter()
            .all(|name| name.starts_with("ORNIS_PAUSE_") && !own.contains(name.as_str()))
    );
    // Without Ceyx nobody has its name.
    assert!(
        services_of("accipiter")
            .iter()
            .all(|service| service.role != Role::PausePage)
    );
}
