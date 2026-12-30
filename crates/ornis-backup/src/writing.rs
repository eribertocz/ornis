//! Making a backup: the tar, the checksums, the manifest and its signature, encrypted as they are written.

use crate::archive::{BLOCK, Entry, padding};
use crate::error::BackupError;
use crate::instant::BackupInstant;
use crate::keys::{Recipient, SigningKey};
use crate::limit::ManifestRoom;
use crate::manifest::{
    FileEntry, MANIFEST_FILE, MANIFEST_VERSION, Manifest, Method, Part, SIGNATURE_FILE, are_in_order, is_a_part,
};
use crate::names::Names;
use age::stream::StreamWriter;
use age::{EncryptError, Encryptor};
use aws_lc_rs::digest;
use ornis_findings::Version;
use ornis_release_files::{Platform, Sha256};
use std::io::{Read, Write};
use zeroize::Zeroizing;

/// The bytes that are in memory at once.
const PIECE: usize = 64 * 1024;

/// What the manifest says of the whole backup.
#[derive(Clone, Debug)]
pub struct About {
    /// The name of the installation.
    pub installation: String,
    /// The one instant of everything.
    pub instant: BackupInstant,
    /// The row.
    pub row: Version,
    /// This computer.
    pub platform: Platform,
}

/// A backup that is being written to `W`.
pub struct BackupWriter<W: Write> {
    output: StreamWriter<W>,
    manifest: Manifest,
    names: Names,
    /// What the manifest still takes.
    room: ManifestRoom,
    /// One piece of a file at a time, which may hold a secret.
    piece: Zeroizing<Vec<u8>>,
}

/// The digest of what was read.
pub(crate) fn digest_of(context: digest::Context) -> Result<Sha256, BackupError> {
    let hex: String = context
        .finish()
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    Sha256::from_lower_hex(&hex).ok_or(BackupError::Format)
}

/// The checksum of a file that comes in pieces, for who keeps a backup and does not open it.
pub struct FileDigest(digest::Context);

impl Default for FileDigest {
    fn default() -> Self {
        Self(digest::Context::new(&digest::SHA256))
    }
}

impl FileDigest {
    /// Take the next `piece`.
    pub fn take(&mut self, piece: &[u8]) {
        self.0.update(piece);
    }

    /// The checksum of every piece.
    pub fn end(self) -> Result<Sha256, BackupError> {
        digest_of(self.0)
    }

    /// The checksum of everything in `content`.
    pub fn of(content: &mut dyn Read) -> Result<Sha256, BackupError> {
        let (mut digest, mut piece) = (Self::default(), vec![0; 64 * 1024]);
        loop {
            match content.read(&mut piece)? {
                0 => return digest.end(),
                read => digest.take(piece.get(..read).unwrap_or_default()),
            }
        }
    }
}

