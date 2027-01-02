//! Operation 4, the leaves and the checks of phase 1 (PRC-5.2, PRC-5.7, NET-2.10, NET-5.1, NET-5.9, INS-5.1),
//! in a computer in memory: a hostile `ornis`, and a failure and a cut at every call.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_authority::{NewAuthority, SecretKey};
use ornis_firewall::Transport;
use ornis_module::Owner;
use ornis_names::{InstallationName, Service, ServiceName};
use ornis_ports::Holder;
use ornis_services::SystemFault;
use ornis_updater::{ADDRESS_FILE, NEEDED_BYTES, OldSystem, Refusal};
use serde_json::{Value, json};
use support::network::{HOSTS, NOW, address, authority, new_authority};
use support::{FixedSource, TASK, World, task};

const ALL: [u16; 7] = [80, 443, 5353, 7443, 8443, 9443, 10443];

fn root() -> &'static str {
    authority().root.pem()
}

/// One with the address of `office` prepared.
fn prepared(test: &str) -> World {
    let world = World::installed(test);
    assert_eq!(world.ask(&address(Some(root()), &ALL))["outcome"], "done");
    world
}

fn told(world: &World, operation: &Value) -> [Value; 3] {
    let answer = world.ask(operation);
    ["outcome", "reason", "code"].map(|name| answer[name].clone())
}

#[test]
fn ins_5_2_the_answer_says_whether_rules_of_a_person_refuse_the_devices() {
    let world = prepared("refused-by-others");
    let prepare = address(Some(root()), &ALL);
    assert_eq!(world.ask(&prepare)["refused_by_others"], false);
    world.network.firewall.refuse(true);
    assert_eq!(world.ask(&prepare)["refused_by_others"], true);
    let undone = world.ask(&address(None, &[]));
    assert_eq!(
        (&undone["outcome"], &undone["refused_by_others"]),
        (&json!("done"), &Value::Null)
    );
}

#[test]
fn prc_5_2_operation_4_trusts_the_root_writes_the_rules_and_the_names() {
    let world = prepared("address");
    let fingerprint = world.kept(ADDRESS_FILE).expect("a record")["root"].clone();
    let roots = world.network.trust.roots();
    assert!(roots.len() == 2 && roots.iter().any(|root| root.as_str() == fingerprint));
    for port in ALL.into_iter().filter(|port| *port != 5353) {
        assert_eq!(world.network.arrives(port), Some(true), "{port}");
        let far = "8.8.8.8".parse().expect("an address");
        assert_eq!(
            world.network.firewall.lets_in(far, Transport::Tcp, port),
            Some(false),
            "case 8: {port}"
        );
    }
    let hosts = world.network.hosts_text();
    let lines: Vec<&str> = hosts.lines().collect();
    assert!(
        lines
            .windows(2)
            .any(|two| two == ["127.0.0.1 office.local", "127.0.0.1 office-id.local"])
    );
    assert!(hosts.as_bytes().ends_with(HOSTS));
    // The same again changes nothing.
    let (calls, record) = (world.power.calls(), recorded(&world));
    assert_eq!(world.ask(&address(Some(root()), &ALL))["outcome"], "done");
    assert_eq!((recorded(&world), world.network.hosts_text()), (record, hosts));
    assert!(world.power.calls() > calls, "the rules are put in force again");
    // Undone: nothing is left, and another program keeps its own.
    assert_eq!(world.ask(&address(None, &[]))["outcome"], "done");
    assert!(world.network.is_bare());
    assert_eq!(world.kept(ADDRESS_FILE), None);
}

