//! Opening a backup, which anybody may have made: a first reading checks everything and writes nothing, and a second
//! one gives each file only to who puts it in its place (BKP-2.1).

use crate::archive::{Entry, next_entry, padding};
use crate::error::BackupError;
use crate::header::read_header;
use crate::keys::{InstallationKey, RecoveryKey, Signer};
use crate::limit::{MANIFEST_LIMIT, ManifestRoom};
use crate::manifest::{FileEntry, MANIFEST_FILE, Manifest, SIGNATURE_FILE};
use age::{DecryptError, Decryptor};
use ornis_release_files::Sha256;
use std::io::Read;

/// The bytes of the signature.
const SIGNATURE_BYTES: u64 = 64;

/// A key that opens a backup.
#[derive(Clone, Copy, Debug)]
pub enum Opener<'key> {
    /// That of the computer.
    Installation(&'key InstallationKey),
    /// The one that a person kept.
    Recovery(&'key RecoveryKey),
}

/// Where the files of the second reading go. Any error of it ends the reading.
pub trait Place {
    /// Make the empty folder `path` of the part `part`.
    fn empty_folder(&mut self, part: &str, path: &str) -> Result<(), BackupError>;

    /// Write the whole `content` of the file `path` of the part `part`, beside its place: it is not checked yet.
    fn file(&mut self, part: &str, path: &str, content: &mut dyn Read) -> Result<(), BackupError>;

    /// The last file is the one of the manifest: it may take its place.
    fn checked(&mut self) -> Result<(), BackupError>;
}

/// A backup whose signature and whose every checksum are right.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checked(Manifest);

impl Checked {
    /// What is in it.
    pub const fn manifest(&self) -> &Manifest {
        &self.0
    }

    /// Read the same backup again from `input`, and give every file to `place`. It is checked again: what comes now may
    /// be another file. The manifest is the one that was checked, and the reading ends at the first difference.
    pub fn put(&self, input: impl Read, opener: Opener<'_>, place: &mut dyn Place) -> Result<(), BackupError> {
        let mut opened = open(input, opener)?;
        let mut instant = Some(self.0.instant);
        for part in &self.0.parts {
            expect(&mut opened, &mut instant, &format!("{}/", part.name), 0)?;
            for file in &part.files {
                expect(
                    &mut opened,
                    &mut instant,
                    &format!("{}/{}", part.name, file.path),
                    file.bytes,
                )?;
                if let Some(folder) = file.path.strip_suffix('/') {
                    place.empty_folder(&part.name, folder)?;
                    continue;
                }
                let digest = content(&mut opened, file.bytes, |content| {
                    place.file(&part.name, &file.path, content)
                })?;
                if digest != file.sha256 {
                    return Err(BackupError::Checksum(format!("{}/{}", part.name, file.path)));
                }
                place.checked()?;
            }
        }
        Ok(())
    }
}

/// Read that the next entry is `path` with `bytes`.
fn expect(
    input: &mut dyn Read,
    instant: &mut Option<crate::BackupInstant>,
    path: &str,
    bytes: u64,
) -> Result<(), BackupError> {
    let found = next_entry(input, instant)?;
    let is_it = found.is_some_and(|found| found.path == path && found.bytes == bytes);
    is_it
        .then_some(())
        .ok_or_else(|| BackupError::Checksum(path.to_owned()))
}

/// What is inside of `input`, opened with `opener`.
fn open<'input>(mut input: impl Read + 'input, opener: Opener<'_>) -> Result<impl Read + 'input, BackupError> {
    let header = read_header(&mut input)?;
    let whole = std::io::Cursor::new(header).chain(std::io::BufReader::new(input));
    let decryptor = Decryptor::new_buffered(whole).map_err(|error| of_age(&error))?;
    let identity: &dyn age::Identity = match opener {
        Opener::Installation(key) => key.inner(),
        Opener::Recovery(key) => key.inner(),
    };
    decryptor
        .decrypt(std::iter::once(identity))
        .map_err(|error| of_age(&error))
}

fn of_age(error: &DecryptError) -> BackupError {
    match error {
        DecryptError::NoMatchingKeys | DecryptError::DecryptionFailed | DecryptError::KeyDecryptionFailed => {
            BackupError::Key
        }
        DecryptError::Io(error) => error.kind().into_backup(),
        _ => BackupError::Format,
    }
}

/// The error of a kind of failure of the system.
trait IntoBackup {
    fn into_backup(self) -> BackupError;
}

impl IntoBackup for std::io::ErrorKind {
    fn into_backup(self) -> BackupError {
        std::io::Error::from(self).into()
    }
}

/// A content that is hashed while it is read.
struct Hashed<'input> {
    input: &'input mut dyn Read,
    left: u64,
    context: aws_lc_rs::digest::Context,
    failed: Option<std::io::ErrorKind>,
}

