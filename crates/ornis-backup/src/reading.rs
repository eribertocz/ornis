//! Opening a backup, which anybody may have made: a first reading checks everything and writes nothing, and a second
//! one gives each file only to who puts it in its place (BKP-2.1).

use crate::archive::{Entry, next_entry, padding};
use crate::error::BackupError;
use crate::file_key::{FileKey, Noting};
use crate::header::read_header;
use crate::limit::{MANIFEST_LIMIT, ManifestRoom};
use crate::manifest::{FileEntry, MANIFEST_FILE, Manifest, SIGNATURE_FILE};
use crate::openers::{Opener, Signed, Signers};
use age::{DecryptError, Decryptor};
use ornis_release_files::Sha256;
use std::io::Read;

/// The bytes of the signature.
const SIGNATURE_BYTES: u64 = 64;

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
pub struct Checked {
    manifest: Manifest,
    signed: Signed,
    file_key: Option<FileKey>,
    opened_by: usize,
    signed_by: usize,
}

impl Checked {
    /// What is in it.
    pub const fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// The manifest as it was signed.
    pub const fn signed(&self) -> &Signed {
        &self.signed
    }

    /// The key of this file; none for an archive that was given open.
    pub const fn file_key(&self) -> Option<&FileKey> {
        self.file_key.as_ref()
    }

    /// Which of the keys that were tried opened it, by its place among them.
    pub const fn opened_by(&self) -> usize {
        self.opened_by
    }

    /// Which of the signers that were known signed it, by its place among them.
    pub const fn signed_by(&self) -> usize {
        self.signed_by
    }

    /// Read the same backup again from `input`, and give every file to `place`. It is checked again: what comes now may
    /// be another file. The manifest is the one that was checked, and the reading ends at the first difference.
    pub fn put(&self, input: impl Read, openers: &[Opener<'_>], place: &mut dyn Place) -> Result<(), BackupError> {
        let (mut opened, ..) = open(input, openers)?;
        let mut instant = Some(self.manifest.instant);
        for part in &self.manifest.parts {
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

/// The bytes after a header that the library reads before it opens anything.
const AFTER_HEADER: [u8; 16] = [0; 16];

/// Which of `openers` opens the file that begins with `header`, by its place; the error is that of the last one.
fn place_of(header: &[u8], openers: &[Opener<'_>]) -> Result<usize, BackupError> {
    let mut refused = BackupError::Key;
    for (place, opener) in openers.iter().enumerate() {
        let decryptor = Decryptor::new_buffered(header.chain(&AFTER_HEADER[..])).map_err(|error| of_age(&error))?;
        match decryptor.decrypt(std::iter::once(opener.inner())) {
            Ok(_) => return Ok(place),
            Err(error) => refused = of_age(&error),
        }
    }
    Err(refused)
}

/// What is inside of `input`, opened with one of `openers`, the place of that one, and the key of the file.
fn open<'input>(
    mut input: impl Read + 'input,
    openers: &[Opener<'_>],
) -> Result<(impl Read + 'input, usize, FileKey), BackupError> {
    let header = read_header(&mut input)?;
    let place = place_of(&header, openers)?;
    let opener = openers.get(place).ok_or(BackupError::Key)?;
    let whole = std::io::Cursor::new(header).chain(std::io::BufReader::new(input));
    let decryptor = Decryptor::new_buffered(whole).map_err(|error| of_age(&error))?;
    let noting = Noting::new(opener.inner());
    let inside = decryptor.decrypt(std::iter::once(&noting as &dyn age::Identity));
    let inside = inside.map_err(|error| of_age(&error))?;
    Ok((inside, place, noting.noted()?))
}

fn of_age(error: &DecryptError) -> BackupError {
    match error {
        // The code of the header is wrong with the key of another file, and with a header that somebody changed.
        DecryptError::NoMatchingKeys
        | DecryptError::DecryptionFailed
        | DecryptError::KeyDecryptionFailed
        | DecryptError::InvalidMac => BackupError::Key,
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

/// Read a whole backup from `input` with one of `openers`, and write nothing: its form, its signature by one of `signers`
/// and every checksum are right when it returns. A wrong signature is told before a wrong checksum.
pub fn read_backup<'known>(
    input: impl Read,
    openers: &[Opener<'_>],
    signers: impl Into<Signers<'known>>,
) -> Result<Checked, BackupError> {
    let (opened, opened_by, file_key) = open(input, openers)?;
    let checked = read_opened(opened, signers)?;
    Ok(Checked {
        opened_by,
        file_key: Some(file_key),
        ..checked
    })
}

/// The same of the archive inside of a backup, once it is opened.
pub fn read_opened<'known>(mut opened: impl Read, signers: impl Into<Signers<'known>>) -> Result<Checked, BackupError> {
    let signers = signers.into();
    let (mut instant, mut found, mut inside) = (None, Found::default(), Vec::new());
    let manifest_bytes = loop {
        let entry = next_entry(&mut opened, &mut instant)?.ok_or(BackupError::Format)?;
        if entry.path == MANIFEST_FILE {
            let is_small = entry.bytes <= MANIFEST_LIMIT;
            break is_small.then_some(entry.bytes).ok_or(BackupError::Format)?;
        }
        let digest = content(&mut opened, entry.bytes, |content| {
            inside.extend(signers.of_file(&entry, content)?);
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
    let (signed_by, signed) = Signed::by_one_of(signers.all(&inside), manifest, signature)?;
    let manifest = Manifest::read(&signed.manifest).ok_or(BackupError::Format)?;
    if instant != Some(manifest.instant) {
        return Err(BackupError::Format);
    }
    match found.differs_from(&manifest) {
        Some(error) => Err(error),
        None => Ok(Checked {
            manifest,
            signed,
            file_key: None,
            opened_by: 0,
            signed_by,
        }),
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
        let refused = read_opened(&mut endless, &[signer]);
        assert_eq!(refused, Err(BackupError::Files("ceyx".into())));
        assert!(endless.given * endless.long.len() as u64 <= MANIFEST_LIMIT);
    }
}
