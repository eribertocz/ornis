//! The format of a backup (BKP-2.1 to BKP-2.3), and what is refused of one that somebody else made.
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "../../ornis-updater/tests/support/schema.rs"]
mod schema;
mod support;

use age::Encryptor;
use ornis_backup::{
    BackupError, BackupInstant, BackupWriter, MANIFEST_LIMIT, Manifest, Method, Opener, Place, archive_name,
    backup_name, read_backup,
};
use schema::is_valid;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use support::{Keys, about, at, backup, files, try_backup};

/// The tar inside of `backup`.
fn opened(keys: &Keys, backup: &[u8]) -> Vec<u8> {
    let identity: age::pq::Identity = keys.recovery.expose().parse().expect("a key");
    age::decrypt(&identity, backup).expect("opened")
}

/// `tar` encrypted to the recipients of `keys`, as anybody who knows them could.
fn closed(keys: &Keys, tar: &[u8]) -> Vec<u8> {
    let recipient = |text: String| -> age::pq::Recipient { text.parse().expect("a recipient") };
    let recipients = [
        recipient(keys.installation.recipient().to_string()),
        recipient(keys.recovery.recipient().to_string()),
    ];
    let encryptor = Encryptor::with_recipients(recipients.iter().map(|one| one as &dyn age::Recipient));
    let mut output = encryptor.expect("made").wrap_output(Vec::new()).expect("begun");
    output.write_all(tar).expect("written");
    output.finish().expect("ended")
}

/// The path and the place of the header of each entry of `tar`, as the plain headers say.
fn entries(tar: &[u8]) -> Vec<(String, usize)> {
    let (mut place, mut found) = (0, Vec::new());
    while tar[place] != 0 {
        let text = |from: usize, length: usize| {
            let field = &tar[place + from..place + from + length];
            let end = field.iter().position(|byte| *byte == 0).unwrap_or(length);
            String::from_utf8(field[..end].to_vec()).expect("text")
        };
        found.push((text(0, 100), place));
        let bytes = usize::from_str_radix(&text(124, 12), 8).expect("a size");
        place += 512 + bytes.next_multiple_of(512);
    }
    found
}

/// The manifest without what the contract says of its own form.
fn schema() -> Value {
    serde_json::from_str(include_str!("../contract/manifest-1.schema.json")).expect("JSON")
}

#[test]
fn bkp_2_1_a_backup_has_one_folder_for_each_part_then_the_manifest_and_its_signature() {
    let keys = Keys::new();
    let (manifest, bytes) = backup(&keys);
    let tar = opened(&keys, &bytes);
    let paths: Vec<String> = entries(&tar).into_iter().map(|(path, _)| path).collect();
    let folders = paths
        .iter()
        .filter(|path| path.matches('/').count() == 1 && path.ends_with('/'));
    let parts = ["ornis/", "record/", "authority/", "secrets/", "provider/", "ceyx/"];
    assert_eq!(folders.collect::<Vec<_>>(), parts);
    assert_eq!(paths[paths.len() - 2..], ["manifest.json", "manifest.sig"]);
    assert_eq!(manifest.instant, at("2026-12-26T07:30:00.000Z"));
    assert_eq!(keys.read(&bytes).expect("right").manifest(), &manifest);
    let recovery = Opener::Recovery(&keys.recovery);
    assert!(read_backup(&bytes[..], &[recovery], &[keys.signing.signer()]).is_ok());
    // The same input, clock and randomness give the same bytes: only what the library encrypts differs (ENG-1.7).
    assert_eq!(opened(&keys, &backup(&keys).1), tar);
}

