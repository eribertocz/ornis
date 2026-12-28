//! Each key that can come back passes the suite of its door, and what `ornis` asks is what the other programs read (ARC-2.2).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "../../ornis-key-rotation/tests/conformance.rs"]
mod conformance;
#[path = "../../ornis-updater/tests/support/schema.rs"]
mod schema;
#[path = "support/rotations.rs"]
mod support;

use ornis::network::address::Address;
use ornis::rotation::{Certificates, ClientSecrets, DomainKey};
use ornis_configuration::Configuration;
use ornis_key_rotation::Changed;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use support::order;
use support::rotating::{Held, World, permission};

type Secrets = (BTreeMap<String, String>, Vec<String>, Vec<String>);
type Authority = ((u32, u32), u32, bool);

fn authority_of(held: &Held) -> Authority {
    let authority = (held.authority.root, held.authority.intermediate);
    assert!(held.leaves.values().all(|leaf| *leaf == authority), "{held:?}");
    (authority, held.trusted, held.keeps_earlier())
}

#[test]
fn sec_5_1_the_certificates_pass_the_suite() {
    for with_root in [false, true] {
        let world = World::new(&format!("suite-certificates-{with_root}"));
        let running = world.start();
        let recovery = world.typed();
        let address = Configuration::parse(b"installation.name = \"tejidos\"\n").expect("a configuration");
        let certificates = Certificates {
            issuing: running.rotations.issuing.clone(),
            updater: running.rotations.backups.office.updater.clone(),
            address: Address::of(&address).expect("an address"),
            owners: world.held().leaves.keys().cloned().collect(),
            in_use: world.helper_keys().recipient.clone(),
            provider: None,
            change: if with_root {
                ornis::rotation::Change::Root { recovery }
            } else {
                ornis::rotation::Change::Intermediate { recovery }
            },
            has_new_leaves: true,
        };
        let is_new = |before: &Authority, after: &Authority| {
            (before.0.0 != after.0.0) == with_root && before.0.1 != after.0.1 && after.0.0 == after.1
        };
        conformance::passes(&certificates, &|| authority_of(&world.held()), &is_new);
        assert!(!world.held().keeps_earlier());
    }
}

#[test]
fn sec_5_1_the_client_secrets_pass_the_suite() {
    let world = World::new("suite-clients");
    let running = world.start();
    let secrets = ClientSecrets(running.rotations.provider.clone().expect("a provider"));
    let value = || {
        let of = |client: &str| world.provider.secrets(client);
        (world.held().secrets, of("nucifraga"), of("ornis-administration"))
    };
    let is_new = |before: &Secrets, after: &Secrets| {
        let files = before.0.iter().zip(&after.0).all(|(before, after)| before != after);
        files && before.1.last() != after.1.last() && before.2.last() != after.2.last()
    };
    conformance::comes_back(&secrets, &value, &is_new);
    conformance::is_forgotten(&secrets, &value, &is_new);
    assert!(!world.held().keeps_earlier());
}

#[test]
fn sec_5_1_the_permission_of_the_domain_passes_the_suite() {
    let mut world = World::new("suite-domain");
    (world.with_authority, world.is_public) = (false, true);
    let running = world.start();
    let door = running.rotations.permission.clone();
    let given = Some(permission("new.example.com"));
    let key = DomainKey { door, given };
    let value = || world.held().permission;
    let is_new = |before: &(String, String), after: &(String, String)| before != after;
    conformance::comes_back(&key, &value, &is_new);
    conformance::only_its_task(&key, &value, &is_new);
    // One that the DNS server does not take, and one that is not a permission at all.
    let refused = DomainKey {
        given: Some(permission("refused.example.com")),
        door: running.rotations.permission.clone(),
    };
    let task = support::rotating::first_task();
    assert!(refused.change(task).is_err());
    assert_eq!(refused.undo(task), Ok(()));
    assert_eq!(world.held().permission.1, "key.example.com");
}

#[test]
fn arc_1_2_every_message_of_a_rotation_is_one_that_its_reader_knows() {
    let [updater, issuing] = [
        include_str!("../../ornis-updater/contract/request-1.schema.json"),
        include_str!("../../ornis-issuing-helper/contract/ornis-request-1.schema.json"),
    ]
    .map(|schema| serde_json::from_str::<Value>(schema).expect("JSON"));
    let mut kinds = BTreeSet::new();
    for (test, is_refused) in [("rotated", false), ("undone", true)] {
        let world = World::new(&format!("messages-{test}"));
        let running = world.start();
        if is_refused {
            world.host.fail(Some("rotate key"));
        }
        let _ended = running.rotate(order(&world, true));
        for (to, message) in world.programs.asked.lock().expect("no panic").iter() {
            let schema = if *to == "updater" { &updater } else { &issuing };
            assert!(
                schema::is_valid(schema, message),
                "{to}: {}",
                message["operation"]["kind"]
            );
            let operation = &message["operation"];
            let kind = operation["secret"]["kind"].as_str().or(operation["kind"].as_str());
            kinds.insert(kind.expect("a kind").to_owned());
        }
    }
    for kind in [
        "rotated-client",
        "settle-rotated",
        "keep-authority",
        "create-again",
        "forget-authority",
    ] {
        assert!(kinds.contains(kind), "{kind}");
    }
}
