//! Putting a backup in its place and bringing back what was before (BKP-5.7, BKP-5.11), against folders in memory.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_module::Owner;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use support::simulated::Thing;
use support::{ACCIPITER, CEYX, NOW, OTHER_TASK, Pipe, TASK, World, sheets, updater_files};

/// What every folder has, but the exchange folders, which are only a way.
type Everything = (BTreeMap<PathBuf, BTreeMap<String, Thing>>, String);

/// An installation, whose first start ended when `is_complete`, and the task that restores.
struct Restored {
    world: World,
}

impl Restored {
    fn new(is_complete: bool, first: u8) -> Self {
        let updater = updater_files();
        let installed = updater.installed().expect("read").expect("one");
        updater
            .write_installed(&ornis_updater_files::Installed {
                complete: is_complete,
                ..installed
            })
            .expect("kept");
        Self {
            world: World::with(sheets(), updater, first),
        }
    }

    fn put(&self, folder: PathBuf, path: &str, text: &str) {
        self.world
            .places
            .put(&folder, path, Thing::File(text.as_bytes().to_vec()));
    }

    fn text(&self, folder: PathBuf, path: &str) -> Option<String> {
        match self.world.places.held(&folder).get(path) {
            Some(Thing::File(bytes)) => Some(String::from_utf8(bytes.clone()).expect("text")),
            _ => None,
        }
    }

    /// A backup of now, with the keys of the helper as they are, and its check code.
    fn backup(&self) -> (Vec<u8>, String) {
        self.put(
            self.world.layout.secrets(Owner::BackupHelper),
            "keys.json",
            &self.world.kept_text(),
        );
        self.put(
            self.world.layout.exchange(ACCIPITER),
            "audit.db",
            "what its command wrote",
        );
        let (bytes, answer) = self.world.backup();
        assert_eq!(answer["outcome"], "done", "{answer}");
        self.world.ask(&json!({ "kind": "clear" }));
        (bytes, answer["fingerprint"].as_str().expect("a check code").to_owned())
    }

    /// What a working day changes in every folder.
    fn work(&self) {
        let layout = &self.world.layout;
        let ornis = Owner::Ornis;
        self.put(layout.state(ornis), "people.json", "the people of Tuesday");
        self.put(layout.state(ornis), "orders.json", "new on Tuesday");
        self.put(layout.state(ornis), "backups.json", "the list of Tuesday");
        self.put(layout.state(ornis), "stamps.jsonl", "the stamps of Tuesday");
        self.put(layout.secrets(ornis), "login-codes.json", "codes of Tuesday");
        self.put(layout.secrets(ACCIPITER), "session.key", "SECRET of Tuesday");
        self.put(layout.secrets(ACCIPITER), "client.key", "NEW SECRET of Tuesday");
        self.put(
            layout.secrets(Owner::IssuingHelper),
            "authority.json",
            "the authority of Tuesday",
        );
        let boards = layout.state(CEYX).join("boards");
        self.put(boards.clone(), "a.txt", "changed");
        self.put(boards, "new.txt", "new");
        self.put(layout.state(CEYX).join("cache"), "big", "computed on Tuesday");
        self.put(layout.configuration(CEYX), "ceyx.toml", "written on Tuesday");
    }

    fn send(&self, task: &str, operation: Value, file: &[u8]) -> (Value, Vec<u8>) {
        let mut pipe = Pipe {
            gives: file.to_vec(),
            ..Pipe::default()
        };
        let answer = self.world.ask_as(task, &operation, &mut pipe);
        (answer, pipe.sent)
    }

    fn check(&self, file: &[u8], recovery: Option<&str>, code: Option<&str>) -> Value {
        let operation = json!({ "kind": "check-restore", "recovery": recovery, "fingerprint": code });
        self.send(TASK, operation, file).0
    }