#[test]
fn bkp_2_1_the_manifest_has_exactly_the_fields_of_its_schema() {
    let keys = Keys::new();
    let schema = schema();
    let written = serde_json::to_value(backup(&keys).0).expect("JSON");
    assert!(is_valid(&schema, &written), "{written}");
    let example: Value = serde_json::from_str(include_str!("../contract/examples/manifest-1.json")).expect("JSON");
    assert!(is_valid(&schema, &example));
    let read = |value: &Value| Manifest::read(value.to_string().as_bytes());
    let known = read(&example).expect("read");
    assert_eq!(serde_json::to_value(&known).expect("JSON"), example);
    let change = |pointer: &str, value: Value| {
        let mut changed = example.clone();
        *changed.pointer_mut(pointer).expect("a member") = value;
        changed
    };
    for wrong in [
        change("/manifest", json!(2)),
        change("/instant", json!("2026-12-26T07:30:00.000Z")),
        change("/instant", json!("2026-12-26T02:30:00-05:00")),
        change("/row", json!("0.3")),
        change("/platform", json!("solaris")),
        change("/parts/0/name", json!("record")),
        change("/parts/5/name", json!("ornis")),
        change("/parts/5/name", json!("..")),
        change("/parts/5/method", json!("copy")),
        change("/parts/0/files/0/path", json!("../etc/passwd")),
        change("/parts/0/files/0/path", json!("/etc/passwd")),
        change("/parts/0/files/0/bytes", json!(-1)),
        change("/parts/0/files/0/sha256", json!("AB")),
        change("/parts/0/files/0", json!({ "path": "a" })),
        change("/parts/0", json!({ "name": "ornis", "invented": 1 })),
        change("/parts", json!([])),
    ] {
        assert!(read(&wrong).is_none(), "{wrong}");
    }
    let mut more = example.clone();
    more["invented"] = json!(1);
    assert!(read(&more).is_none() && !is_valid(&schema, &more));
}

#[test]
fn bkp_2_1_the_name_of_the_file_has_its_instant() {
    let instant = at("2026-12-26T07:30:00.999Z");
    assert_eq!(backup_name(instant), "ornis-backup-20261226T073000Z.age");
    assert_eq!(archive_name(instant), "ornis-archive-20261226T073000Z.age");
    assert_eq!(instant.written(), "2026-12-26T07:30:00Z");
    assert_eq!(BackupInstant::read("2026-12-26T07:30:00Z"), Some(instant));
}

#[test]
fn bkp_2_2_case_2a_and_bkp_2_9_case_6i_only_post_quantum_recipients_and_exactly_the_two() {
    let keys = Keys::new();
    let bytes = backup(&keys).1;
    let end = bytes
        .windows(5)
        .position(|part| part == b"\n--- ")
        .expect("the end of the header");
    let header = std::str::from_utf8(&bytes[..end]).expect("text");
    let kinds: Vec<&str> = header.lines().filter_map(|line| line.strip_prefix("-> ")).collect();
    let kinds: Vec<&str> = kinds.iter().filter_map(|line| line.split(' ').next()).collect();
    let recipients = kinds.iter().filter(|kind| !kind.ends_with("-grease"));
    assert_eq!(recipients.collect::<Vec<_>>(), [&"mlkem768x25519"; 2]);
    // One of the older kind among them, and a file that only one key opens.
    let with = |line: &str| {
        let mut changed = b"age-encryption.org/v1\n".to_vec();
        changed.extend_from_slice(line.as_bytes());
        changed.extend_from_slice(&bytes[22..]);
        changed
    };
    for kind in ["X25519", "scrypt", "ssh-ed25519", "piv-p256", "mlkem768x25519"] {
        let line = format!("-> {kind} TEiF0ypqr+bpvcqXNyCVJpL7OuwPdVwPL7KQEbFDOCc\nAAAA\n");
        assert_eq!(keys.read(&with(&line)), Err(BackupError::Recipient), "{kind}");
    }
    let one: age::pq::Recipient = keys.installation.recipient().to_string().parse().expect("a recipient");
    let for_one = age::encrypt(&one, &opened(&keys, &bytes)).expect("encrypted");
    assert_eq!(keys.read(&for_one), Err(BackupError::Recipient));
}

#[test]
fn bkp_2_3_case_3_a_backup_that_somebody_else_made_or_changed_is_not_signed() {
    let (keys, other) = (Keys::new(), Keys::new());
    let (_, bytes) = backup(&keys);
    let signer = other.signing.signer();
    let opener = Opener::Installation(&keys.installation);
    assert_eq!(
        read_backup(&bytes[..], &[opener], &[signer]),
        Err(BackupError::Signature)
    );
    assert_eq!(other.read(&bytes), Err(BackupError::Key));
    let tar = opened(&keys, &bytes);
    let place = |path: &str| {
        entries(&tar)
            .into_iter()
            .find(|(known, _)| known == path)
            .expect("an entry")
            .1
            + 512
    };
    let changed = |place: usize| {
        let mut changed = tar.clone();
        changed[place] ^= 1;
        keys.read(&closed(&keys, &changed))
    };
    assert_eq!(changed(place("manifest.sig")), Err(BackupError::Signature));
    assert_eq!(changed(place("manifest.json") + 20), Err(BackupError::Signature));
    let secret = BackupError::Checksum("secrets/ceyx/session-key".into());
    assert_eq!(changed(place("secrets/ceyx/session-key")), Err(secret));
    // The padding after a content is no place to hide anything.
    assert_eq!(
        changed(place("secrets/ceyx/session-key") + 100),
        Err(BackupError::Format)
    );
}

