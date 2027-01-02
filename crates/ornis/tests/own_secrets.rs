//! The secret folder of `ornis`, which only the updater writes (PRC-5.7), and the service of the provider as the
//! office door has it (IDP-4.7).
#![cfg(unix)]
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

#[path = "support/callers.rs"]
mod callers;

use callers::{Heard, task};
use ornis::identity::{IdentityError, OfficeProvider, Opened, OwnSecrets, Places, ProviderHost, ProviderPhase};
use ornis::office::Office;
use ornis::service_watch::Services;
use ornis_clock::ManualClock;
use ornis_configuration::Configuration;
use ornis_durable::{Disk, DiskError, FileName, SimulatedDisk, replace};
use ornis_identity::Secret;
use ornis_module::{Installation, Layout, Owner};
use ornis_random::SystemRandomness;
use ornis_services::{Phase, Power, ServiceManager, SimulatedServices, Status};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

fn done() -> Value {
    json!({
        "version": 1, "outcome": "done", "reason": null, "code": null, "address": null, "certificate": null,
        "refused_by_others": null,
    })
}

fn folder(test: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{test}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    folder
}

#[test]
fn prc_5_7_idp_8_5_ornis_gives_its_secrets_to_the_updater_and_writes_none() {
    let folder = folder("own-secrets");
    let place = folder.clone();
    let updater = Heard::new(move |operation| {
        let secret = &operation["secret"];
        let file = place.join(secret["key"].as_str().expect("a key"));
        match secret["value"].as_str() {
            Some(value) => std::fs::write(file, value).expect("written"),
            None => std::fs::remove_file(file).unwrap_or_default(),
        }
        Ok(done())
    });
    let secrets = OwnSecrets::new(&folder, updater.clone(), Arc::new(SystemRandomness));
    let name = FileName::new("login-codes.json").expect("a name");
    replace(&secrets, &name, b"{\"version\":1}").expect("given");
    assert_eq!(
        secrets.read(&name).expect("readable"),
        Some(b"{\"version\":1}".to_vec())
    );
    let asked = updater.operations();
    let expected = json!({ "kind": "given", "key": "login-codes.json", "value": "{\"version\":1}" });
    assert_eq!(
        asked,
        [json!({ "kind": "write-secret", "module": "ornis", "secret": expected })]
    );
    // A name that is not a secret of `ornis` is never asked for.
    secrets
        .remove(&FileName::new("console.tls.key").expect("a name"))
        .expect("nothing");
    assert!(updater.operations().is_empty());
    secrets.remove(&name).expect("deleted");
    assert_eq!(secrets.read(&name).expect("readable"), None);

    let deaf = Heard::new(|_| Err(ornis_local_call::CallError::Absent));
    let secrets = OwnSecrets::new(&folder, deaf.clone(), Arc::new(SystemRandomness));
    assert_eq!(replace(&secrets, &name, b"x"), Err(DiskError::Refused));
    assert_eq!(deaf.operations().len(), 1, "it is asked once");
    std::fs::remove_dir_all(folder).expect("removed");
}

