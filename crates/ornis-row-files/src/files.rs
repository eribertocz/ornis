//! The verification of the files of one row.

use crate::PROVIDER_FOLDER;
use crate::error::NotVerified;
use ornis_compatibility::{BundledProvider, Row, Status, Table, fit_findings, row_findings};
use ornis_delivery_check::signer_policy;
use ornis_findings::{Deliverer, Version};
use ornis_release_files::{ChecksumsFile, FileKind, NamedFile, Platform, Sha256};
use ornis_release_sheet::{ReleaseSheet, SheetReader};
use ornis_sigstore::{Request, Verdict, Verifier};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

/// The most bytes of a table or of a sheet.
const DOCUMENT_LIMIT: u64 = 16 << 20;
/// The ending of the signature of a file.
const SIGNATURE: &str = ".sigstore.json";

/// Copies one file, given its folder and its name, to a place where nobody else may replace it from then on, and says
/// where it is. A file that is not there, or that is not a file, is [`NotVerified::File`].
pub type Copying<'copies, E> = &'copies dyn Fn(&str, &str) -> Result<PathBuf, NotVerified<E>>;

/// The verified files of one release.
#[derive(Clone, Debug)]
pub struct VerifiedPart {
    /// Whose they are.
    pub deliverer: Deliverer,
    /// Its archive for this computer.
    pub archive: PathBuf,
    /// Its release sheet.
    pub sheet: ReleaseSheet,
    /// The bytes of the sheet.
    pub sheet_bytes: Vec<u8>,
}

/// The verified files of a row.
#[derive(Clone, Debug)]
pub struct VerifiedFiles {
    /// The exact bytes of its table.
    pub table: Vec<u8>,
    /// The files of `ornis` and of each module, in the order of the row.
    pub parts: Vec<VerifiedPart>,
    /// The program of the bundled provider, when the row brings it.
    pub provider: Option<PathBuf>,
}

/// The files of a row, laid out as its package (INS-1.10): `ornis/` with the table, and one folder for each module,
/// each file beside its signature.
pub struct FilesOfRow<'files, E> {
    /// The row that may be installed.
    pub version: &'files Version,
    /// The system of this computer.
    pub platform: Platform,
    /// Who verifies the signatures, offline.
    pub verifier: &'files dyn Verifier,
    /// The trust material (DLV-14.10).
    pub trust: &'files Path,
    /// The way to a copy of each file.
    pub copy: Copying<'files, E>,
}

/// A failure of the disk while a copy is read.
fn failed<E>(error: &std::io::Error) -> NotVerified<E> {
    NotVerified::Disk(error.kind())
}

/// The content of the copy `path`, of at most [`DOCUMENT_LIMIT`] bytes.
fn read(path: &Path) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let file = File::open(path).ok()?;
    file.take(DOCUMENT_LIMIT + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= DOCUMENT_LIMIT).then_some(bytes)
}

fn read_sheet(bytes: &[u8]) -> Option<ReleaseSheet> {
    SheetReader::new().ok()?.read(bytes).ok()
}

/// The SHA-256 of the copy `path`.
fn digest_of<E>(path: &Path) -> Result<Sha256, NotVerified<E>> {
    File::open(path)
        .and_then(Sha256::of_reader)
        .map_err(|error| failed(&error))
}

