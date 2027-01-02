//! The address of the installation (NET-1.2, PRC-5.7): what the configuration says, its preparation through the two
//! local calls, and the checks of INS-5.2.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/callers.rs"]
mod callers;
#[path = "../../ornis-updater/tests/support/schema.rs"]
mod schema;

use callers::{FOR_ITSELF, FOR_OTHERS, Heard, OWN, address_of, helper, installation, now, root_of, task, updater};
use ornis::network::address::{AddressError, Preparation};
use ornis::network::checks::{Computer, SimulatedComputer, ThisComputer, look};
use ornis::network::issuing_call::{Ask, Authority, IssuingError, Permission, ask};
use ornis::updater_call::UpdaterError;
use ornis_clock::ManualClock;
use ornis_firewall::NetworkCategory;
use ornis_local_call::CallError;
use ornis_names::Service;
use serde_json::{Value, json};
use std::net::Ipv4Addr;
use std::path::Path;

const ASKED_OF_HELPER: &str = include_str!("../../ornis-issuing-helper/contract/ornis-request-1.schema.json");
const HELPER_ANSWERS: &str = include_str!("../../ornis-issuing-helper/contract/examples/answer-1.json");
const ASKED_OF_UPDATER: &str = include_str!("../../ornis-updater/contract/request-1.schema.json");

#[test]
fn net_1_2_the_address_that_the_configuration_says() {
    let own = address_of(FOR_ITSELF).expect("an address");
    assert_eq!((own.installation.as_str(), own.is_for_others), ("tejidos", false));
    let others = address_of(FOR_OTHERS).expect("an address");
    assert!(others.is_for_others);
    // With the domain or the certificates of a customer there is no local authority.
    for kind in ["domain", "company_certificate"] {
        let text = format!("{FOR_OTHERS}address.kind = \"{kind}\"\naddress.domain = \"example.com\"\n");
        assert_eq!(address_of(&text), None, "{kind}");
    }
    assert_eq!(address_of(""), None, "before the first start");
}

#[test]
fn net_4_2_the_ports_that_other_devices_reach() {
    let others = address_of(FOR_OTHERS).expect("an address");
    let of = |service: Service| service.port();
    let services = [
        Service::Ceyx,
        Service::BundledProvider,
        Service::Accipiter,
        Service::Nucifraga,
        Service::Console,
    ];
    assert_eq!(services.map(of), [443, 8443, 9443, 10443, 7443]);
    // Those five, port 80 for the root, and that of the names, whichever responder publishes them.
    assert_eq!(others.ports(), [443, 8443, 9443, 10443, 7443, 80, 5353]);
    assert!(address_of(FOR_ITSELF).expect("an address").ports().is_empty());
}

#[test]
fn net_4_3_the_services_listen_on_this_computer_alone_unless_others_use_it() {
    let listen = |text: &str| address_of(text).expect("an address").listen();
    assert_eq!(listen(FOR_ITSELF), Ipv4Addr::LOCALHOST);
    assert_eq!(listen(FOR_OTHERS), Ipv4Addr::UNSPECIFIED);
}

#[test]
fn net_5_3_only_other_devices_open_the_installation() {
    let internet = "exposure.internet = true\n";
    let exposed = |text: &str| address_of(&format!("{text}{internet}")).expect("an address").is_exposed;
    assert!(exposed(FOR_OTHERS));
    assert!(!exposed(FOR_ITSELF), "only this computer uses it");
}

#[test]
fn net_2_6_the_names_for_a_router_or_a_device() {
    let address = address_of(FOR_OTHERS).expect("an address");
    let owners = |owners: &[&str]| owners.iter().map(|owner| (*owner).to_owned()).collect::<Vec<_>>();
    let all = address.names(&owners(&["ornis", "ceyx", "accipiter", "provider", "nucifraga"]));
    let expected = ["tejidos", "tejidos-id", "tejidos-data", "tejidos-ai", "tejidos-admin"];
    assert_eq!(all, expected.map(|name| format!("{name}.local")));
    // Only those that the installation uses: one without Nucifraga, with the provider of a company.
    let fewer = address.names(&owners(&["accipiter", "ceyx", "mergus", "ornis"]));
    assert_eq!(fewer, ["tejidos.local", "tejidos-data.local", "tejidos-admin.local"]);
}

