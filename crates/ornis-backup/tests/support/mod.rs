//! An invented installation, whose backup the tests make, change and open.
#![allow(
    dead_code,
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test, and each test uses its part of this module"
)]

use ornis_backup::{
    About, BackupError, BackupInstant, BackupWriter, Checked, InstallationKey, Manifest, Method, Opener, RecoveryKey,
    SigningKey, read_backup,
};
use ornis_clock::instant;
use ornis_findings::Version;
use ornis_random::SystemRandomness;
use ornis_release_files::Platform;

/// The keys of an installation.
pub struct Keys {
    pub installation: InstallationKey,
    pub recovery: RecoveryKey,
    pub signing: SigningKey,
}

impl Keys {
    pub fn new() -> Self {
        Self {
            installation: InstallationKey::generate(),
            recovery: RecoveryKey::generate(),
            signing: SigningKey::draw(&SystemRandomness).expect("drawn"),
        }
    }

    pub fn read(&self, bytes: &[u8]) -> Result<Checked, BackupError> {
        read_backup(
            bytes,
            &[Opener::Installation(&self.installation)],
            &[self.signing.signer()],
        )
    }
}

pub fn version(text: &str) -> Version {
    Version::parse(text).expect("a version")
}

pub fn at(text: &str) -> BackupInstant {
    BackupInstant::of(instant::read(text).expect("an instant"))
}

pub fn about() -> About {
    About {
        installation: "ornis-acme".into(),
        instant: at("2026-12-26T07:30:00.000Z"),
        row: version("0.3.0"),
        platform: Platform::LinuxX64,
    }
}

/// The files of a part: its name, and the path and the content of each. A path that ends in `/` is an empty folder.
pub type Files<'part> = (&'part str, Vec<(&'part str, Vec<u8>)>);

/// Files of every part, with a path of more than 100 bytes, one that is not ASCII, and one empty part.
pub fn files() -> Vec<Files<'static>> {
    const LONG: &str = "a/very/deep/folder/whose/path/does/not/fit/in/the/plain/header/of/a/tar/because/it/has/more/than/one/hundred/bytes.txt";
    vec![
        (
            "ornis",
            vec![("configuration/ornis.toml", b"language = 'es'\n".to_vec())],
        ),
        ("record", vec![("record.jsonl", vec![b'x'; 70_000])]),
        ("authority", vec![("root.pem", b"root".to_vec())]),
        ("secrets", vec![("ceyx/session-key", b"THE-SECRET-OF-CEYX".to_vec())]),
        ("provider", vec![]),
        (
            "ceyx",
            vec![
                ("a.txt", b"before the folder a, in byte order".to_vec()),
                (LONG, vec![7; 512]),
                ("boards/", vec![]),
                ("ñandú", vec![]),
            ],
        ),
    ]
}

/// Write `files` as a backup, or say why not.
pub fn try_backup(keys: &Keys, files: &[Files<'_>]) -> Result<(Manifest, Vec<u8>), BackupError> {
    let recipients = (keys.installation.recipient(), keys.recovery.recipient());
    let mut writer = BackupWriter::begin(Vec::new(), [&recipients.0, &recipients.1], about())?;
    for (part, files) in files {
        let method = if *part == "ceyx" {
            Method::Commands
        } else {
            Method::None
        };
        writer.part(part, version("0.3.0"), method)?;
        for (path, content) in files {
            match path.strip_suffix('/') {
                Some(folder) => writer.empty_folder(folder)?,
                None => writer.file(path, content.len() as u64, &mut content.as_slice())?,
            }
        }
    }
    writer.finish(&keys.signing)
}

pub fn backup(keys: &Keys) -> (Manifest, Vec<u8>) {
    try_backup(keys, &files()).expect("made")
}