    /// Every step after the check, as `ornis` asks for them; the first answer that is not "done".
    fn restore(&self, file: &[u8]) -> Result<Value, Value> {
        let done = |answer: Value| {
            if answer["outcome"] == "done" {
                Ok(answer)
            } else {
                Err(answer)
            }
        };
        done(self.world.ask(&json!({ "kind": "begin-restore" })))?;
        let put = done(self.send(TASK, json!({ "kind": "put-restored", "lost": [] }), file).0)?;
        for module in ["menura", "accipiter", "ceyx"] {
            done(self.world.ask(&json!({ "kind": "place-restored", "module": module })))?;
        }
        Ok(put)
    }

    fn everything(&self) -> Everything {
        let exchanges = self.world.layout.exchanges();
        let mut folders = self.world.places.all();
        folders.retain(|path, held| !path.starts_with(&exchanges) && !held.is_empty());
        (folders, self.world.kept_text())
    }

    /// Whether the helper keeps anything of a restore.
    fn has_begun(&self) -> bool {
        use ornis_durable::Disk;
        let files = self.world.kept.files().expect("read");
        files
            .iter()
            .any(|(name, _)| ["restore.json", "before.json"].contains(&name.as_str()))
    }
}

fn done(answer: &Value) {
    assert_eq!(answer["outcome"], "done", "{answer}");
}

/// BKP-5.11: over an installation, what the helpers hold, the evidence and the task stay byte for byte.
#[test]
fn bkp_5_11_over_an_installation_the_state_goes_back_and_the_keys_and_the_evidence_stay() {
    let own = Restored::new(true, 0);
    let monday = own.world.first_key();
    let (file, _) = own.backup();
    let before = own.everything();
    own.work();
    // The recovery key is another one since Tuesday: the file opens with that of Monday, which is then forgotten.
    let made = own
        .world
        .ask(&json!({ "kind": "make-recovery-key", "recovery": monday.expose().to_string() }));
    done(&made);
    done(&own.world.ask(&json!({ "kind": "confirm-recovery-key" })));
    let tuesday = own.everything();
    assert_ne!(before, tuesday);
    done(&own.check(&file, Some(&monday.expose()), None));
    assert_eq!(own.everything(), tuesday, "the check changes nothing");
    let put = own.restore(&file).expect("restored");
    assert_eq!(put["from_backup"], json!([]));
    let layout = &own.world.layout;
    let ornis = Owner::Ornis;
    for (folder, path, text) in [
        (layout.state(ornis), "people.json", Some("people.json")),
        (layout.state(ornis), "orders.json", None),
        (layout.state(ornis), "backups.json", Some("the list of Tuesday")),
        (layout.state(ornis), "stamps.jsonl", Some("the stamps of Tuesday")),
        (layout.state(ornis), "record.jsonl", Some("record.jsonl")),
        (layout.state(ornis), "task.json", Some("task.json")),
        (layout.secrets(ornis), "login-codes.json", Some("SECRET-OF-ORNIS")),
        (layout.secrets(ACCIPITER), "session.key", Some("SECRET-OF-ACCIPITER")),
        (layout.secrets(ACCIPITER), "client.key", None),
        (
            layout.secrets(Owner::IssuingHelper),
            "authority.json",
            Some("the authority of Tuesday"),
        ),
        (layout.state(CEYX).join("boards"), "a.txt", Some("before the folder")),
        (layout.state(CEYX).join("boards"), "a/b.txt", Some("board")),
        (layout.state(CEYX).join("boards"), "new.txt", None),
        (layout.state(CEYX).join("cache"), "big", None),
        (layout.configuration(CEYX), "ceyx.toml", Some("its own")),
        // What `ornis` and the command of the module still have to take.
        (layout.exchange(ornis), "ornis.toml", Some("language = 'es'")),
        (layout.exchange(ornis), "record-head.json", Some("its head")),
        (layout.exchange(ACCIPITER), "audit.db", Some("what its command wrote")),
    ] {
        let found = own.text(folder.clone(), path);
        assert_eq!(found.as_deref(), text, "{} {path}", folder.display());
    }
    assert_eq!(own.world.kept_text(), tuesday.1, "the keys of now");
    // The services opened: nothing of Tuesday is left beside.
    done(&own.world.ask(&json!({ "kind": "settle-restore" })));
    assert!(!own.has_begun());
    let left = own.everything().0.into_keys();
    assert!(
        left.into_iter()
            .all(|path| !path.to_string_lossy().contains(".before-"))
    );
    done(&own.world.ask(&json!({ "kind": "undo-restore" })));
    assert_eq!(
        own.text(layout.state(ornis), "people.json").as_deref(),
        Some("people.json")
    );
}