#[test]
fn prc_5_2_case_24_case_22c_and_net_5_1_case_13_a_hostile_ornis_gets_nothing() {
    let other = new_authority("example");
    let public = new_authority("office").intermediate.certificate().pem().to_owned();
    let asked = |change: &dyn Fn(&mut Value)| {
        let mut asked = address(Some(root()), &[443]);
        change(&mut asked);
        asked
    };
    let range = |range: &'static str| {
        (
            asked(&move |asked| asked["ranges"] = json!(["10.0.0.0/8", range])),
            "range-public",
            json!("ORN_NET_RANGE_PUBLIC"),
        )
    };
    let port = |port: u16| {
        (
            asked(&move |asked| asked["ports"] = json!([443, port])),
            "unknown",
            Value::Null,
        )
    };
    let label = |label: &'static str| {
        (
            asked(&move |asked| asked["installation"] = json!(label)),
            "unknown",
            Value::Null,
        )
    };
    let of_root = |pem: String| {
        (
            asked(&move |asked| asked["root"] = json!(pem)),
            "root-refused",
            Value::Null,
        )
    };
    let wrong = vec![
        range("0.0.0.0/0"),
        range("::/0"),
        range("8.8.8.0/24"),
        range("10.0.0.1/8"),
        range("10.0.0.0/8; accept"),
        port(22),
        port(0),
        port(443),
        port(5432),
        label("example.com"),
        label("a"),
        label("../x"),
        label("OFFICE"),
        of_root(other.root.pem().to_owned()),
        of_root(public),
        of_root(String::new()),
        of_root("-----BEGIN PRIVATE KEY-----".into()),
    ];
    for world in [World::installed("hostile"), prepared("hostile-prepared")] {
        let (calls, record) = (world.power.calls(), world.kept(ADDRESS_FILE));
        for (operation, reason, code) in &wrong {
            assert_eq!(
                told(&world, operation),
                [json!("refused"), json!(reason), code.clone()],
                "{operation}"
            );
        }
        assert_eq!(
            (world.power.calls(), world.kept(ADDRESS_FILE)),
            (calls, record),
            "nothing changed"
        );
    }
    // A label that is right with the root of another: the updater builds the names itself.
    let world = World::installed("hostile-label");
    let mut asked = address(Some(root()), &[443]);
    asked["installation"] = json!("office2");
    assert_eq!(told(&world, &asked)[1], "root-refused");
    assert!(world.network.is_bare());
}

#[test]
fn net_5_2_case_9_open_to_the_internet_the_console_and_the_provider_are_not() {
    let world = World::installed("exposed");
    let mut asked = address(Some(root()), &ALL);
    asked["exposed"] = json!(true);
    assert_eq!(world.ask(&asked)["outcome"], "done");
    let far = |port| {
        world
            .network
            .firewall
            .lets_in("8.8.8.8".parse().expect("an address"), Transport::Tcp, port)
    };
    for (port, is_open) in [
        (443, true),
        (9443, true),
        (10443, true),
        (7443, false),
        (8443, false),
        (80, false),
    ] {
        assert_eq!(far(port), Some(is_open), "{port}");
        assert_eq!(world.network.arrives(port), Some(true), "{port}");
    }
}

#[test]
fn prc_5_2_one_root_at_a_time_and_only_its_own_is_removed() {
    let world = prepared("one-root");
    // PRC-5.2: a root that is right in everything, but is not the one of the helper, is refused.
    let another = new_authority("office");
    let refused = [json!("refused"), json!("root-refused"), Value::Null];
    assert_eq!(told(&world, &address(Some(another.root.pem()), &ALL)), refused);
    let before = world.network.trust.roots();
    let new = world.network.new_helper("office");
    assert_eq!(told(&world, &address(Some(root()), &ALL)), refused, "that of before");
    assert_eq!(world.network.trust.roots(), before);
    assert_eq!(world.ask(&address(Some(new.pem()), &ALL))["outcome"], "done");
    let roots = world.network.trust.roots();
    let first = ornis_trust::Fingerprint::of(authority().root.der());
    assert!(
        roots.len() == 2 && !roots.contains(&first),
        "INS-6.3, case 25: the first is no longer trusted"
    );
    // One that somebody else already trusts is used and never removed.
    let world = World::installed("their-root");
    world.network.trust.have(authority().root.der());
    assert_eq!(world.ask(&address(Some(root()), &ALL))["outcome"], "done");
    assert_eq!(world.uninstall()["outcome"], "done");
    assert!(world.network.trust.roots().contains(&first));
}

#[test]
fn net_2_10_case_2i_a_name_of_another_line_stops_the_whole_operation() {
    let world = World::installed("hosts-taken");
    let hosts = b"127.0.0.1 localhost\n192.168.1.40 office-id.local\n";
    ornis_names::HostsFile::write(&world.network.hosts, hosts).expect("written");
    let answer = world.ask(&address(Some(root()), &ALL));
    assert_eq!(
        (&answer["code"], &answer["address"]),
        (&json!("ORN_NET_NAME_TAKEN"), &json!("192.168.1.40"))
    );
    assert_eq!(world.network.hosts_text().as_bytes(), hosts);
    assert_eq!(world.network.trust.roots().len(), 1);
    assert_eq!(world.kept(ADDRESS_FILE), None);
}