#[test]
fn arc_1_3_every_call_to_the_issuing_helper_is_of_its_schema() {
    let schema: Value = serde_json::from_str(ASKED_OF_HELPER).expect("JSON");
    let text = String::from;
    let asked = Heard::new(|_| Err(CallError::Absent));
    let every = [
        Ask::Describe {},
        Ask::Create {
            installation: text("tejidos"),
        },
        Ask::CreateAgain {
            installation: text("tejidos"),
        },
        Ask::Seal {
            recipient: text("age1"),
        },
        Ask::SealAgain {
            recovery: text("AGE-SECRET").into(),
            recipient: text("age1"),
        },
        Ask::RenewIntermediate {
            recovery: text("AGE-SECRET").into(),
        },
        Ask::DescribePermission {},
        Ask::Permit {
            permission: Permission {
                server: text("192.0.2.53"),
                zone: text("example.com"),
                address: text("ornis.example.com"),
                key_name: text("ornis-key"),
                algorithm: text("hmac-sha256"),
                key: text("QUdF").into(),
            },
        },
        Ask::UndoPermit {},
        Ask::AddChallenge {
            name: text("ornis.example.com"),
            value: "a".repeat(43),
        },
        Ask::HasChallenge {
            name: text("ornis.example.com"),
            value: "a".repeat(43),
        },
        Ask::RemoveChallenge {
            name: text("ornis.example.com"),
            value: "a".repeat(43),
        },
    ];
    for operation in &every {
        let answer = ask(asked.as_ref(), task(), operation);
        assert_eq!(answer, Err(IssuingError::Call(CallError::Absent)));
        assert!(
            !format!("{operation:?}").contains("AGE"),
            "the recovery key is never shown"
        );
    }
    let messages = asked.messages.lock().expect("no panic").clone();
    assert_eq!(messages.len(), every.len());
    for message in messages {
        assert!(schema::is_valid(&schema, &message), "{message}");
    }
}

#[test]
fn arc_1_3_the_answers_of_the_issuing_helper_are_read_and_no_other() {
    let answers: Vec<Value> = serde_json::from_str(HELPER_ANSWERS).expect("JSON");
    let read = |answer: Value| {
        ask(
            Heard::new(move |_| Ok(answer.clone())).as_ref(),
            task(),
            &Ask::Describe {},
        )
    };
    let authority = Authority {
        installation: "office".into(),
        root: "an example".into(),
        sealed: None,
    };
    assert_eq!(read(answers[0].clone()), Ok(Some(authority)));
    assert_eq!(read(answers[2].clone()), Err(IssuingError::Refused("request".into())));
    let mut other = answers[0].clone();
    other["version"] = json!(2);
    assert_eq!(read(other), Err(IssuingError::Answer));
    let mut more = answers[0].clone();
    more["key"] = json!("x");
    assert_eq!(read(more), Err(IssuingError::Answer));
}

#[test]
fn prc_5_7_an_address_is_prepared_in_order() {
    let schema: Value = serde_json::from_str(ASKED_OF_UPDATER).expect("JSON");
    let clock = ManualClock::at(now());
    let (root, updater) = (root_of(&installation()), updater(&clock));
    let helper = helper(&root);
    let preparation = Preparation {
        issuing: helper.as_ref(),
        updater: updater.as_ref(),
        modules: vec!["ceyx".into(), "mergus".into(), "accipiter".into()],
    };
    let ranges = "network.internal_ranges = [\"100.64.0.0/10\"]\n";
    let address = address_of(&format!("{FOR_OTHERS}{ranges}")).expect("an address");
    let prepared = preparation.prepare(task(), &address, false).expect("prepared");
    assert_eq!(prepared.authority.root, root.pem());
    assert_eq!(prepared.refused_by_others, None, "the updater could not say it");
    assert_eq!(
        helper.operations(),
        [json!({"kind": "create", "installation": "tejidos"})]
    );
    for message in updater.messages.lock().expect("no panic").iter() {
        assert!(schema::is_valid(&schema, message), "{message}");
    }
    let leaf =
        |module: &str| json!({"kind": "write-secret", "module": module, "secret": {"kind": "leaf", "again": false}});
    let ports = [443, 8443, 9443, 10443, 7443, 80, 5353];
    let first = json!({"kind": "prepare-address", "installation": "tejidos", "root": root.pem(),
        "ranges": ["100.64.0.0/10"], "ports": ports, "exposed": false, "address": null});
    // A module without a port has no leaf.
    assert_eq!(
        updater.operations(),
        [first, leaf("ceyx"), leaf("accipiter"), leaf("ornis")]
    );

    preparation.prepare(task(), &address, true).expect("prepared");
    assert_eq!(helper.operations()[0]["kind"], "create-again");
    assert!(updater.operations()[1]["secret"]["again"].as_bool().expect("a flag"));
}