#[test]
fn bkp_2_1_a_file_more_or_less_or_after_the_end_is_refused() {
    let keys = Keys::new();
    let tar = opened(&keys, &backup(&keys).1);
    let entries = entries(&tar);
    let at = |path: &str| entries.iter().position(|(known, _)| known == path).expect("an entry");
    let (secret, next) = (entries[at("secrets/ceyx/session-key")].1, entries[at("provider/")].1);
    let piece = &tar[secret..next];
    let without = [&tar[..secret], &tar[next..]].concat();
    let twice = [&tar[..next], piece, &tar[next..]].concat();
    let elsewhere = [&tar[..next + 512], piece, &tar[next + 512..]].concat();
    let secret = Err(BackupError::Checksum("secrets/ceyx/session-key".into()));
    assert_eq!(keys.read(&closed(&keys, &without)), secret);
    assert_eq!(keys.read(&closed(&keys, &twice)), secret);
    assert_eq!(keys.read(&closed(&keys, &elsewhere)), Err(BackupError::Format));
    let after = [&tar[..], &[0; 512]].concat();
    assert_eq!(keys.read(&closed(&keys, &after)), Err(BackupError::Format));
}

#[test]
fn bkp_2_1_a_backup_cut_anywhere_or_with_a_byte_changed_is_never_right() {
    let keys = Keys::new();
    let bytes = backup(&keys).1;
    let step = bytes.len() / 200;
    for place in (0..bytes.len()).step_by(step.max(1)) {
        assert!(keys.read(&bytes[..place]).is_err(), "cut at {place}");
        let mut changed = bytes.clone();
        changed[place] ^= 1;
        assert!(keys.read(&changed).is_err(), "changed at {place}");
    }
}

/// Where the second reading puts the files.
#[derive(Default)]
struct InMemory {
    placed: BTreeMap<String, Vec<u8>>,
    beside: Option<(String, Vec<u8>)>,
}

impl Place for InMemory {
    fn empty_folder(&mut self, part: &str, path: &str) -> Result<(), BackupError> {
        self.placed.insert(format!("{part}/{path}/"), Vec::new());
        Ok(())
    }

    fn file(&mut self, part: &str, path: &str, content: &mut dyn Read) -> Result<(), BackupError> {
        let mut bytes = Vec::new();
        content.read_to_end(&mut bytes)?;
        self.beside = Some((format!("{part}/{path}"), bytes));
        Ok(())
    }

    fn checked(&mut self) -> Result<(), BackupError> {
        self.placed.extend(self.beside.take());
        Ok(())
    }
}

#[test]
fn bkp_2_1_the_second_reading_gives_every_file_and_stops_at_the_first_that_is_another() {
    let keys = Keys::new();
    let bytes = backup(&keys).1;
    let checked = keys.read(&bytes).expect("right");
    let opener = Opener::Installation(&keys.installation);
    let mut place = InMemory::default();
    checked.put(&bytes[..], &[opener], &mut place).expect("put");
    let expected: BTreeMap<String, Vec<u8>> = files()
        .into_iter()
        .flat_map(|(part, files)| {
            files
                .into_iter()
                .map(move |(path, bytes)| (format!("{part}/{path}"), bytes))
        })
        .collect();
    assert_eq!(place.placed, expected);
    // Another backup of the same installation comes in its place.
    let mut other = files();
    other[3].1[0].1 = b"the-secret-of-ceyx".to_vec();
    let other = try_backup(&keys, &other).expect("made").1;
    let mut place = InMemory::default();
    let put = checked.put(&other[..], &[opener], &mut place);
    assert_eq!(put, Err(BackupError::Checksum("secrets/ceyx/session-key".into())));
    assert!(place.placed.contains_key("authority/root.pem"));
    assert!(
        !place.placed.contains_key("secrets/ceyx/session-key"),
        "it never took its place"
    );
    assert!(!place.placed.contains_key("ceyx/a.txt"));
}