/// BKP-5.11: what of now cannot be read comes from the file, and is named.
#[test]
fn bkp_5_11_an_authority_that_cannot_be_read_comes_from_the_file_and_is_named() {
    use std::sync::atomic::Ordering;
    let own = Restored::new(true, 0);
    let key = own.world.first_key();
    let (file, _) = own.backup();
    own.work();
    let before = own.everything();
    own.world.is_authority_lost.store(true, Ordering::SeqCst);
    done(&own.check(&file, Some(&key.expose()), None));
    let put = own.restore(&file).expect("restored");
    assert_eq!(put["from_backup"], json!(["issuing-helper"]));
    let of_authority = || own.text(own.world.layout.secrets(Owner::IssuingHelper), "authority.json");
    assert_ne!(of_authority().as_deref(), Some("the authority of Tuesday"));
    // It works again now, and what was done is what is undone.
    own.world.is_authority_lost.store(false, Ordering::SeqCst);
    done(&own.world.ask(&json!({ "kind": "undo-restore" })));
    assert_eq!(own.everything(), before);
    // One that does not answer is not one that is damaged: nothing is supposed of it.
    done(&own.check(&file, Some(&key.expose()), None));
    let put = own.restore(&file).expect("restored");
    assert_eq!(put["from_backup"], json!([]));
    assert_eq!(of_authority().as_deref(), Some("the authority of Tuesday"));
}

/// Case 20: where there is no installation everything comes from the file, its keys too.
#[test]
fn bkp_5_7_and_bkp_5_11_case_20_an_empty_computer_takes_the_keys_of_the_file() {
    let (old, new) = (Restored::new(true, 0), Restored::new(false, 100));
    let key = old.world.first_key();
    let (file, code) = old.backup();
    new.work();
    let _of_the_first_start = new.world.first_key();
    let before = new.everything();
    // The check code is typed, and has to be that of the backup.
    for (recovery, code, expected) in [
        (
            Some(new.world.first_key_again()),
            Some(code.as_str()),
            "ORN_BKP_KEY_WRONG",
        ),
        (Some(key.expose().to_string()), None, "ORN_BKP_SIGNATURE_INVALID"),
        (Some(key.expose().to_string()), Some("00"), "ORN_BKP_SIGNATURE_INVALID"),
        (None, Some(code.as_str()), "ORN_BKP_KEY_WRONG"),
    ] {
        let answer = new.check(&file, recovery.as_deref(), code);
        assert_eq!(
            (&answer["outcome"], &answer["code"]),
            (&json!("refused"), &json!(expected))
        );
        assert_eq!(
            new.world.ask(&json!({ "kind": "begin-restore" }))["reason"],
            "not-checked"
        );
    }
    assert_eq!(new.everything(), before);
    done(&new.check(&file, Some(&key.expose()), Some(&code)));
    new.restore(&file).expect("restored");
    assert_eq!(new.world.kept_text(), old.world.kept_text());
    let layout = &new.world.layout;
    assert_eq!(
        new.text(layout.secrets(Owner::IssuingHelper), "authority.json")
            .as_deref(),
        Some("SECRET-OF-THE-ISSUER")
    );
    assert_eq!(new.text(layout.state(Owner::Ornis), "stamps.jsonl"), None);
    done(&new.world.ask(&json!({ "kind": "undo-restore" })));
    assert_eq!(
        new.everything(),
        before,
        "what was written is gone, and the first start can begin again"
    );
}