/// Write everything of `content`, which may hold a secret, to `output`, and overwrite the memory that it went through.
pub fn copy_wiped(content: &mut dyn Read, output: &mut dyn Write) -> std::io::Result<()> {
    let mut piece = Zeroizing::new(vec![0; PIECE]);
    loop {
        match content.read(&mut piece) {
            Ok(0) => return Ok(()),
            Ok(read) => output.write_all(piece.get(..read).unwrap_or_default())?,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
}

impl<W: Write> BackupWriter<W> {
    /// Begin a backup that only the two `recipients` open: the installation key and the recovery key.
    pub fn begin(output: W, recipients: [&Recipient; 2], about: About) -> Result<Self, BackupError> {
        let recipients = recipients.map(|recipient| recipient.inner() as &dyn age::Recipient);
        let encryptor = Encryptor::with_recipients(recipients.into_iter());
        let encryptor = encryptor.map_err(|error: EncryptError| match error {
            EncryptError::Io(error) => error.into(),
            _ => BackupError::Key,
        })?;
        let manifest = Manifest {
            manifest: MANIFEST_VERSION,
            installation: about.installation,
            instant: about.instant,
            row: about.row,
            platform: about.platform,
            parts: Vec::new(),
        };
        let mut room = ManifestRoom::default();
        if !room.take_exactly(&manifest) {
            return Err(BackupError::Format);
        }
        Ok(Self {
            output: encryptor.wrap_output(output)?,
            manifest,
            names: Names::default(),
            room,
            piece: Zeroizing::new(vec![0; PIECE]),
        })
    }

    fn names_of_parts(&self) -> impl Iterator<Item = &str> {
        self.manifest.parts.iter().map(|part| part.name.as_str())
    }

    /// Begin the part `name`, after the one before: first those of `ornis`, in their order, then those of the modules. The
    /// authority or the provider may be left out, when nobody can read them (BKP-5.13).
    pub fn part(&mut self, name: &str, version: Version, method: Method) -> Result<(), BackupError> {
        let known: Vec<&str> = self.names_of_parts().collect();
        let is_next = are_in_order(&[&known[..], &[name]].concat(), true);
        if !is_a_part(name) || !is_next || known.contains(&name) {
            return Err(BackupError::Name(name.to_owned()));
        }
        self.names = Names::default();
        let part = Part {
            name: name.to_owned(),
            version,
            method,
            files: Vec::new(),
        };
        if !self.room.take_exactly(&part) {
            return Err(BackupError::Files(name.to_owned()));
        }
        self.manifest.parts.push(part);
        self.header(format!("{name}/"), 0)
    }

    fn header(&mut self, path: String, bytes: u64) -> Result<(), BackupError> {
        let header = Entry { path, bytes }.header(self.manifest.instant);
        Ok(self.output.write_all(&header)?)
    }

    /// Whether `path`, of `bytes`, may come now in this part, and the whole path of the tar.
    fn begin_file(&mut self, path: &str, bytes: u64) -> Result<String, BackupError> {
        let part = self.manifest.parts.last().ok_or(BackupError::Format)?;
        self.names.add(path.strip_suffix('/').unwrap_or(path))?;
        // The caller gives them in byte order.
        if part.files.last().is_some_and(|last| last.path.as_str() >= path) {
            return Err(BackupError::Name(path.to_owned()));
        }
        let entry = FileEntry {
            path: path.to_owned(),
            bytes,
            // Every checksum is as long as this one.
            sha256: Sha256::of(&[]),
        };
        if !self.room.take_exactly(&entry) {
            return Err(BackupError::Files(part.name.clone()));
        }
        Ok(format!("{}/{path}", part.name))
    }

    fn end_file(&mut self, path: &str, bytes: u64, sha256: Sha256) {
        let path = path.to_owned();
        if let Some(part) = self.manifest.parts.last_mut() {
            part.files.push(FileEntry { path, bytes, sha256 });
        }
    }

    /// Add the empty folder `path` to this part, without the `/` at its end.
    pub fn empty_folder(&mut self, path: &str) -> Result<(), BackupError> {
        let path = format!("{path}/");
        let whole = self.begin_file(&path, 0)?;
        self.header(whole, 0)?;
        self.end_file(&path, 0, Sha256::of(&[]));
        Ok(())
    }

    /// Add the file `path` to this part: the first `bytes` of `content`. Less than that is an error.
    pub fn file(&mut self, path: &str, bytes: u64, content: &mut dyn Read) -> Result<(), BackupError> {
        let whole = self.begin_file(path, bytes)?;
        self.header(whole, bytes)?;
        let changed = || BackupError::Content(path.to_owned());
        let mut context = digest::Context::new(&digest::SHA256);
        let mut left = bytes;
        while left > 0 {
            let most = usize::try_from(left).unwrap_or(usize::MAX).min(self.piece.len());
            let room = self.piece.get_mut(..most).ok_or_else(changed)?;
            let read = content.read(room).map_err(|_| changed())?;
            let piece = self
                .piece
                .get(..read)
                .filter(|piece| !piece.is_empty())
                .ok_or_else(changed)?;
            context.update(piece);
            self.output.write_all(piece)?;
            left -= read as u64;
        }
        self.output.write_all(&[0; BLOCK][..padding(bytes)])?;
        self.end_file(path, bytes, digest_of(context)?);
        Ok(())
    }

    /// Write the manifest and its signature with `key`, and end the backup.
    pub fn finish(mut self, key: &SigningKey) -> Result<(Manifest, W), BackupError> {
        if !are_in_order(&self.names_of_parts().collect::<Vec<_>>(), false) {
            return Err(BackupError::Format);
        }
        let manifest = serde_json::to_vec(&self.manifest).map_err(|_| BackupError::Format)?;
        for (path, content) in [(MANIFEST_FILE, &manifest), (SIGNATURE_FILE, &key.sign(&manifest))] {
            self.header(path.to_owned(), content.len() as u64)?;
            self.output.write_all(content)?;
            self.output.write_all(&[0; BLOCK][..padding(content.len() as u64)])?;
        }
        self.output.write_all(&[0; 2 * BLOCK])?;
        let output = self.output.finish()?;
        Ok((self.manifest, output))
    }
}
