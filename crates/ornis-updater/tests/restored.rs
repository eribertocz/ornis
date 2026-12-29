//! Operation 3 of the updater (PRC-5.2): which backup may be restored over the installed row.
#![allow(
    clippy::expect_used,
    reason = "tests: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};
use ornis_backup::Signer;
use ornis_durable::{Disk, FileName};
use ornis_local_call::CallerKind;
use ornis_updater::{INSTALLED_FILE, SIGNING_KEYS_FILE};
use serde_json::{Value, json};
use support::{Given, ROW, World};

const THIS_INSTALLATION: &str = "tejidos";

/// A signing key: only the backup helper makes signatures, so its library gives none.
struct Key(Ed25519KeyPair);

impl Key {
    fn signer(&self) -> Signer {
        let public = self.0.public_key().as_ref();
        let written: String = public.iter().map(|byte| format!("{byte:02x}")).collect();
        Signer::parse(&written).expect("a public key")
    }

    fn sign(&self, bytes: &[u8]) -> Vec<u8> {
        self.0.sign(bytes).as_ref().to_vec()
    }
}

fn key(seed: u8) -> Key {
    Key(Ed25519KeyPair::from_seed_unchecked(&[seed; 32]).expect("a key"))
}

fn manifest(row: &str) -> Vec<u8> {
    let own = ["ornis", "record", "authority", "secrets", "provider"];
    let parts = own.map(|name| json!({ "name": name, "version": row, "method": "none", "files": [] }));
    let manifest = json!({
        "manifest": 1,
        "installation": THIS_INSTALLATION,
        "instant": "2027-01-15T03:00:00Z",
        "row": row,
        "platform": "linux-x86-64",
        "parts": parts,
    });
    manifest.to_string().into_bytes()
}

fn operation(signer: &Signer, signature: &[u8], fingerprint: &str) -> Value {
    let signature: String = signature.iter().map(|byte| format!("{byte:02x}")).collect();
    json!({ "kind": "restore-row", "signer": signer.written(), "signature": signature, "fingerprint": fingerprint })
}

/// What `world` answers to a backup of `row` that `key` signed, when a person typed the check code of `typed`.
fn told(world: &World, caller: CallerKind, row: &str, (key, typed): (&Key, &Key)) -> (Value, Value) {
    let manifest = manifest(row);
    let typed = typed.signer().fingerprint().to_hex();
    let operation = operation(&key.signer(), &key.sign(&manifest), &typed);
    let given = Given {
        bytes: manifest,
        is_cut: false,
    };
    let mut answer = world.ask_with(caller, &operation, given);
    (answer["reason"].take(), answer["code"].take())
}

fn refused(reason: &str, code: &str) -> (Value, Value) {
    (json!(reason), json!(code))
}

fn complete(world: &World) {
    let mut installed = world.kept(INSTALLED_FILE).expect("installed");
    installed["complete"] = json!(true);
    let name = FileName::new(INSTALLED_FILE).expect("a name");
    let bytes = installed.to_string().into_bytes();
    world.disk.disk.write(&name, &bytes).expect("written");
}