/// A cut takes the memory of the helper, and the start empties the exchange folders: the restore goes on without any key.
#[test]
fn bkp_5_7_after_a_cut_the_restore_goes_on_without_the_key_that_a_person_typed() {
    let own = Restored::new(true, 0);
    let key = own.world.first_key();
    let (file, _) = own.backup();
    own.work();
    let tuesday = own.everything();
    done(&own.check(&file, Some(&key.expose()), None));
    own.restore(&file).expect("restored");
    let restored = own.everything();
    let again = Restored {
        world: own.world.start_again(),
    };
    let put = json!({ "kind": "put-restored", "lost": [] });
    assert_eq!(again.send(TASK, put, &file).0["reason"], "not-checked");
    // Another good backup of the same installation is not the one that was begun.
    let (other, _) = again.backup();
    assert_ne!(again.check(&other, None, None)["outcome"], "done");
    done(&again.check(&file, None, None));
    // Another task has nothing of it.
    let check = json!({ "kind": "check-restore", "recovery": "", "fingerprint": null });
    assert_eq!(again.send(OTHER_TASK, check, &file).0["code"], "ORN_BKP_KEY_WRONG");
    done(&again.check(&file, None, None));
    again.restore(&file).expect("restored again");
    let mut now = again.everything();
    now.0.remove(&again.world.layout.secrets(Owner::BackupHelper));
    let mut expected = restored;
    expected.0.remove(&again.world.layout.secrets(Owner::BackupHelper));
    assert_eq!(now, expected);
    done(&again.world.ask(&json!({ "kind": "undo-restore" })));
    let mut back = again.everything();
    let mut expected = tuesday;
    back.0.remove(&again.world.layout.secrets(Owner::BackupHelper));
    expected.0.remove(&again.world.layout.secrets(Owner::BackupHelper));
    assert_eq!(back, expected);
}

/// Every call to a folder fails once, and the disk fills up at every size: the undo brings back everything, without a key and
/// without room for it.
#[test]
fn bkp_5_7_case_30_and_arc_4_4_a_restore_that_fails_at_any_call_is_undone_whole() {
    for is_over in [true, false] {
        let own = Restored::new(is_over, 0);
        let key = own.world.first_key();
        let (file, code) = own.backup();
        own.work();
        let tuesday = own.everything();
        let mut failures = 0;
        for call in 0..200 {
            done(&own.check(&file, Some(&key.expose()), Some(&code)));
            own.world.places.fail_after(call);
            let restored = own.restore(&file);
            own.world.places.fail_after(usize::MAX);
            done(&own.world.ask(&json!({ "kind": "undo-restore" })));
            assert_eq!(own.everything(), tuesday, "the call {call}: {restored:?}");
            assert!(!own.has_begun());
            if restored.is_ok() {
                break;
            }
            failures += 1;
        }
        assert!(failures > 20, "{failures}");
    }
}

/// The undo is interrupted at every call too, and done again.
#[test]
fn bkp_5_7_an_undo_that_fails_at_any_call_ends_when_it_is_asked_again() {
    let own = Restored::new(true, 0);
    let key = own.world.first_key();
    let (file, _) = own.backup();
    own.work();
    let tuesday = own.everything();
    for call in 0..100 {
        done(&own.check(&file, Some(&key.expose()), None));
        own.restore(&file).expect("restored");
        own.world.places.fail_after(call);
        let first = own.world.ask(&json!({ "kind": "undo-restore" }));
        own.world.places.fail_after(usize::MAX);
        done(&own.world.ask(&json!({ "kind": "undo-restore" })));
        assert_eq!(own.everything(), tuesday, "the call {call}");
        if first["outcome"] == "done" {
            assert!(call > 10, "{call}");
            return;
        }
    }
    unreachable!("it never ends")
}

