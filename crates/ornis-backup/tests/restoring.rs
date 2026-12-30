//! Reading a backup to restore it: after a cut, and when only the fingerprint of who signed is known (BKP-5.1, BKP-5.7).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_backup::{BackupError, BackupWriter, FileKey, Manifest, Method, Opener, Place, Signer, Signers, read_backup};
use support::{Keys, backup, files, try_backup};

/// After a cut nobody has the key that a person typed: that of the file reads it again, and nothing else.
#[test]
fn bkp_5_7_the_key_of_a_file_opens_that_file_again_and_no_other() {
    let keys = Keys::new();
    let (_, bytes) = backup(&keys);
    let first = keys.read(&bytes).expect("right");
    let key = first.file_key().expect("one").clone();
    assert_eq!(FileKey::parse(&key.expose()), Ok(key.clone()));
    assert_eq!(format!("{key:?}"), "FileKey(..)");
    let read = |bytes: &[u8], key: &FileKey| read_backup(bytes, &[Opener::File(key)], &[keys.signing.signer()]);
    let again = read(&bytes, &key).expect("right");
    assert_eq!(again.signed(), first.signed());
    let mut put = Put::default();
    again.put(&bytes[..], &[Opener::File(&key)], &mut put).expect("put");
    assert!(!put.0.is_empty());
    let (_, other) = backup(&keys);
    assert_eq!(read(&other, &key), Err(BackupError::Key));
    for wrong in ["", "00", &"g0".repeat(16), &"+1".repeat(16), &"00".repeat(17)] {
        assert_eq!(FileKey::parse(wrong), Err(BackupError::Key), "{wrong}");
    }
    let other = FileKey::parse(&"00".repeat(16)).expect("a key");
    assert_eq!(read(&bytes, &other), Err(BackupError::Key));
}

/// The names of what the second reading gave.
#[derive(Default)]
struct Put(Vec<String>);

impl Place for Put {
    fn empty_folder(&mut self, part: &str, path: &str) -> Result<(), BackupError> {
        self.0.push(format!("{part}/{path}/"));
        Ok(())
    }

    fn file(&mut self, part: &str, path: &str, content: &mut dyn std::io::Read) -> Result<(), BackupError> {
        self.0.push(format!("{part}/{path}"));
        Ok(ornis_backup::copy_wiped(content, &mut std::io::sink())?)
    }

    fn checked(&mut self) -> Result<(), BackupError> {
        Ok(())
    }
}

/// Outside of the backup only the fingerprint of who signed is known (BKP-2.3): the key itself comes in the backup, and counts
/// only when it has that fingerprint. Case 3: whoever builds one with the public recipients brings a key of its own.
#[test]
fn bkp_5_1_case_3_who_signed_a_backup_is_found_inside_and_accepted_by_its_fingerprint_alone() {
    let mut keys = Keys::new();
    let own = keys.signing.signer();
    let mut files = files();
    files[0].1.push(("zz-keys", own.written().into_bytes()));
    let (_, bytes) = try_backup(&keys, &files).expect("made");
    let read = |bytes: &[u8], path: &str, accepted: &str| {
        let signers = |text: &[u8]| {
            let signer = Signer::parse(std::str::from_utf8(text).expect("text")).expect("a signer");
            let is_accepted = signer.fingerprint().to_hex() == accepted;
            is_accepted.then_some(signer).into_iter().collect()
        };
        let opener = Opener::Installation(&keys.installation);
        read_backup(bytes, &[opener], Signers::Inside(path, &signers)).map(|checked| checked.signed().clone())
    };
    let accepted = own.fingerprint().to_hex();
    let signed = read(&bytes, "ornis/zz-keys", &accepted).expect("right");
    assert!(signed.signer == own && own.has_signed(&signed.manifest, &signed.signature));
    let refused = Err(BackupError::Signature);
    assert_eq!(read(&bytes, "ornis/zz-keys", &"00".repeat(32)), refused);
    assert_eq!(read(&bytes, "ornis/elsewhere", &accepted), refused);
    // The key of the installation is inside, and another one signed.
    keys.signing = ornis_backup::SigningKey::parse(&"07".repeat(32)).expect("a key");
    let (_, foreign) = try_backup(&keys, &files).expect("made");
    let signers = |_: &[u8]| vec![own];
    let opener = Opener::Installation(&keys.installation);
    let read = read_backup(&foreign[..], &[opener], Signers::Inside("ornis/zz-keys", &signers));
    assert_eq!(read, Err(BackupError::Signature));
}

/// BKP-5.13: only the parts that nobody could read are not there, and never the state, the record nor the secrets.
#[test]
fn bkp_5_13_an_archive_may_be_without_the_authority_the_provider_or_a_module_and_nothing_else() {
    let keys = Keys::new();
    let made = |parts: &[&str]| -> Result<(Manifest, Vec<u8>), BackupError> {
        let recipients = (keys.installation.recipient(), keys.recovery.recipient());
        let mut writer = BackupWriter::begin(Vec::new(), [&recipients.0, &recipients.1], support::about())?;
        for part in parts {
            writer.part(part, support::version("0.3.0"), Method::None)?;
        }
        writer.finish(&keys.signing)
    };
    for parts in [
        &["ornis", "record", "authority", "secrets", "provider", "ceyx"][..],
        &["ornis", "record", "secrets", "provider"],
        &["ornis", "record", "authority", "secrets", "ceyx"],
        &["ornis", "record", "secrets"],
    ] {
        let (manifest, file) = made(parts).expect("made");
        let names: Vec<&str> = manifest.parts.iter().map(|part| part.name.as_str()).collect();
        assert_eq!(names, parts);
        let read = read_backup(&file[..], &[Opener::Recovery(&keys.recovery)], &[keys.signing.signer()]);
        assert_eq!(read.expect("read").manifest(), &manifest);
    }
    for (parts, error) in [
        (&["record"][..], BackupError::Name("record".into())),
        (&["ornis", "secrets"], BackupError::Name("secrets".into())),
        (&["ornis", "record", "provider"], BackupError::Name("provider".into())),
        (
            &["ornis", "record", "secrets", "authority"],
            BackupError::Name("authority".into()),
        ),
        (
            &["ornis", "record", "secrets", "ceyx", "provider"],
            BackupError::Name("provider".into()),
        ),
        (&["ornis", "record"], BackupError::Format),
    ] {
        assert_eq!(made(parts).err(), Some(error), "{parts:?}");
    }
}
