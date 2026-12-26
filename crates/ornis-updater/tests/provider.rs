//! The bundled provider in the hands of the updater: on, off, its secrets and its new folder (PRC-5.2,
//! operations 9 and 11), with a cut and a failure at every step (ARC-4.4).
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

mod support;

use ornis_module::{Owner, ProviderPlace, own_secret, provider_folders, provider_secret};
use ornis_services::{Phase, ServiceManager, Status, SystemFault};
use ornis_updater::RENEWAL_FILE;
use serde_json::{Value, json};
use std::path::PathBuf;
use support::{FixedSource, World};

const OLD: &str = "the data";

/// A computer whose row brings the provider.
fn world(test: &str) -> World {
    let world = World::new(test);
    world.rows.bring_the_provider();
    let installed = world.updater().install(support::task(), &FixedSource::new());
    installed.expect("installed");
    world
}

/// The same, with the provider on, stopped, and with data.
fn on(test: &str) -> World {
    let world = world(test);
    turn(&world, true);
    world.ground.hold(current(&world), OLD);
    world
}

fn turn(world: &World, on: bool) {
    assert_eq!(world.ask(&json!({ "kind": "provider", "on": on }))["outcome"], "done");
}

fn renew(world: &World) -> Value {
    world.ask(&json!({ "kind": "renew-provider" }))
}

fn current(world: &World) -> PathBuf {
    world.layout().provider_place(ProviderPlace::Current)
}

/// Whether the folders of the provider are those of one that is on and has nothing to settle.
fn is_whole(world: &World) -> bool {
    let folders = world.ground.folders();
    let has = |place| folders.contains(&world.layout().provider_place(place));
    has(ProviderPlace::Current) && has(ProviderPlace::New) && !has(ProviderPlace::Old)
}

/// Case 5 of `identity-provider.md`.
#[test]
fn idp_4_2_case_5_a_provider_that_is_off_has_its_program_its_account_and_nothing_else() {
    let world = world("off");
    let of_it =
        |path: &PathBuf| path.ends_with("provider") || path.parent().is_some_and(|parent| parent.ends_with("provider"));
    assert!(!world.ground.folders().iter().any(of_it) && !world.ground.secrets().keys().any(of_it));
    assert!(
        world
            .manager
            .installed()
            .iter()
            .any(|service| service.name == Owner::Provider.service())
    );
    assert_eq!(world.kept("installed.json").expect("a file")["provider"], false);
    // Its secrets, its leaf and its folder are of nobody.
    let secret = json!({ "kind": "write-secret", "module": "provider", "secret": { "kind": "given", "key": provider_secret::PREPARATION_KEY, "value": "k" } });
    assert_eq!(world.ask(&secret)["reason"], "unknown");
    assert_eq!(renew(&world)["reason"], "unknown");

    turn(&world, true);
    let folders = world.ground.folders();
    assert!(
        provider_folders(&world.layout())
            .iter()
            .all(|folder| folders.contains(&folder.path))
    );
    let key = world.layout().provider_secret(provider_secret::ENCRYPTION_KEY);
    let made = world.ground.secrets().get(&key).expect("its key").clone();
    assert_eq!((made.0, made.1.len()), (Owner::Provider, 64));
    // Again: the key of its data is never another.
    turn(&world, true);
    assert_eq!(world.ground.secrets().get(&key), Some(&made));

    turn(&world, false);
    assert!(!world.ground.folders().iter().any(of_it) && !world.ground.secrets().contains_key(&key));
    turn(&world, false);
}

#[test]
fn idp_4_2_idp_4_6_the_provider_is_that_of_the_row_and_none_without_it() {
    let world = World::installed("without");
    let answer = world.ask(&json!({ "kind": "provider", "on": true }));
    assert_eq!(
        (&answer["outcome"], &answer["reason"]),
        (&json!("refused"), &json!("unknown"))
    );
    assert_eq!(world.kept("installed.json").expect("a file")["provider"], false);
}