impl Read for Hashed<'_> {
    fn read(&mut self, bytes: &mut [u8]) -> std::io::Result<usize> {
        let most = usize::try_from(self.left).unwrap_or(usize::MAX).min(bytes.len());
        let room = bytes.get_mut(..most).unwrap_or_default();
        if room.is_empty() {
            return Ok(0);
        }
        let read = self
            .input
            .read(room)
            .inspect_err(|error| self.failed = Some(error.kind()))?;
        if read == 0 {
            self.failed = Some(std::io::ErrorKind::UnexpectedEof);
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        self.context.update(room.get(..read).unwrap_or_default());
        self.left -= read as u64;
        Ok(read)
    }
}

/// Give the next `bytes` of `input` to `take`, which reads them all or fails, and the padding after them; their
/// checksum.
fn content(
    input: &mut dyn Read,
    bytes: u64,
    take: impl FnOnce(&mut dyn Read) -> Result<(), BackupError>,
) -> Result<Sha256, BackupError> {
    let mut hashed = Hashed {
        input,
        left: bytes,
        context: aws_lc_rs::digest::Context::new(&aws_lc_rs::digest::SHA256),
        failed: None,
    };
    let taken = take(&mut hashed);
    if let Some(kind) = hashed.failed {
        // What failed is the backup, whatever who took it says.
        return Err(kind.into_backup());
    }
    taken?;
    if hashed.left > 0 {
        return Err(BackupError::Format);
    }
    let digest = crate::writing::digest_of(hashed.context)?;
    let mut rest = [0; crate::archive::BLOCK];
    let rest = rest.get_mut(..padding(bytes)).unwrap_or_default();
    input.read_exact(rest)?;
    let is_empty = rest.iter().all(|byte| *byte == 0);
    is_empty.then_some(digest).ok_or(BackupError::Format)
}

/// The whole content of an entry of `bytes`.
fn text(input: &mut dyn Read, bytes: u64) -> Result<Vec<u8>, BackupError> {
    // The caller checked that it is no more than what a manifest may have.
    let mut whole = Vec::with_capacity(usize::try_from(bytes).unwrap_or_default());
    content(input, bytes, |content| Ok(content.read_to_end(&mut whole).map(drop)?))?;
    Ok(whole)
}

/// What the first reading found before the manifest: each part with its files.
#[derive(Default)]
struct Found {
    parts: Vec<(String, Vec<FileEntry>)>,
    /// What a manifest that names them all still takes: this reading stops where no manifest would (BKP-2.10).
    room: ManifestRoom,
}

impl Found {
    /// Take the entry `entry`, whose content has the checksum `sha256`.
    fn add(&mut self, entry: &Entry, sha256: Sha256) -> Result<(), BackupError> {
        let (part, path) = entry.path.split_once('/').ok_or(BackupError::Format)?;
        let too_many = || BackupError::Files(part.to_owned());
        if path.is_empty() {
            self.parts.push((part.to_owned(), Vec::new()));
            let has_room = self.room.take_part(part);
            return has_room.then_some(()).ok_or_else(too_many);
        }
        if !self.room.take_path(path) {
            return Err(too_many());
        }
        // Each is in the folder that was begun last.
        let last = self.parts.last_mut().filter(|(known, _)| known == part);
        last.ok_or(BackupError::Format)?.1.push(FileEntry {
            path: path.to_owned(),
            bytes: entry.bytes,
            sha256,
        });
        Ok(())
    }

    /// The first thing that is not as `manifest` says.
    fn differs_from(&self, manifest: &Manifest) -> Option<BackupError> {
        let whole = |part: &str, file: &FileEntry| BackupError::Checksum(format!("{part}/{}", file.path));
        for (index, part) in manifest.parts.iter().enumerate() {
            let Some((name, files)) = self.parts.get(index).filter(|(name, _)| *name == part.name) else {
                return Some(BackupError::Checksum(part.name.clone()));
            };
            for place in 0..files.len().max(part.files.len()) {
                match (files.get(place), part.files.get(place)) {
                    (Some(found), Some(named)) if found == named => {}
                    (Some(file), None) | (_, Some(file)) => return Some(whole(name, file)),
                    (None, None) => {}
                }
            }
        }
        let is_more = self.parts.len() > manifest.parts.len();
        is_more.then_some(BackupError::Format)
    }
}