/// The writer: the manifest that it would sign is one that its own reader refuses.
#[test]
fn bkp_2_10_case_6k_more_files_than_a_manifest_takes_fail_naming_the_part() {
    let keys = Keys::new();
    let recipients = (keys.installation.recipient(), keys.recovery.recipient());
    let begun = BackupWriter::begin(std::io::sink(), [&recipients.0, &recipients.1], about());
    let mut writer = begun.expect("begun");
    let version = || support::version("0.3.0");
    for part in ["ornis", "record", "authority", "secrets", "provider", "ceyx"] {
        writer.part(part, version(), Method::None).expect("begun");
    }
    // Long paths reach the limit with fewer files.
    let long = vec!["a".repeat(250); 15].join("/");
    let added = |number: u32| writer.empty_folder(&format!("{number:08}/{long}"));
    let refused = (0..100_000)
        .map(added)
        .position(|added| added == Err(BackupError::Files("ceyx".into())));
    let number = refused.expect("refused at the limit") as u64;
    let taken = number * (long.len() as u64 + 9);
    assert!(taken < MANIFEST_LIMIT && taken > MANIFEST_LIMIT / 10 * 9, "{number}");
    // What came before it is still a backup, whose manifest fits.
    let (manifest, _) = writer.finish(&keys.signing).expect("made");
    let bytes = serde_json::to_vec(&manifest).expect("JSON").len() as u64;
    assert!(bytes <= MANIFEST_LIMIT && bytes > MANIFEST_LIMIT - 8192, "{bytes}");
}

#[test]
fn bkp_1_3_a_file_that_is_shorter_than_it_was_fails_naming_it() {
    let keys = Keys::new();
    let recipients = (keys.installation.recipient(), keys.recovery.recipient());
    let writer = BackupWriter::begin(Vec::new(), [&recipients.0, &recipients.1], about());
    let mut writer = writer.expect("begun");
    let part = |name| (name, support::version("0.3.0"), Method::None);
    let (name, version, method) = part("ornis");
    writer.part(name, version, method).expect("begun");
    let short = writer.file("state/people.json", 5, &mut &b"abc"[..]);
    assert_eq!(short, Err(BackupError::Content("state/people.json".into())));
    let (name, version, method) = part("secrets");
    assert_eq!(
        writer.part(name, version, method),
        Err(BackupError::Name("secrets".into())),
        "out of its order"
    );
}

/// The tar of the system reads what the standard `age` opens (case 2), with a key in a file that only this test reads.
#[test]
#[ignore = "it needs the standard age 1.3 or later: `just standard-tools` runs it"]
fn bkp_2_1_case_2_the_standard_tools_open_it() {
    use std::process::{Command, Stdio};
    let keys = Keys::new();
    let folder = std::env::temp_dir().join(format!("ornis-standard-tools-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("made");
    std::fs::write(folder.join("backup.age"), backup(&keys).1).expect("written");
    std::fs::write(folder.join("key"), keys.recovery.expose().as_bytes()).expect("written");
    let mut age = Command::new(std::env::var_os("ORNIS_AGE").unwrap_or_else(|| "age".into()));
    age.args(["-d", "-i", "key", "backup.age"]).current_dir(&folder);
    let output = age.output().expect("age runs");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    std::fs::create_dir(folder.join("out")).expect("made");
    let mut tar = Command::new("tar");
    tar.args(["-x", "-f", "-"])
        .current_dir(folder.join("out"))
        .stdin(Stdio::piped());
    let mut running = tar.spawn().expect("tar runs");
    running
        .stdin
        .take()
        .expect("a pipe")
        .write_all(&output.stdout)
        .expect("read");
    assert!(running.wait().expect("ended").success());
    for (part, files) in files() {
        for (path, content) in files {
            let place = folder.join("out").join(part).join(path);
            if path.ends_with('/') {
                assert!(place.is_dir(), "{part}/{path}");
            } else {
                assert_eq!(std::fs::read(&place).expect("extracted"), content, "{part}/{path}");
            }
        }
    }
    assert!(folder.join("out/manifest.sig").exists());
    std::fs::remove_dir_all(&folder).expect("removed");
}

/// The seed of the fuzz target `backup_archive`, which its key signs: written again when the format changes.
#[test]
fn arc_4_3_the_corpus_of_the_archive_is_a_right_one() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fuzz/corpus/backup_archive/right.tar"
    );
    let mut keys = Keys::new();
    keys.signing = ornis_backup::SigningKey::parse(&"07".repeat(32)).expect("a key");
    let mut small = files();
    small[1].1[0].1.truncate(100);
    let tar = opened(&keys, &try_backup(&keys, &small).expect("made").1);
    if std::env::var_os("ORNIS_WRITE_CORPUS").is_some() {
        std::fs::write(path, &tar).expect("written");
    }
    assert_eq!(std::fs::read(path).expect("the corpus"), tar);
    assert!(ornis_backup::read_opened(&tar[..], &[keys.signing.signer()]).is_ok());
}