/// What the service says, and what its log says of the last start.
#[test]
fn idp_4_7_the_service_of_the_provider_says_what_it_is_doing() {
    let root = folder("provider-phase");
    let layout = Layout::linux(&root);
    let manager = SimulatedServices::new(Power::default());
    let installation = Installation::new(layout.clone(), Vec::new(), 1).with_provider(Some(true));
    manager.install(&installation.services()).expect("installed");
    let updater = Heard::new(|_| Ok(done()));
    let office = Office {
        services: Services {
            layout: layout.clone(),
            manager: Arc::new(manager.clone()),
        },
        updater: updater.clone(),
    };
    let host = OfficeProvider::new(office);
    assert_eq!((host.phase(), host.settings()), (ProviderPhase::Off, None));

    for service in installation.services() {
        let file = layout.hosted(&service.name);
        std::fs::create_dir_all(file.parent().expect("a folder")).expect("made");
        std::fs::write(file, serde_json::to_vec(&service.hosted).expect("JSON")).expect("written");
    }
    let logs = layout.logs(Owner::Provider);
    for folder in [&layout.configuration(Owner::Provider), &logs] {
        std::fs::create_dir_all(folder).expect("made");
    }
    let settings = BTreeMap::from([("PORT".to_owned(), "8443".to_owned())]);
    host.configure(settings.clone()).expect("written");
    assert_eq!(host.settings(), Some(settings));
    // The images of its pages are beside them, as the brand has them (IDP-3.2).
    assert!(!host.has_images() && host.give_images() && host.has_images());
    let beside = layout.provider_settings();
    for image in ornis_identity::IMAGES {
        let file = beside.with_file_name(image.file);
        assert_eq!(std::fs::read(&file).expect("there"), image.content);
        std::fs::write(&file, "of an earlier release").expect("written");
        assert!(!host.has_images() && host.give_images() && host.has_images());
    }
    let service = Owner::Provider.service();
    let becomes = |phase| manager.becomes(&service, Status { phase, exit: None });
    for (phase, expected) in [
        (Phase::Stopped, ProviderPhase::Stopped),
        (Phase::Failed, ProviderPhase::Stopped),
        (Phase::Starting, ProviderPhase::Starting),
        (Phase::Running, ProviderPhase::Ready),
    ] {
        becomes(phase);
        assert_eq!(host.phase(), expected);
    }
    let locked =
        "INF Server listening\nERR error=\"it appears that there's already one instance of Pocket ID running\"\n";
    let write = |file: &str, text: &str| std::fs::write(logs.join(file), text).expect("written");
    write("ornis-provider-000000000001.jsonl", locked);
    becomes(Phase::Starting);
    assert_eq!(host.phase(), ProviderPhase::Locked);
    // A later start that is still going on; the log of a command says nothing of it.
    write(
        "ornis-provider-000000000001.jsonl",
        &format!("{locked}INF Server listening\n"),
    );
    write("ornis-provider-import-000000000009.jsonl", locked);
    assert_eq!(host.phase(), ProviderPhase::Starting);
    // Only the end of the newest file counts, however long it is.
    write(
        "ornis-provider-000000000002.jsonl",
        &format!("{}\n{locked}", "x".repeat(200_000)),
    );
    assert_eq!(host.phase(), ProviderPhase::Locked);

    host.turn(task(), true).expect("done");
    host.give_leaf(task()).expect("done");
    host.give_key(task(), Some(&Secret::new("k"))).expect("done");
    host.give_key(task(), None).expect("done");
    host.stop(task()).expect("done");
    host.start(task()).expect("done");
    host.renew(task()).expect("done");
    let key = |value: Value| json!({ "kind": "given", "key": "provider.preparation-key", "value": value });
    let secret = |secret: Value| json!({ "kind": "write-secret", "module": "provider", "secret": secret });
    let act = |action: &str| json!({ "kind": "service", "service": "ornis-provider", "action": action });
    let expected = [
        json!({ "kind": "provider", "on": true }),
        secret(json!({ "kind": "leaf", "again": false })),
        secret(key(json!("k"))),
        secret(key(Value::Null)),
        act("stop"),
        act("start"),
        json!({ "kind": "renew-provider" }),
    ];
    assert_eq!(updater.operations(), expected);
    std::fs::remove_dir_all(root).expect("removed");
}

/// The people of an installation of the office door: who has them, and a file that nobody can read.
#[test]
fn idp_1_1_prc_7_6_prc_7_12_case_17j_the_people_are_those_of_the_bundled_provider_alone() {
    let root = folder("people-opened");
    let layout = Layout::linux(&root);
    let office = Office {
        services: Services {
            layout: layout.clone(),
            manager: Arc::new(SimulatedServices::new(Power::default())),
        },
        updater: Heard::new(|_| Ok(done())),
    };
    let state = SimulatedDisk::new();
    let open = |text: &str| {
        let clock = Arc::new(ManualClock::at(callers::now()));
        Opened::open(Some(Places {
            configuration: Configuration::parse(text.as_bytes()).expect("a configuration"),
            office: office.clone(),
            issuing: Heard::new(|_| Err(ornis_local_call::CallError::Absent)),
            clock: clock.clone(),
            monotonic: clock,
            randomness: Arc::new(SystemRandomness),
            state: Arc::new(state.clone()),
        }))
    };
    let company = "[identity]\npath = \"company\"\nissuer = \"https://login.example.com\"\n";
    for (text, has_people) in [
        (callers::FOR_OTHERS.to_owned(), true),
        (callers::FOR_ITSELF.to_owned(), true),
        (String::new(), false),
        (format!("{}{company}", callers::FOR_OTHERS), false),
    ] {
        let opened = open(&text).unwrap_or_else(|error| panic!("{text}: {error:?}"));
        assert_eq!(opened.assistants().is_some(), has_people, "{text}");
    }
    assert!(Opened::open(None).is_ok_and(|opened| opened.assistants().is_none()));
    let name = FileName::new("people.json").expect("a name");
    let example = include_str!("../../ornis-access/contract/examples/people-1.json");
    let other_role = example.replacen("administrator", "owner", 1);
    // Of another version, cut short, and with a person of a role that does not exist.
    for damaged in ["{\"version\":2}", &example[..example.len() / 2], other_role.as_str()] {
        state.write(&name, damaged.as_bytes()).expect("written");
        let opened = open(callers::FOR_OTHERS).err();
        assert_eq!(opened, Some(IdentityError::Unknown("people.json")));
        assert_eq!(
            state.read(&name).expect("readable").as_deref(),
            Some(damaged.as_bytes())
        );
    }
    std::fs::remove_dir_all(root).expect("removed");
}