/// Case 21, and `ORN_BKP_ROW_UNKNOWN` of the acceptance: nothing is changed.
#[test]
fn bkp_5_3_and_bkp_5_7_a_backup_of_another_row_is_refused_and_names_it() {
    let own = Restored::new(true, 0);
    let key = own.world.first_key();
    let keys = support::kept_on(&own.world.kept);
    let keys = keys.keys().expect("read").expect("keys");
    let at = ornis_clock::FixedClock::at_unix_seconds(NOW);
    let about = ornis_backup::About {
        installation: "acme".into(),
        instant: ornis_backup::BackupInstant::of(ornis_clock::Clock::now(&at)),
        row: support::version("0.2.0"),
        platform: ornis_release_files::Platform::LinuxX64,
    };
    let recipients = [&keys.installations[0].recipient(), &keys.recovery];
    let mut writer = ornis_backup::BackupWriter::begin(Vec::new(), recipients, about).expect("begun");
    let kept = own.world.kept_text();
    for part in ["ornis", "record", "authority", "secrets", "provider"] {
        let version = support::version("0.2.0");
        writer.part(part, version, ornis_backup::Method::None).expect("a part");
        if part == "secrets" {
            let bytes = kept.len() as u64;
            writer
                .file("backup-helper/keys.json", bytes, &mut kept.as_bytes())
                .expect("a file");
        }
    }
    let (_, file) = writer.finish(&keys.signings[0]).expect("finished");
    let before = own.everything();
    let answer = own.check(&file, Some(&key.expose()), None);
    assert_eq!(
        (&answer["outcome"], &answer["code"], &answer["item"]),
        (&json!("refused"), &json!("ORN_BKP_ROW_UNKNOWN"), &json!("0.2.0"))
    );
    assert_eq!(
        own.world.ask(&json!({ "kind": "begin-restore" }))["reason"],
        "not-checked"
    );
    assert_eq!(own.everything(), before);
}

/// PRI-6: `ornis` receives the manifest, which names files and holds none, and nothing of what the helper keeps meanwhile is in
/// a backup.
#[test]
fn prc_5_6_and_pri_6_a_restore_tells_ornis_no_secret() {
    let own = Restored::new(true, 0);
    let key = own.world.first_key();
    let (file, _) = own.backup();
    let check = json!({ "kind": "check-restore", "recovery": key.expose().to_string(), "fingerprint": null });
    let (told, manifest) = own.send(TASK, check, &file);
    done(&told);
    let signer = ornis_backup::Signer::parse(told["signer"].as_str().expect("a key")).expect("a signer");
    let signature = told["signature"].as_str().expect("a signature");
    let signature: Vec<u8> = (0..signature.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&signature[at..at + 2], 16).expect("a byte"))
        .collect();
    assert!(
        signer.has_signed(&manifest, &signature),
        "what the updater checks by itself"
    );
    let put = own.restore(&file).expect("restored");
    // An archive that is made meanwhile has nothing of the restore.
    let (archive, _) = own.backup();
    let archive = own.world.read(&archive, &key);
    let secrets = support::paths(archive.manifest(), "secrets");
    assert!(secrets.iter().all(|path| !path.contains("restore")), "{secrets:?}");
    let lines = format!("{:?}", own.world.log.lines());
    let received = [
        told.to_string(),
        put.to_string(),
        lines,
        String::from_utf8(manifest).expect("text"),
    ];
    let file_key = {
        use ornis_durable::Disk;
        let name = ornis_durable::FileName::new("restore.json").expect("a name");
        let kept = own.world.kept.read(&name).expect("read").expect("a restore");
        let kept: Value = serde_json::from_slice(&kept).expect("JSON");
        kept["key"].as_str().expect("a key").to_owned()
    };
    for secret in ["SECRET-OF", &file_key, &key.expose()] {
        assert!(received.iter().all(|text| !text.contains(secret)), "{received:?}");
    }
    let all: Vec<String> = {
        use ornis_durable::Disk;
        let files = own.world.kept.files().expect("read").into_iter();
        let read = |name| own.world.kept.read(&name).expect("read").expect("there");
        files
            .map(|(name, _)| String::from_utf8(read(name)).expect("text"))
            .collect()
    };
    let recovery = key.expose().to_string();
    assert!(
        all.iter().all(|text| !text.contains(&recovery)),
        "the recovery key is kept nowhere"
    );
}

