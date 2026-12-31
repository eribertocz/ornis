//! What the updater does for a pause (PRC-3.1, NET-4.7): the certificate that the page reads, and the address that the icon
//! opens, in a computer in memory.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_findings::Module;
use ornis_module::{Owner, ServiceName};
use ornis_release_files::Platform;
use ornis_release_sheet::SheetReader;
use ornis_services::SystemFault;
use serde_json::{Value, json};
use support::ceyx::files_with_ceyx;
use support::network::{address, authority};
use support::staging::{self, Staged};
use support::{FixedSource, World, table, task};

const ROOT_AND_PORTS: [u16; 3] = [80, 443, 7443];
const CEYX: Owner = Owner::Module(Module::Ceyx);

/// A row where the invented service has the name of Ceyx.
fn with_ceyx() -> FixedSource {
    let mut source = FixedSource::new();
    let row = source.0.as_mut().expect("a row");
    let mut parts = row.files.parts.iter_mut();
    let of_accipiter = Owner::Module(Module::Accipiter);
    let part = parts.find(|part| part.owner == of_accipiter).expect("a service");
    let sheet = String::from_utf8(part.sheet_bytes.clone()).expect("text");
    let mut sheet: Value = serde_json::from_str(&sheet.replace("accipiter", "ceyx")).expect("JSON");
    sheet["configuration"]["bindings"]["peers"] = json!({});
    part.sheet_bytes = serde_json::to_vec(&sheet).expect("JSON");
    let reader = SheetReader::new().expect("a schema");
    (part.owner, part.sheet) = (CEYX, reader.read(&part.sheet_bytes).expect("a valid sheet"));
    source
}

fn installed(test: &str) -> World {
    let world = World::new(test);
    world.updater().install(task(), &with_ceyx()).expect("installed");
    world
}

fn prepare() -> Value {
    address(Some(authority().root.pem()), &ROOT_AND_PORTS)
}

fn console(world: &World) -> Option<String> {
    world.rows.console()
}

#[test]
fn net_4_7_the_row_that_the_tests_with_real_services_install_has_the_page() {
    let (files, world) = (files_with_ceyx(), World::new("row-with-ceyx"));
    let staged = Staged::new("row-with-ceyx", &files, &table(&files, |_| {}));
    let source = staging::source(&staged, Platform::LinuxX64);
    world.updater().install(task(), &source).expect("installed");
    let page = ServiceName::pause_page();
    let services = world.manager.installed();
    assert!(services.iter().any(|service| service.name == page));
    // What those tests ask for next, here with its whole answer.
    assert_eq!(world.ask(&prepare())["outcome"], "done");
    let leaf = json!({ "kind": "leaf", "again": false });
    let generated = json!({ "kind": "generated", "key": "keys.sessions" });
    // The installation made the generated one already, and a module may protect its data with it.
    for (secret, outcome) in [(&leaf, "done"), (&generated, "refused")] {
        let answer = world.ask(&json!({ "kind": "write-secret", "module": "ceyx", "secret": secret }));
        assert_eq!(answer["outcome"], outcome, "{answer}");
    }
}

#[test]
fn net_4_7_the_page_reads_the_certificate_of_ceyx_and_no_other_secret() {
    let world = installed("page-certificate");
    assert_eq!(world.ask(&prepare())["outcome"], "done");
    assert!(world.ground.opened().is_empty());
    let leaf = json!({ "kind": "write-secret", "module": "ceyx", "secret": { "kind": "leaf", "again": false } });
    let secrets = world.layout().secrets(CEYX);
    let expected = ["server.tls.certificate", "server.tls.key"];
    let expected = expected.map(|name| (secrets.join(name), ServiceName::pause_page()));
    // Asked again it changes nothing, and it is so also after somebody wrote the files again.
    for _ in 0..2 {
        assert_eq!(world.ask(&leaf)["outcome"], "done");
        assert!(world.ground.opened().into_iter().eq(expected.clone()));
    }
    assert!(world.ground.secrets().len() > expected.len(), "Ceyx has others");
    let console = json!({ "kind": "write-secret", "module": "ornis", "secret": { "kind": "leaf", "again": false } });
    assert_eq!(world.ask(&console)["outcome"], "done");
    assert_eq!(world.ground.opened().len(), expected.len());
}

#[test]
fn prc_3_1_everybody_reads_the_host_of_the_console_and_ornis_does_not_choose_it() {
    let world = installed("console");
    assert_eq!(console(&world), None);
    assert_eq!(world.ask(&prepare())["outcome"], "done");
    assert_eq!(console(&world).as_deref(), Some("office-admin.local"));
    // With a local authority there is no other address.
    let mut hostile = prepare();
    hostile["address"] = json!("example.com");
    let answer = world.ask(&hostile);
    assert_eq!(
        (&answer["outcome"], &answer["reason"]),
        (&json!("refused"), &json!("unknown"))
    );
    let mut own = address(None, &ROOT_AND_PORTS);
    for wrong in [
        "",
        "example",
        "a b.example.com",
        "x.example.com/../",
        "EXAMPLE.com",
        "127.0.0.1",
    ] {
        own["address"] = json!(wrong);
        assert_eq!(world.ask(&own)["outcome"], "refused", "{wrong}");
    }
    assert_eq!(console(&world).expect("it stays"), "office-admin.local");
    own["address"] = json!("ornis.example.com");
    assert_eq!(world.ask(&own)["outcome"], "done");
    assert_eq!(console(&world).expect("another"), "admin.ornis.example.com");
    assert_eq!(world.ask(&address(None, &[]))["outcome"], "done");
    assert_eq!(console(&world), None);
}

#[test]
fn prc_3_1_a_failure_or_a_cut_of_the_address_is_finished_by_the_same_request() {
    for fault in [SystemFault::Fail, SystemFault::CutBefore, SystemFault::CutAfter] {
        for call in 0.. {
            let world = installed(&format!("console-{fault:?}-{call}"));
            world.power.fault_at(call, fault);
            let is_done = world.ask(&prepare())["outcome"] == "done";
            world.power.start_again();
            if is_done {
                assert!(call > 5);
                break;
            }
            assert_eq!(world.ask(&prepare())["outcome"], "done", "{fault:?} {call}");
            assert_eq!(console(&world).expect("an address"), "office-admin.local");
        }
    }
}