impl<E> FilesOfRow<'_, E> {
    /// Copy every file of the row for this computer, and verify it.
    pub fn verified(&self) -> Result<VerifiedFiles, NotVerified<E>> {
        let (table, bytes) = self.table()?;
        let row = table.row(self.version).ok_or(NotVerified::Row)?;
        if !self.may_be_installed(row) {
            return Err(NotVerified::Row);
        }
        // Nothing of its modules is read when it lacks one that every row has, or does not say which files are its own.
        if !row.names_its_sheets() || !row_findings(&row.set).is_empty() {
            return Err(NotVerified::Row);
        }
        let mut parts = vec![self.part((Deliverer::Ornis, self.version), None)?];
        for (module, version) in &row.set.modules {
            parts.push(self.part((Deliverer::Module(*module), version), row.sheet(*module))?);
        }
        let sheets: Vec<&ReleaseSheet> = parts.iter().map(|part| &part.sheet).collect();
        if !fit_findings(&sheets).is_empty() {
            return Err(NotVerified::Row);
        }
        let provider = row.set.bundled_provider.as_ref();
        Ok(VerifiedFiles {
            table: bytes,
            parts,
            provider: provider.map(|provider| self.provider(provider)).transpose()?,
        })
    }

    /// Copy the file `name` of a release of `deliverer` with its signature, and verify it. One that is not `named`, when
    /// the row names it, is refused whoever signed it, and before anything else is read (CMP-1.5).
    fn signed(
        &self,
        name: &str,
        (deliverer, version): (Deliverer, &Version),
        named: Option<Sha256>,
    ) -> Result<PathBuf, NotVerified<E>> {
        let unverified = || NotVerified::File(name.to_owned());
        let folder = deliverer.as_str();
        let file = (self.copy)(folder, name)?;
        if let Some(named) = named
            && digest_of(&file)? != named
        {
            return Err(unverified());
        }
        let signature = (self.copy)(folder, &format!("{name}{SIGNATURE}"))?;
        let policy = signer_policy(deliverer, version).ok_or_else(unverified)?;
        let request = Request::new(signature, self.trust, &file);
        match self.verifier.verify(&request, &policy) {
            Verdict::Verified => Ok(file),
            Verdict::SignatureInvalid | Verdict::SignerUnexpected | Verdict::Incomplete => Err(unverified()),
        }
    }

    /// The table of the row and its exact bytes.
    fn table(&self) -> Result<(Table, Vec<u8>), NotVerified<E>> {
        let name = format!("ornis-{}-compatibility.json", self.version.as_str());
        let file = self.signed(&name, (Deliverer::Ornis, self.version), None)?;
        let bytes = read(&file).ok_or_else(|| NotVerified::File(name.clone()))?;
        let table = Table::read(&bytes).map_err(|_| NotVerified::File(name))?;
        Ok((table, bytes))
    }

    /// Whether this version installs `row` on this computer (CMP-5, INS-1.9).
    fn may_be_installed(&self, row: &Row) -> bool {
        !matches!(row.status, Status::Withdrawn { .. }) && row.set.platforms.contains(&self.platform)
    }

    /// The program of the bundled provider for this computer, which the signed table names by its SHA-256: that one
    /// and no other (IDP-4.3). A provider whose program the table does not name is not installed.
    fn provider(&self, provider: &BundledProvider) -> Result<PathBuf, NotVerified<E>> {
        let named = provider.file(self.platform).ok_or(NotVerified::Row)?;
        let copy = (self.copy)(PROVIDER_FOLDER, &named.name)?;
        let is_that_one = digest_of(&copy)?.to_hex() == named.sha256;
        is_that_one
            .then_some(copy)
            .ok_or_else(|| NotVerified::File(named.name.clone()))
    }

    /// The verified files of one release: its sheet, its checksums and its archive for this computer,
    /// which agree with each other and with the row. Its sheet is `named`, when the row names it.
    fn part(
        &self,
        (deliverer, version): (Deliverer, &Version),
        named: Option<Sha256>,
    ) -> Result<VerifiedPart, NotVerified<E>> {
        let name = |kind| NamedFile::new(deliverer, version.clone(), kind).name();
        let file = |kind, named| self.signed(&name(kind), (deliverer, version), named);
        let sheet_file = file(FileKind::ReleaseSheet, named)?;
        let checksums_file = file(FileKind::Checksums, None)?;
        let archive = file(FileKind::Archive(self.platform), None)?;
        let archive_name = name(FileKind::Archive(self.platform));
        let unverified = |kind| NotVerified::File(name(kind));
        let sheet_bytes = read(&sheet_file).ok_or_else(|| unverified(FileKind::ReleaseSheet))?;
        let sheet = read_sheet(&sheet_bytes)
            .filter(|sheet| sheet.module() == deliverer && sheet.version() == version)
            .ok_or_else(|| unverified(FileKind::ReleaseSheet))?;
        let checksums = read(&checksums_file).and_then(|bytes| ChecksumsFile::parse(&bytes).ok());
        let checksums = checksums.ok_or_else(|| unverified(FileKind::Checksums))?;
        let digest = digest_of(&archive)?;
        let listed = sheet.files().iter().find(|file| file.name.as_str() == archive_name);
        let agree = checksums.digest_of(&archive_name) == Some(digest)
            && checksums.digest_of(&name(FileKind::ReleaseSheet)) == Some(Sha256::of(&sheet_bytes))
            && listed.is_some_and(|listed| listed.sha256 == digest);
        if !agree {
            return Err(NotVerified::File(archive_name));
        }
        Ok(VerifiedPart {
            deliverer,
            archive,
            sheet,
            sheet_bytes,
        })
    }
}
