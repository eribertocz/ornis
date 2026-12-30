//! What a module that was taken over, or a cut, may leave: nothing of it stops the others, passes the limits or gives a
//! part of a stream for a whole one.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_backup::BackupError;
use ornis_backup_helper::Refusal;
use ornis_durable::{FileName, SimulatedDisk, replace};
use ornis_findings::Module;
use ornis_module::Owner;
use ornis_updater_files::Kept;
use serde_json::json;
use std::io::ErrorKind;
use std::sync::Arc;
use support::simulated::Thing;
use support::{ACCIPITER, CEYX, Pipe, TASK, World, sheets, updater_files};

const MENURA: Owner = Owner::Module(Module::Menura);

/// What a cut left in the exchange folder of each owner is still there.
fn left(world: &World) -> Vec<Owner> {
    let is_left = |owner: &Owner| !world.places.held(&world.layout.exchange(*owner)).is_empty();
    [ACCIPITER, CEYX, MENURA, Owner::Provider]
        .into_iter()
        .filter(is_left)
        .collect()
}

fn leave(world: &World, owners: &[Owner]) {
    for owner in owners {
        let copy = Thing::File(b"decrypted".to_vec());
        world.places.put(&world.layout.exchange(*owner), "copy", copy);
    }
}

#[test]
fn prc_5_9_case_19f_only_a_missing_file_says_that_nothing_is_installed() {
    // Nothing is installed: the folders of others, if there is one, are not touched.
    let nothing = World::with(sheets(), Kept::new(Arc::new(SimulatedDisk::new())), 0);
    assert_eq!(nothing.helper.start(), Ok(()));
    // The file is damaged: what a cut left goes from every folder, and the log does not say that it is done.
    let disk = SimulatedDisk::new();
    let name = FileName::new("installed.json").expect("a name");
    replace(&disk, &name, b"{").expect("written");
    let damaged = World::with(sheets(), Kept::new(Arc::new(disk)), 0);
    let every_one = [ACCIPITER, CEYX, MENURA, Owner::Provider];
    leave(&damaged, &every_one);
    assert!(matches!(damaged.helper.start(), Err(Refusal::Kept(_))));
    assert_eq!(left(&damaged), []);
    assert!(damaged.log.lines().iter().all(|line| !line.message.contains("done")));
    // The same when the sheets of the row cannot be read.
    let without = World::with(sheets(), updater_files_of("0.9.0"), 0);
    leave(&without, &every_one);
    assert_eq!(without.helper.start(), Err(Refusal::Row));
    assert_eq!(left(&without), []);
}

/// The files of the updater, which name a row that no program has.
fn updater_files_of(row: &str) -> Kept {
    let kept = updater_files();
    let mut installed = kept.installed().expect("read").expect("installed");
    row.clone_into(&mut installed.row);
    kept.write_installed(&installed).expect("kept");
    kept
}

#[test]
fn prc_5_9_a_folder_that_its_module_holds_is_of_that_module_alone() {
    let world = World::new();
    let _key = world.first_key();
    leave(&world, &[ACCIPITER, CEYX, MENURA]);
    world.places.hold(&world.layout.exchange(ACCIPITER));
    let busy = BackupError::System(ErrorKind::ResourceBusy);
    assert_eq!(world.helper.start(), Err(Refusal::Exchange("accipiter".into(), busy)));
    assert_eq!(left(&world), [ACCIPITER], "every other one is empty");
    for (kind, module, outcome) in [
        ("empty", "accipiter", "failed"),
        ("empty", "ceyx", "done"),
        ("copy", "ceyx", "done"),
    ] {
        let answer = world.ask(&json!({ "kind": kind, "module": module }));
        assert_eq!(answer["outcome"], outcome, "{answer}");
        if outcome == "failed" {
            assert_eq!(
                (&answer["item"], &answer["code"]),
                (&json!(module), &json!("ORN_BKP_INCOMPLETE"))
            );
        }
    }
}

#[test]
fn bkp_1_5_a_copy_that_does_not_fit_is_refused_before_anything_is_written() {
    let world = World::new();
    // What the durable places have is more than this.
    world.places.fill_up_after(20);
    let answer = world.ask(&json!({ "kind": "copy", "module": "ceyx" }));
    assert_eq!(
        (&answer["outcome"], &answer["item"]),
        (&json!("failed"), &json!("ceyx"))
    );
    assert!(!world.places.is_closed(&world.layout.exchange(CEYX)));
}

#[test]
fn arc_1_3_a_stream_without_its_last_piece_was_cut_and_nothing_of_it_is_used() {
    let world = World::new();
    let _key = world.first_key();
    let (backup, _) = world.backup();
    world.ask(&json!({ "kind": "clear" }));
    let read = |kind: &str, is_cut: bool| {
        let mut pipe = Pipe {
            gives: backup.clone(),
            is_cut,
            ..Pipe::default()
        };
        world.ask_as(TASK, &json!({ "kind": kind, "recovery": null }), &mut pipe)
    };
    // Every byte came, but not the piece that says so.
    assert_eq!(read("check", true)["outcome"], "failed");
    assert_eq!(read("open", false)["reason"], "not-checked");
    assert_eq!(read("check", false)["outcome"], "done");
    assert_eq!(read("open", true)["outcome"], "failed");
    assert_eq!(left(&world), []);
    assert_eq!(read("open", false)["outcome"], "done");
}

#[test]
fn bkp_2_10_case_6k_a_module_with_more_files_than_a_manifest_names_is_named() {
    let world = World::new();
    let _key = world.first_key();
    // Long names reach the limit with fewer files.
    let long = vec!["a".repeat(250); 15].join("/");
    for number in 0..18_000 {
        let path = format!("{number:05}/{long}");
        world
            .places
            .put(&world.layout.exchange(ACCIPITER), &path, Thing::EmptyFolder);
    }
    let answer = world.ask(&json!({ "kind": "backup" }));
    assert_eq!(
        (&answer["outcome"], &answer["code"], &answer["item"]),
        (&json!("failed"), &json!("ORN_BKP_INCOMPLETE"), &json!("accipiter"))
    );
}

/// The first failure is the one that a person has to read; that of the cleaning after it is in the log.
#[test]
fn prc_5_9_when_the_cleaning_fails_too_the_answer_is_the_first_failure() {
    let world = World::new();
    let state = world.layout.state(CEYX).join("boards");
    world.places.put(&state, "planted", Thing::Hostile);
    world.places.hold_after_the_next(&world.layout.exchange(CEYX));
    let answer = world.ask(&json!({ "kind": "copy", "module": "ceyx" }));
    assert_eq!(
        (&answer["reason"], &answer["item"]),
        (&json!("content"), &json!("planted"))
    );
    let lines = world.log.lines();
    assert!(
        lines
            .iter()
            .any(|line| line.message.contains("clean") && line.message.contains("ceyx"))
    );
}