/// Read a whole backup from `input` with `opener`, and write nothing: its form, its signature by `signer` and every
/// checksum are right when it returns. A wrong signature is told before a wrong checksum.
pub fn read_backup(input: impl Read, opener: Opener<'_>, signer: &Signer) -> Result<Checked, BackupError> {
    read_opened(open(input, opener)?, signer)
}

/// The same of the archive inside of a backup, once it is opened.
pub fn read_opened(mut opened: impl Read, signer: &Signer) -> Result<Checked, BackupError> {
    let (mut instant, mut found) = (None, Found::default());
    let manifest_bytes = loop {
        let entry = next_entry(&mut opened, &mut instant)?.ok_or(BackupError::Format)?;
        if entry.path == MANIFEST_FILE {
            let is_small = entry.bytes <= MANIFEST_LIMIT;
            break is_small.then_some(entry.bytes).ok_or(BackupError::Format)?;
        }
        let digest = content(&mut opened, entry.bytes, |content| {
            Ok(crate::writing::copy_wiped(content, &mut std::io::sink())?)
        })?;
        if entry.path.ends_with('/') && entry.bytes != 0 {
            return Err(BackupError::Format);
        }
        found.add(&entry, digest)?;
    };
    let manifest = text(&mut opened, manifest_bytes)?;
    expect(&mut opened, &mut instant, SIGNATURE_FILE, SIGNATURE_BYTES).map_err(|_| BackupError::Signature)?;
    let signature = text(&mut opened, SIGNATURE_BYTES)?;
    // The end of the archive is also that of the file: the last piece of `age` says that it is.
    let is_end = next_entry(&mut opened, &mut instant)?.is_none() && opened.read(&mut [0])? == 0;
    if !is_end {
        return Err(BackupError::Format);
    }
    if !signer.has_signed(&manifest, &signature) {
        return Err(BackupError::Signature);
    }
    let manifest = Manifest::read(&manifest).ok_or(BackupError::Format)?;
    if instant != Some(manifest.instant) {
        return Err(BackupError::Format);
    }
    match found.differs_from(&manifest) {
        Some(error) => Err(error),
        None => Ok(Checked(manifest)),
    }
}

#[cfg(test)]
#[allow(
    clippy::expect_used,
    reason = "tests: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]
mod tests {
    use super::*;
    use ornis_random::SystemRandomness;

    /// An archive that never ends: one empty folder after the other, each with a long path, and no manifest.
    struct Endless {
        instant: crate::BackupInstant,
        long: String,
        given: u64,
        now: std::io::Cursor<Vec<u8>>,
    }

    impl Read for Endless {
        fn read(&mut self, bytes: &mut [u8]) -> std::io::Result<usize> {
            if self.now.position() == self.now.get_ref().len() as u64 {
                let path = match self.given {
                    0 => "ceyx/".to_owned(),
                    number => format!("ceyx/{number:08}/{}/", self.long),
                };
                self.now = std::io::Cursor::new(Entry { path, bytes: 0 }.header(self.instant));
                self.given += 1;
            }
            self.now.read(bytes)
        }
    }

    /// The reader: it stops before any manifest comes.
    #[test]
    fn bkp_2_10_case_6k_a_stream_with_more_files_than_a_manifest_names_is_refused_before_it_comes() {
        let signer = crate::SigningKey::draw(&SystemRandomness).expect("drawn").signer();
        let instant = ornis_clock::instant::read("2026-12-26T07:30:00.000Z").expect("an instant");
        let mut endless = Endless {
            instant: crate::BackupInstant::of(instant),
            long: vec!["a".repeat(250); 15].join("/"),
            given: 0,
            now: std::io::Cursor::default(),
        };
        let refused = read_opened(&mut endless, &signer);
        assert_eq!(refused, Err(BackupError::Files("ceyx".into())));
        assert!(endless.given * endless.long.len() as u64 <= MANIFEST_LIMIT);
    }
}