#[test]
fn net_2_10_case_2p_the_line_of_the_assistant_goes_at_the_next_start() {
    let world = prepared("hosts-by-hand");
    let whole = world.network.hosts_text();
    let others = "10.0.0.9 other.local # Ornis\n";
    let text = format!("{whole}{others}192.168.1.20 office.local office-id.local # Ornis\n");
    ornis_names::HostsFile::write(&world.network.hosts, text.as_bytes()).expect("written");
    assert_eq!(world.ask(&address(Some(root()), &ALL))["outcome"], "done");
    assert_eq!(world.network.hosts_text(), format!("{whole}{others}"));
}

#[test]
fn net_5_1_case_16_and_adm_8_1_an_uninstallation_leaves_no_rule_no_root_and_no_name() {
    let world = prepared("uninstall-network");
    world.hold(&["accipiter"]);
    world.ask(&json!({ "kind": "open-for-ornis", "services": ["accipiter"] }));
    assert_eq!(world.uninstall()["outcome"], "done");
    assert!(
        world.is_bare(),
        "{:?} {}",
        world.network.firewall.rules(),
        world.network.hosts_text()
    );
}

#[test]
fn prc_7_8_one_service_closes_without_touching_the_others_and_opens_again() {
    let world = prepared("one-closed");
    world.hold(&["accipiter"]);
    let open = |services: &[&str]| world.ask(&json!({ "kind": "open-for-ornis", "services": services }));
    let reached = || ALL.map(|port| world.network.arrives(port));
    let before = reached();
    assert_eq!(open(&["accipiter"])["outcome"], "done");
    for (port, is_open) in ALL.into_iter().zip(reached()).filter(|(port, _)| *port != 5353) {
        assert_eq!(is_open, Some(port != 9443), "{port}");
    }
    // Another preparation of the address opens nothing of it either.
    assert_eq!(world.ask(&address(Some(root()), &ALL))["outcome"], "done");
    assert_eq!(world.network.arrives(9443), Some(false));
    world.hold(&[]);
    assert_eq!(open(&[])["outcome"], "done");
    assert_eq!(reached(), before);
}

#[test]
fn net_5_9_the_rules_are_in_force_again_at_each_start_and_after_another_program_removed_them() {
    let world = prepared("restored");
    world.network.firewall.start_again();
    assert_eq!(world.network.arrives(443), None);
    world.updater().start(&FixedSource::new()).expect("started");
    assert_eq!(world.network.arrives(443), Some(true));
    let settling = ornis_updater::Settling::new(world.updater());
    assert!(settling.try_to_start(&FixedSource::new(), true));
    world.network.firewall.start_again();
    assert!(
        settling.try_to_start(&FixedSource::new(), true),
        "the look of every minute"
    );
    assert_eq!(world.network.arrives(443), Some(true));
}

/// The rule `name` of `ornis` without the number that makes it another one than the rule before it: each change
/// makes new rules before the old ones go (NET-5.9).
fn plain(name: &str) -> String {
    name.split('-').take(3).collect::<Vec<_>>().join("-")
}

fn rules(world: &World) -> Vec<String> {
    world.network.firewall.rules().iter().map(|rule| plain(rule)).collect()
}

/// `address.json`, with its rules as [`plain`] gives them. Each rule that it names is there, and no other of `ornis`.
fn recorded(world: &World) -> Option<Value> {
    let mut record = world.kept(ADDRESS_FILE)?;
    let mut named = vec!["Ornis-tcp-9443".to_owned()];
    for rule in record["rules"].as_array_mut().expect("a list") {
        if let Some(name) = rule["rule"].as_str().map(str::to_owned) {
            rule["rule"] = json!(plain(&name));
            named.push(name);
        }
    }
    named.sort();
    assert_eq!(named, world.network.firewall.rules());
    Some(record)
}