#[test]
fn idp_4_4_the_key_of_a_preparation_is_written_and_taken_away_and_never_answered() {
    let world = on("key");
    let ask = |value: Value| {
        let secret = json!({ "kind": "given", "key": provider_secret::PREPARATION_KEY, "value": value });
        world.ask(&json!({ "kind": "write-secret", "module": "provider", "secret": secret }))
    };
    let place = world.layout().provider_secret(provider_secret::PREPARATION_KEY);
    let answer = ask(json!("the-key-of-this-run"));
    assert_eq!(answer["outcome"], "done");
    assert_eq!(world.ground.secrets()[&place].1, b"the-key-of-this-run");
    assert!(!format!("{answer} {:?}", world.log.lines()).contains("the-key-of-this-run"));
    for _ in 0..2 {
        assert_eq!(ask(Value::Null)["outcome"], "done");
        assert!(!world.ground.secrets().contains_key(&place));
    }
    // Only that one: neither the key of its data, nor the same for a module.
    let generated = json!({ "kind": "generated", "key": provider_secret::ENCRYPTION_KEY });
    let answer = world.ask(&json!({ "kind": "write-secret", "module": "provider", "secret": generated }));
    assert_eq!(answer["reason"], "unknown");
    let own = |key: &str| {
        let secret = json!({ "kind": "given", "key": key, "value": "v" });
        world.ask(&json!({ "kind": "write-secret", "module": "ornis", "secret": secret }))
    };
    for key in own_secret::ALL {
        assert_eq!(own(key)["outcome"], "done");
    }
    for key in [
        "console.tls.key",
        "../provider/provider.encryption-key",
        provider_secret::PREPARATION_KEY,
        "",
    ] {
        assert_eq!(own(key)["reason"], "unknown", "{key}");
    }
    let module = json!({ "kind": "given", "key": provider_secret::PREPARATION_KEY, "value": "k" });
    let answer = world.ask(&json!({ "kind": "write-secret", "module": "accipiter", "secret": module }));
    assert_eq!(answer["reason"], "unknown");
}

#[test]
fn net_2_7_the_provider_has_its_leaf_and_the_authorities_that_it_trusts() {
    let world = on("leaf");
    let root = support::network::authority().root.pem();
    let prepared = world.ask(&support::network::address(Some(root), &[8443]));
    assert_eq!(prepared["outcome"], "done");
    let leaf = json!({ "kind": "leaf", "again": false });
    let answer = world.ask(&json!({ "kind": "write-secret", "module": "provider", "secret": leaf }));
    assert_eq!(answer["outcome"], "done");
    let secrets = world.ground.secrets();
    let content = |name| secrets[&world.layout().provider_secret(name)].1.clone();
    // The fixture has the line ends of its system, and what is written those of every one (DLV-2).
    let root = root.replace("\r\n", "\n");
    assert_eq!(content(provider_secret::AUTHORITIES), root.as_bytes());
    assert!(!content(provider_secret::CERTIFICATE).is_empty() && !content(provider_secret::CERTIFICATE_KEY).is_empty());
}

