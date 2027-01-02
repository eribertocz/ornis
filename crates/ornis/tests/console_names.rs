//! The assistant of names on the console (NET-2.6): where it exists, what it says, what it keeps, and who may ask it.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/console.rs"]
mod support;

use ornis::network::{NAMES_FILE, names_line};
use ornis_access::Assignment;
use ornis_console::Answer;
use ornis_durable::{Disk, FileName};
use ornis_names::{Interface, InterfaceKind};
use ornis_notices::Cause;
use serde_json::{Value, json};
use std::net::Ipv4Addr;
use std::time::Duration;
use support::configured::{open_to_others, with_domain};
use support::restores::World;
use support::{Bench, Browser, body, set};

const OWN: Ipv4Addr = Ipv4Addr::new(192, 168, 1, 20);
const OTHER: Ipv4Addr = Ipv4Addr::new(192, 168, 1, 77);
const NAMES: &str = "/api/1/address/names";
const SHOWN: &str = "/api/1/address/names/shown";

/// The console of an installation that `prepare` configures, on a computer with the address `OWN`.
fn bench(test: &str, prepare: impl FnOnce(&World)) -> Bench {
    let world = World::new(test);
    world.add("lucia", Assignment::Reader);
    prepare(&world);
    let bench = Bench::of(world);
    has(&bench, Some(OWN));
    bench
}

/// The computer of `bench` has `address` from now on.
fn has(bench: &Bench, address: Option<Ipv4Addr>) {
    let adapter = |address: Ipv4Addr| Interface {
        name: "eth0".into(),
        index: 2,
        kind: InterfaceKind::Physical,
        addresses: vec![address.into()],
        way_out: Some(100),
    };
    bench.interfaces.set(address.map(adapter).into_iter().collect());
}

/// What the assistant kept.
fn kept(bench: &Bench) -> Option<Value> {
    let name = FileName::new(NAMES_FILE).expect("a name");
    let bytes = bench.world.rotating.computer.state.read(&name).expect("readable")?;
    Some(serde_json::from_slice(&bytes).expect("JSON"))
}

fn show(bench: &Bench, browser: &Browser, content: Value) -> Answer {
    bench.give(browser, ("PUT", SHOWN), Some(content))
}

/// Whether the first screen of `browser` has the notice of the address.
fn has_the_notice(bench: &Bench, browser: &Browser) -> bool {
    bench.settle();
    let home = bench.read(browser, "/api/1/installation");
    let notices = home["notices"].as_array().expect("notices").clone();
    let found = notices.iter().find(|one| one["text"] == "notice.names-address-changed");
    if let Some(found) = found {
        assert_eq!(
            (&found["place"], &found["severity"]),
            (&json!("names"), &json!("attention"))
        );
    }
    found.is_some()
}

/// Give the installation the certificate of a company.
fn with_company_certificate(world: &World) {
    with_domain(world);
    let file = FileName::new("ornis.toml").expect("a name");
    let content = world.configuration.read(&file).expect("read").expect("there");
    let text = String::from_utf8(content).expect("text");
    let changed = text.replace("kind = \"domain\"", "kind = \"company_certificate\"");
    assert_ne!(text, changed);
    world.configuration.write(&file, changed.as_bytes()).expect("written");
}

#[test]
fn net_2_6_the_assistant_gives_the_names_the_address_and_the_line_of_each_system() {
    let bench = bench("names-read", open_to_others);
    let eva = bench.enter("eva");
    let told = bench.read(&eva, NAMES);
    assert_eq!(
        (&told["address"], &told["last_arrival"]),
        (&json!("192.168.1.20"), &Value::Null)
    );
    assert_eq!(told["root"], "http://tejidos.local/root");
    let names: Vec<String> = serde_json::from_value(told["names"].clone()).expect("names");
    assert!(names.contains(&"tejidos.local".to_owned()) && names.contains(&"tejidos-admin.local".to_owned()));
    assert_eq!(told["lines"]["unix"], names_line::unix(&names, OWN));
    assert_eq!(told["lines"]["windows"], names_line::windows(&names, OWN));
    // Reading keeps nothing.
    assert_eq!(kept(&bench), None);
    has(&bench, None);
    let told = bench.read(&eva, NAMES);
    assert_eq!((&told["address"], &told["lines"]), (&Value::Null, &Value::Null));
}