const FAULTS: [SystemFault; 4] = [
    SystemFault::Fail,
    SystemFault::FailAfter,
    SystemFault::CutBefore,
    SystemFault::CutAfter,
];

/// What makes the computer of a test.
type Prepare = fn(&str) -> World;

#[test]
fn prc_5_5_and_arc_4_4_a_fault_at_every_call_of_operation_4_leaves_nothing_unknown() {
    let other: &'static NewAuthority = Box::leak(Box::new(new_authority("office")));
    // The first address, another root with fewer ports, and the end of both.
    let steps: [(Prepare, Value); 3] = [
        (World::installed, address(Some(root()), &ALL)),
        (prepared, address(Some(other.root.pem()), &[80, 443])),
        (prepared, address(None, &[])),
    ];
    for (number, (prepare, operation)) in steps.iter().enumerate() {
        for fault in FAULTS {
            for call in 0.. {
                assert!(call < 200, "it never ends");
                let world = prepare(&format!("address-{number}-{fault:?}-{call}"));
                if number == 1 {
                    *world.network.helper.lock().expect("an authority") = other;
                }
                let before = world.power.calls();
                world.power.fault_at(call, fault);
                let answer = world.ask(operation);
                if world.power.calls() - before <= call {
                    assert_eq!(answer["outcome"], "done");
                    break;
                }
                let when = format!("{number} {fault:?} at the call {call}");
                world.power.start_again();
                world.network.firewall.start_again();
                world.updater().start(&FixedSource::new()).expect(&when);
                // Whatever was left, an uninstallation gives back what was there before Ornis.
                if call % 2 == 0 {
                    assert_eq!(world.uninstall()["outcome"], "done", "{when}");
                    assert!(
                        world.is_bare(),
                        "{when}: {} {:?}",
                        world.network.hosts_text(),
                        world.network.firewall.rules()
                    );
                } else {
                    // And the same asked again ends as if nothing had happened.
                    assert_eq!(world.ask(operation)["outcome"], "done", "{when}");
                    let whole = prepare(&format!("whole-{number}-{fault:?}-{call}"));
                    *whole.network.helper.lock().expect("an authority") =
                        *world.network.helper.lock().expect("an authority");
                    whole.ask(operation);
                    assert_eq!(recorded(&world), recorded(&whole), "{when}");
                    assert_eq!(world.network.hosts_text(), whole.network.hosts_text(), "{when}");
                    assert_eq!(world.network.trust.roots(), whole.network.trust.roots(), "{when}");
                    assert_eq!(rules(&world), rules(&whole), "{when}");
                }
            }
        }
    }
}

fn leaf(module: &str, again: bool) -> Value {
    json!({ "kind": "write-secret", "module": module, "secret": { "kind": "leaf", "again": again } })
}

fn at(world: &World, seconds: u64) {
    *world.network.clock.0.lock().expect("a clock") = seconds;
}

const DAY: u64 = 24 * 60 * 60;

#[test]
fn prc_5_7_and_net_2_7_case_4_a_leaf_is_made_once_and_renewed_at_two_thirds_of_its_life() {
    let world = prepared("leaf");
    let owner = Owner::Module(ornis_findings::Module::Accipiter);
    let file = |name: &str| {
        let secrets = world.ground.secrets();
        let (of, bytes) = secrets
            .get(&world.layout().secrets(owner).join(name))
            .expect("a file")
            .clone();
        assert_eq!(of, owner);
        String::from_utf8(bytes).expect("text")
    };
    let answer = world.ask(&leaf("accipiter", false));
    assert_eq!((&answer["is_new"], &answer["before"]), (&json!(true), &Value::Null));
    let first = answer["certificate"].clone();
    assert_eq!(world.ask(&leaf("accipiter", false))["is_new"], false);
    assert_eq!(
        answer["certificate"],
        json!({ "from": "2027-01-15T07:55:00.000Z", "until": "2027-02-14T07:55:00.000Z" })
    );
    let (key, certificate) = (file("server.tls.key"), file("server.tls.certificate"));
    assert!(key.contains("PRIVATE KEY") && certificate.matches("BEGIN CERTIFICATE").count() == 2);
    // Asked again and again, it is the same until two thirds of its life, 20 days, have passed.
    for (day, is_new) in [(0, false), (19, false), (20, true), (21, false)] {
        at(&world, NOW + day * DAY);
        let before = file("server.tls.certificate");
        let answer = world.ask(&leaf("accipiter", false));
        assert_eq!(
            (answer["outcome"].as_str(), file("server.tls.certificate") != before),
            (Some("done"), is_new),
            "{day}"
        );
    }
    assert_ne!(file("server.tls.key"), key, "a new key each time");
    let before = file("server.tls.certificate");
    let again = world.ask(&leaf("accipiter", true));
    assert!(again["is_new"] == true && again["before"].is_object() && first.is_object());
    assert_ne!(file("server.tls.certificate"), before);
    // The helper never received a key, and the log and the answers have none.
    let requests = world.network.requests.lock().expect("a list").concat();
    let lines: String = world.log.lines().iter().map(|line| line.written()).collect();
    for text in [requests, lines, answer.to_string()] {
        assert!(!text.contains("PRIVATE") && !text.contains(key.lines().nth(1).expect("a line")));
    }
    // The console, whose files are of `ornis`.
    assert_eq!(world.ask(&leaf("ornis", false))["outcome"], "done");
    let console = world.layout().secrets(Owner::Ornis).join("console.tls.key");
    assert_eq!(world.ground.secrets()[&console].0, Owner::Ornis);
}