/// Case 5q.
#[test]
fn prc_5_2_idp_4_7_case_5q_the_provider_starts_from_a_new_folder() {
    let world = on("renewed");
    assert_eq!(renew(&world)["outcome"], "done");
    let ran: Vec<String> = world.manager.ran().iter().map(ToString::to_string).collect();
    assert_eq!(ran, ["ornis-provider-export", "ornis-provider-import"]);
    assert!(is_whole(&world));
    // The one in use is the new one, no copy is left, and the provider runs.
    assert_eq!(world.ground.held(&current(&world)), None);
    let status = world.manager.status(&Owner::Provider.service()).expect("known");
    assert_eq!(status.phase, Phase::Running);
    assert!(world.kept(RENEWAL_FILE).is_none());
    // It runs now: another renewal would take the folder from under it.
    let answer = renew(&world);
    assert_eq!(
        (&answer["outcome"], &answer["reason"]),
        (&json!("refused"), &json!("provider-runs"))
    );
    for phase in [Phase::Starting, Phase::Running] {
        let status = Status { phase, exit: None };
        world.manager.becomes(
            &Owner::Provider.service(),
            Status {
                phase: Phase::Stopped,
                exit: None,
            },
        );
        world.manager.becomes(&Owner::Provider.command("import"), status);
        assert_eq!(renew(&world)["reason"], "provider-runs");
    }
    // It failed, and the system is about to start it again by itself.
    let failed = Status {
        phase: Phase::Failed,
        exit: Some(1),
    };
    world.manager.becomes(&Owner::Provider.command("import"), failed);
    world.manager.starts_again(&[Owner::Provider.command("import")]);
    assert_eq!(renew(&world)["reason"], "provider-runs");
    world.manager.starts_again(&[]);
    assert_eq!(renew(&world)["outcome"], "done");
}

#[test]
fn prc_5_2_without_room_for_the_copy_nothing_changes() {
    let world = on("room");
    *world.computer.free.lock().expect("a lock") = Some(1_000);
    let answer = renew(&world);
    assert_eq!(
        (&answer["outcome"], &answer["reason"]),
        (&json!("refused"), &json!("space"))
    );
    assert_eq!(world.ground.held(&current(&world)).as_deref(), Some(OLD));
    assert!(world.manager.ran().is_empty());
}

/// Case 5r, seen from here: the provider ends again, or one of its two copies fails.
#[test]
fn prc_5_2_case_5r_what_fails_gives_the_old_folder_back() {
    let world = on("failed");
    let provider = Owner::Provider;
    for (service, reason) in [
        (provider.command("export"), "system"),
        (provider.command("import"), "system"),
        (provider.service(), "provider-silent"),
    ] {
        world.manager.fail(&service, true);
        assert_eq!(renew(&world)["reason"], reason, "{service}");
        world.manager.fail(&service, false);
        assert_eq!(world.ground.held(&current(&world)).as_deref(), Some(OLD), "{service}");
        assert!(is_whole(&world) && world.kept(RENEWAL_FILE).is_none());
    }
    assert_eq!(renew(&world)["outcome"], "done");
}

/// Case 22n of `processes.md`, as the updater sees it.
#[test]
fn prc_5_2_case_22n_a_cut_or_a_failure_at_every_step_leaves_one_whole_folder() {
    for fault in [
        SystemFault::CutBefore,
        SystemFault::CutAfter,
        SystemFault::Fail,
        SystemFault::FailAfter,
    ] {
        let mut last = 0;
        for call in 0.. {
            let world = on("cut");
            let before = world.power.calls();
            world.power.fault_at(call, fault);
            let answer = renew(&world);
            let calls = world.power.calls() - before;
            if calls <= call {
                assert_eq!(answer["outcome"], "done");
                last = call;
                break;
            }
            world.power.start_again();
            world.manager.start_again();
            // The next start of the computer settles it, also when that is cut in its turn.
            for again in 0..3 {
                world.power.fault_at(again, SystemFault::CutAfter);
                let _cut = world.updater().start(&FixedSource::new());
                world.power.start_again();
            }
            world.updater().start(&FixedSource::new()).expect("settled");
            assert!(is_whole(&world), "{fault:?} {call}");
            assert!(world.kept(RENEWAL_FILE).is_none());
            let held = world.ground.held(&current(&world));
            assert!(held.is_none() || held.as_deref() == Some(OLD));
            if answer["outcome"] == "done" {
                assert_eq!(held, None, "{fault:?} {call}: what was said is what is there");
            }
        }
        assert!(last > 12, "every step was reached: {last}");
    }
}

#[test]
fn prc_5_2_an_uninstallation_leaves_nothing_of_the_provider() {
    let world = on("gone");
    assert_eq!(world.uninstall()["outcome"], "done");
    assert!(world.is_bare());
}