/// BKP-5.13: a damaged authority is named, and left out only when that is asked.
#[test]
fn bkp_5_13_what_cannot_be_read_is_named_and_left_out_when_it_is_asked() {
    use std::sync::atomic::Ordering;
    let own = Restored::new(true, 0);
    let key = own.world.first_key();
    let _whole = own.backup();
    own.world.is_authority_lost.store(true, Ordering::SeqCst);
    let copy = |module: &str| done(&own.world.ask(&json!({ "kind": "copy", "module": module })));
    let left = || {
        own.put(
            own.world.layout.exchange(ACCIPITER),
            "audit.db",
            "what its command wrote",
        )
    };
    copy("ceyx");
    left();
    let refused = own.world.ask(&json!({ "kind": "backup" }));
    assert_eq!(
        (&refused["outcome"], &refused["item"]),
        (&json!("failed"), &json!("authority"))
    );
    copy("ceyx");
    left();
    let asked = json!({ "kind": "backup", "without": ["authority", "accipiter"] });
    let (made, file) = own.send(TASK, asked, &[]);
    done(&made);
    let checked = own.world.read(&file, &key);
    let parts: Vec<&str> = checked.manifest().parts.iter().map(|part| part.name.as_str()).collect();
    assert!(
        !parts.contains(&"authority") && !parts.contains(&"accipiter"),
        "{parts:?}"
    );
    assert!(
        ["ornis", "record", "secrets", "ceyx"]
            .iter()
            .all(|part| parts.contains(part)),
        "{parts:?}"
    );
}

/// Case 36: over an installation, what could not be read is as it was after an undo, and is named again after a cut.
#[test]
fn bkp_5_7_case_36_what_could_not_be_read_comes_back_byte_for_byte() {
    use ornis_durable::Disk;
    let own = Restored::new(true, 0);
    let key = own.world.first_key();
    let state = own.world.layout.state(Owner::Ornis);
    own.put(state.clone(), "backups.json", "the list of Monday");
    own.put(state.clone(), "stamps.jsonl", "the stamps of Monday");
    let (file, _) = own.backup();
    own.work();
    let keys = ornis_durable::FileName::new("keys.json").expect("a name");
    own.world.kept.write(&keys, b"{ damaged keys").expect("written");
    let before = own.everything();
    done(&own.check(&file, Some(&key.expose()), None));
    done(&own.world.ask(&json!({ "kind": "begin-restore" })));
    let put = |lost: Value| {
        let operation = json!({ "kind": "put-restored", "lost": lost });
        let (put, _) = own.send(TASK, operation, &file);
        done(&put);
        put["from_backup"].clone()
    };
    let named = json!(["backups.json", "backup-helper"]);
    assert_eq!(put(json!(["backups.json"])), named);
    // After a cut it can be read again: it is that of the backup.
    assert_eq!(put(json!([])), named);
    let now = |name: &str| own.text(state.clone(), name);
    assert_eq!(now("backups.json").as_deref(), Some("the list of Monday"));
    assert_eq!(now("stamps.jsonl").as_deref(), Some("the stamps of Tuesday"));
    assert_ne!(own.world.kept_text(), before.1);
    done(&own.world.ask(&json!({ "kind": "undo-restore" })));
    assert_eq!(own.everything(), before);
}

/// Case 36: a file without a part of its row is refused before anything changes, whoever chooses it.
#[test]
fn bkp_5_13_case_36_a_partial_archive_is_never_restored() {
    let own = Restored::new(true, 0);
    let _key = own.world.first_key();
    let _whole = own.backup();
    for part in ["authority", "provider", "accipiter"] {
        done(&own.world.ask(&json!({ "kind": "copy", "module": "ceyx" })));
        own.put(
            own.world.layout.exchange(ACCIPITER),
            "audit.db",
            "what its command wrote",
        );
        let (made, file) = own.send(TASK, json!({ "kind": "backup", "without": [part] }), &[]);
        done(&made);
        let before = own.everything();
        let answer = own.check(&file, None, None);
        assert_eq!(
            (&answer["outcome"], &answer["code"], &answer["item"]),
            (&json!("failed"), &json!("ORN_BKP_INCOMPLETE"), &json!(part))
        );
        let begun = own.world.ask(&json!({ "kind": "begin-restore" }));
        assert_eq!(begun["reason"], "not-checked");
        assert_eq!(own.everything(), before);
    }
}