#[test]
fn prc_5_7_a_leaf_is_only_for_what_has_a_name_and_a_failure_keeps_the_old_one() {
    let world = World::installed("leaf-refused");
    assert_eq!(told(&world, &leaf("accipiter", false))[1], "no-address");
    assert_eq!(world.ask(&address(Some(root()), &ALL))["outcome"], "done");
    for wrong in ["menura", "ceyx", "../accipiter", "updater", "issuing-helper", ""] {
        assert_eq!(told(&world, &leaf(wrong, false))[1], "unknown", "{wrong}");
    }
    world.ask(&leaf("accipiter", false));
    let kept = world.ground.secrets();
    *world.network.refuses.lock().expect("a word") = Some("absent".into());
    let refused = [json!("failed"), json!("not-signed"), json!("ORN_NET_RENEWAL_FAILED")];
    assert_eq!(told(&world, &leaf("accipiter", true)), refused);
    assert_eq!(world.ground.secrets(), kept);
    // A helper with another root than the one that this computer trusts gives nothing.
    let world = prepared("leaf-root");
    world.network.new_helper("office");
    assert_eq!(told(&world, &leaf("accipiter", false)), refused);
}

#[test]
fn prc_5_7_and_arc_4_4_a_fault_at_every_call_of_a_leaf_leaves_one_that_works() {
    let place = |world: &World, name: &str| {
        let secrets = world.ground.secrets();
        let path = world
            .layout()
            .secrets(Owner::Module(ornis_findings::Module::Accipiter))
            .join(name);
        secrets
            .get(&path)
            .map(|(_, bytes)| String::from_utf8(bytes.clone()).expect("text"))
    };
    for fault in FAULTS {
        for call in 0..4 {
            let world = prepared(&format!("leaf-{fault:?}-{call}"));
            world.power.fault_at(call, fault);
            let _may_fail = world.ask(&leaf("accipiter", false));
            world.power.start_again();
            // `ornis` asks as always: what a cut left in part is not kept for its dates.
            assert_eq!(world.ask(&leaf("accipiter", false))["outcome"], "done");
            let file = |name: &str| place(&world, name).expect("a file");
            let key = SecretKey::from_pem(file("server.tls.key"));
            let is_whole = authority()
                .root
                .leaf_under(&file("server.tls.certificate"), &key, &data_of("office"));
            assert!(is_whole.is_some(), "{fault:?} at the call {call}");
        }
    }
}

/// The name of Accipiter in `installation`.
fn data_of(installation: &str) -> ServiceName {
    let installation = InstallationName::parse(installation).expect("a name");
    ServiceName::new(&installation, Service::Accipiter)
}