#[test]
fn prc_5_7_nothing_follows_a_step_that_fails() {
    let clock = ManualClock::at(now());
    let updater_of_ornis = updater(&clock);
    let absent = Heard::new(|_| Err(CallError::Absent));
    let preparation = |issuing, updater| Preparation {
        issuing,
        updater,
        modules: Vec::new(),
    };
    let address = address_of(FOR_OTHERS).expect("an address");
    let failed = preparation(absent.as_ref(), updater_of_ornis.as_ref()).prepare(task(), &address, false);
    assert_eq!(
        failed,
        Err(AddressError::Issuing(IssuingError::Call(CallError::Absent)))
    );
    assert!(updater_of_ornis.operations().is_empty());
    let helper = helper(&root_of(&installation()));
    let failed = preparation(helper.as_ref(), absent.as_ref()).prepare(task(), &address, false);
    assert_eq!(
        failed,
        Err(AddressError::Updater(UpdaterError::Call(CallError::Absent)))
    );
    assert_eq!(
        absent.operations().len(),
        2,
        "the helper of before, and one call to the updater"
    );
}

#[test]
fn ins_5_2_cases_15_and_23_the_checks_of_a_prepared_address() {
    let computer = SimulatedComputer::default();
    let system = Path::new("/");
    let (own, others) = (address_of(FOR_ITSELF), address_of(FOR_OTHERS));
    let (own, others) = (own.expect("an address"), others.expect("an address"));
    let found = look(&computer, &own, system, None);
    assert_eq!(found.unresolved.len(), 5);
    assert!(!found.is_good());
    computer.told().address = Some(OWN.into());
    assert_eq!(
        look(&computer, &own, system, None).unresolved.len(),
        5,
        "not this computer by itself"
    );
    computer.told().address = Some(Ipv4Addr::LOCALHOST.into());
    computer.told().is_encrypted = Some(false);
    computer.told().sleeps = Some(true);
    computer.told().category = Some(NetworkCategory::Public);
    let found = look(&computer, &own, system, None);
    assert!(found.is_good() && found.sleeps.is_none(), "nobody else needs it");
    assert_eq!(
        found.is_encrypted,
        Some(false),
        "a recommendation, which stops nothing (INS-5.3)"
    );
    let found = look(&computer, &others, system, None);
    assert!(found.is_public && !found.is_good());
    computer.told().category = Some(NetworkCategory::Domain);
    let found = look(&computer, &others, system, None);
    assert!(found.is_good());
    assert_eq!(found.sleeps, Some(true));
}

#[test]
fn ins_5_2_a_firewall_of_a_person_that_refuses_the_other_devices_stops_the_first_start() {
    let computer = SimulatedComputer::default();
    computer.told().address = Some(Ipv4Addr::LOCALHOST.into());
    let is_good = |text: &str, is_refused| {
        let address = address_of(text).expect("an address");
        look(&computer, &address, Path::new("/"), is_refused).is_good()
    };
    assert!(!is_good(FOR_OTHERS, Some(true)));
    assert!(is_good(FOR_OTHERS, Some(false)));
    assert!(is_good(FOR_OTHERS, None), "what nobody can say stops nothing");
    assert!(is_good(FOR_ITSELF, Some(true)), "nobody else needs it");
}

#[test]
fn ins_5_2_this_computer_is_read_without_a_failure() {
    let here = std::env::temp_dir();
    assert_eq!(ThisComputer.resolved("localhost"), Some(Ipv4Addr::LOCALHOST.into()));
    assert_ne!(ThisComputer.are_apart(&here, &here), Some(true));
    let read = (
        ThisComputer.is_encrypted(&here),
        ThisComputer.sleeps(),
        ThisComputer.category(),
    );
    assert!(cfg!(windows) || read.2.is_none(), "{read:?}");
}