#[test]
fn net_2_6_case_2n_a_device_arrives_while_the_assistant_is_open() {
    let bench = bench("names-arrival", open_to_others);
    let eva = bench.enter("eva");
    assert_eq!(bench.read(&eva, NAMES)["last_arrival"], Value::Null);
    bench.clock.advance(Duration::from_secs(5));
    bench.behind.names.as_ref().expect("an assistant").arrive();
    let told = bench.read(&eva, NAMES);
    assert_eq!(told["last_arrival"], told["clock"]["now"]);
}

#[test]
fn net_2_6_case_2n_the_assistant_is_absent_without_other_devices_and_without_the_local_authority() {
    type Prepare = fn(&World);
    let cases: [(&str, Prepare); 3] = [
        ("names-only-here", |_| ()),
        ("names-domain", |world| {
            open_to_others(world);
            with_domain(world);
        }),
        ("names-company-certificate", |world| {
            open_to_others(world);
            with_company_certificate(world);
        }),
    ];
    for (test, prepare) in cases {
        let bench = bench(test, prepare);
        let eva = bench.enter("eva");
        assert_eq!(bench.ask(&eva, NAMES).status, 404, "{test}");
        assert_eq!(
            show(&bench, &eva, json!({"address": "192.168.1.20"})).status,
            404,
            "{test}"
        );
        assert_eq!(kept(&bench), None, "{test}");
    }
}

#[test]
fn net_2_6_case_2o_a_page_of_steps_keeps_its_address_and_takes_the_notice_away() {
    let bench = bench("names-shown", open_to_others);
    bench.behind.pieces.look();
    let eva = bench.enter("eva");
    assert_eq!(show(&bench, &eva, json!({"address": "192.168.1.20"})).status, 204);
    assert_eq!(kept(&bench), Some(json!({"version": 1, "address": "192.168.1.20"})));
    has(&bench, Some(OTHER));
    bench.found(Cause::NamesAddressChanged {
        address: OTHER.to_string(),
    });
    assert!(has_the_notice(&bench, &eva));
    // A page that is still of the address before keeps nothing.
    assert_eq!(show(&bench, &eva, json!({"address": "192.168.1.20"})).status, 400);
    assert!(has_the_notice(&bench, &eva));
    assert_eq!(show(&bench, &eva, json!({"address": "192.168.1.77"})).status, 204);
    assert!(!has_the_notice(&bench, &eva));
    assert_eq!(kept(&bench), Some(json!({"version": 1, "address": "192.168.1.77"})));
}

#[test]
fn adm_1_4_only_an_administrator_with_its_session_asks_the_assistant() {
    let bench = bench("names-permission", open_to_others);
    let (eva, lucia) = (bench.enter("eva"), bench.enter("lucia"));
    let content = || json!({"address": "192.168.1.20"});
    for path in [NAMES, SHOWN] {
        assert_eq!(
            bench.ask(&Browser::default(), path).status,
            if path == NAMES { 401 } else { 404 },
            "{path}"
        );
    }
    assert_eq!(bench.ask(&lucia, NAMES).status, 403);
    assert_eq!(show(&bench, &lucia, content()).status, 403);
    assert_eq!(show(&bench, &Browser::default(), content()).status, 401);
    let attacks = [
        ("origin", "https://tejidos.local"),
        ("host", "tejidos.local"),
        ("ornis-session", "another"),
    ];
    for (header, value) in attacks {
        let mut asked = eva.asks("PUT", SHOWN);
        set(&mut asked, "content-type", "application/json");
        asked.body = content().to_string().into_bytes();
        set(&mut asked, header, value);
        let refused = bench.console.answer(&asked);
        assert_eq!(
            (refused.status, &body(&refused)["code"]),
            (403, &json!("ORN_ADM_ORIGIN_REFUSED")),
            "{header}"
        );
    }
    assert_eq!(kept(&bench), None);
}

#[test]
fn net_2_6_4_what_is_no_address_of_this_computer_is_refused() {
    let bench = bench("names-refused", open_to_others);
    let eva = bench.enter("eva");
    for content in [
        json!({}),
        json!({"address": null}),
        json!({"address": "192.168.1.20 evil.example"}),
        json!({"address": "::1"}),
        json!({"address": "127.0.0.1"}),
        json!({"address": "8.8.8.8"}),
        json!({"address": "192.168.1.20", "more": 1}),
        json!(["192.168.1.20"]),
    ] {
        assert_eq!(show(&bench, &eva, content.clone()).status, 400, "{content}");
    }
    assert_eq!(kept(&bench), None);
}