#[test]
fn prc_5_7_a_leaf_is_kept_only_for_its_key_its_name_and_the_root_in_force() {
    let world = prepared("leaf-kept");
    let folder = world.layout().secrets(Owner::Module(ornis_findings::Module::Accipiter));
    let [certificate, key] = ["server.tls.certificate", "server.tls.key"].map(|name| folder.join(name));
    let ask = || assert_eq!(world.ask(&leaf("accipiter", false))["outcome"], "done");
    let files = || {
        let secrets = world.ground.secrets();
        [&certificate, &key].map(|path| secrets[path].1.clone())
    };
    ask();
    let first = files();
    ask();
    assert_eq!(files(), first, "it is whole");
    let clock = &world.network.clock;
    let of = |host: &str| {
        let made = authority().intermediate.issue_leaf(host, clock).expect("signed");
        [made.chain_pem(), made.key().expose_pem()].map(|text| text.as_bytes().to_vec())
    };
    let [other, other_key] = of("office-data.local");
    let [ceyx, ceyx_key] = of("office.local");
    let foreign = new_authority("office");
    let foreign = foreign
        .intermediate
        .issue_leaf("office-data.local", clock)
        .expect("signed");
    let [foreign, foreign_key] = [foreign.chain_pem(), foreign.key().expose_pem()].map(|text| text.as_bytes().to_vec());
    for (what, files_there) in [
        ("the key of another leaf", [first[0].clone(), other_key]),
        ("a leaf of another key", [other, first[1].clone()]),
        ("a leaf of another name", [ceyx, ceyx_key]),
        ("a leaf of another root", [foreign, foreign_key]),
        ("no key", [first[0].clone(), Vec::new()]),
        ("no certificate", [b"x".to_vec(), first[1].clone()]),
    ] {
        world.ground.put_secret(&certificate, &files_there[0]);
        world.ground.put_secret(&key, &files_there[1]);
        ask();
        let now = files();
        assert_ne!(now, files_there, "{what}");
        let text = |bytes: &[u8]| String::from_utf8(bytes.to_vec()).expect("text");
        let is_whole =
            authority()
                .root
                .leaf_under(&text(&now[0]), &SecretKey::from_pem(text(&now[1])), &data_of("office"));
        assert!(is_whole.is_some(), "{what}");
    }
    // After a new authority of the same installation, the first look makes new ones (NET-2.9).
    let new = world.network.new_helper("office");
    assert_eq!(world.ask(&address(Some(new.pem()), &ALL))["outcome"], "done");
    let before = files();
    ask();
    assert_ne!(files(), before);
}

#[test]
fn ins_5_1_case_14_a_port_in_use_stops_the_installation_and_names_the_program() {
    for port in [80, 443, 7443, 8443, 9443, 10443] {
        let world = World::new(&format!("port-{port}"));
        let holder = |name: Option<&str>| Holder {
            name: name.map(str::to_owned),
            is_own: false,
        };
        for name in [Some("World Wide Web Publishing Service"), None] {
            world.network.ports.hold(port, holder(name));
            let refused = world
                .updater()
                .install(task(), &FixedSource::new())
                .expect_err("refused");
            assert_eq!(refused, Refusal::PortInUse(port, name.map(str::to_owned)));
            assert_eq!(refused.answer().code, Some("ORN_INS_PORT_IN_USE"));
            assert!(world.is_bare() && world.kept_files().is_empty(), "nothing changed");
        }
        world.network.ports.free(port);
        world.network.ports.hold(8080, holder(Some("another port")));
        world.updater().install(task(), &FixedSource::new()).expect("installed");
    }
}

#[test]
fn ins_5_1_too_little_room_and_an_old_system_stop_it_before_anything_changes() {
    let world = World::new("computer");
    let old = OldSystem {
        needed: "glibc 2.34".into(),
        found: "glibc 2.31".into(),
    };
    *world.computer.old.lock().expect("a system") = Some(old.clone());
    *world.computer.free.lock().expect("room") = Some(NEEDED_BYTES - 1);
    let install = || world.updater().install(task(), &FixedSource::new());
    assert_eq!(install(), Err(Refusal::SystemVersion(old)));
    *world.computer.old.lock().expect("a system") = None;
    assert_eq!(install(), Err(Refusal::Space(NEEDED_BYTES - 1)));
    assert_eq!(world.power.calls(), 0);
    // What cannot be read stops nothing.
    *world.computer.free.lock().expect("room") = None;
    world.network.ports.hide(true);
    assert_eq!(install(), Ok(()));
    assert!(world.kept_files().iter().all(|name| !name.contains(TASK)));
}