#[test]
fn prc_5_2_operation_3_and_bkp_5_1_only_a_manifest_that_an_accepted_key_signed_is_let_in() {
    let world = World::installed("restore-row");
    let calls = world.power.calls();
    let (one, other) = (key(7), key(8));
    let nothing = (Value::Null, Value::Null);
    assert_eq!(told(&world, CallerKind::Account, ROW, (&one, &one)), nothing);
    let wrong = refused("signature", "ORN_BKP_SIGNATURE_INVALID");
    assert_eq!(told(&world, CallerKind::Account, ROW, (&one, &other)), wrong);
    // The signature is of exactly these bytes, and the stream ends with its empty piece.
    let manifest = manifest(ROW);
    let typed = one.signer().fingerprint().to_hex();
    let signed = operation(&one.signer(), &one.sign(&manifest), &typed);
    let given = |bytes: &[u8], is_cut| Given {
        bytes: bytes.to_vec(),
        is_cut,
    };
    for (operation, bytes, is_cut, reason) in [
        (&signed, [&manifest[..], b" "].concat(), false, "signature"),
        (&signed, Vec::new(), false, "signature"),
        (&signed, manifest.clone(), true, "system"),
        (
            &operation(&one.signer(), &other.sign(&manifest), &typed),
            manifest.clone(),
            false,
            "signature",
        ),
        (
            &operation(&one.signer(), &[], &typed),
            manifest.clone(),
            false,
            "signature",
        ),
    ] {
        let answer = world.ask_with(CallerKind::Account, operation, given(&bytes, is_cut));
        assert_eq!(answer["reason"], reason);
    }
    // What is signed and is no manifest is none.
    let signed = operation(&one.signer(), &one.sign(b"{}"), &typed);
    assert_eq!(
        world.ask_with(CallerKind::Account, &signed, given(b"{}", false))["reason"],
        "invalid"
    );
    assert_eq!(world.power.calls(), calls, "nothing changed");
}

#[test]
fn prc_5_2_operation_3_what_was_typed_counts_only_before_an_installation_is_complete_or_from_an_administrator() {
    let world = World::installed("restore-complete");
    complete(&world);
    let one = key(7);
    let wrong = refused("signature", "ORN_BKP_SIGNATURE_INVALID");
    assert_eq!(told(&world, CallerKind::Account, ROW, (&one, &one)), wrong);
    let nothing = (Value::Null, Value::Null);
    assert_eq!(told(&world, CallerKind::Administrator, ROW, (&one, &one)), nothing);
}

/// Case 34: once the installation is complete, only the keys that the updater recorded itself count, whatever is typed.
#[test]
fn prc_5_2_operation_12_and_bkp_5_1_case_34_only_a_recorded_key_counts_and_ornis_records_none() {
    let world = World::installed("recorded");
    let (earlier, now, other) = (key(7), key(8), key(9));
    let record = |caller, key: &Key| {
        let fingerprint = key.signer().fingerprint().to_hex();
        let operation = json!({ "kind": "record-signing-key", "fingerprint": fingerprint });
        world.ask_with(caller, &operation, Given::default())
    };
    for key in [&earlier, &now, &earlier] {
        assert_eq!(record(CallerKind::Administrator, key)["outcome"], "done");
    }
    let kept = world.kept(SIGNING_KEYS_FILE).expect("a file");
    let code = |key: &Key| key.signer().fingerprint().to_hex();
    assert_eq!(kept["fingerprints"], json!([code(&earlier), code(&now)]), "each once");
    assert_eq!(record(CallerKind::Account, &other)["reason"], "wrong-caller");
    let wrong = json!({ "kind": "record-signing-key", "fingerprint": "00" });
    assert_eq!(
        world.ask_with(CallerKind::Administrator, &wrong, Given::default())["reason"],
        "invalid"
    );
    assert_eq!(world.kept(SIGNING_KEYS_FILE), Some(kept));
    complete(&world);
    let nothing = (Value::Null, Value::Null);
    for key in [&earlier, &now] {
        assert_eq!(told(&world, CallerKind::Account, ROW, (key, key)), nothing);
    }
    let refused = refused("signature", "ORN_BKP_SIGNATURE_INVALID");
    assert_eq!(told(&world, CallerKind::Account, ROW, (&other, &other)), refused);
    assert_eq!(
        told(&world, CallerKind::Account, ROW, (&now, &earlier)),
        refused,
        "the sheet of another time"
    );
}

#[test]
fn bkp_5_3_a_backup_of_another_row_is_refused_and_nothing_changes() {
    let world = World::installed("other-row");
    let calls = world.power.calls();
    let one = key(7);
    let other = refused("other-row", "ORN_BKP_ROW_UNKNOWN");
    for row in ["0.0.1", "9.0.0"] {
        for caller in [CallerKind::Account, CallerKind::Administrator] {
            assert_eq!(told(&world, caller, row, (&one, &one)), other, "{row}");
        }
    }
    assert_eq!(world.power.calls(), calls);
}
