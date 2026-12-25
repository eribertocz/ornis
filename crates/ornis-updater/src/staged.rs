//! The files of a row, copied to a folder that only the updater writes and verified there (PRC-5.5,
//! INS-1.3). What was given is read once: a file replaced afterwards changes nothing.

use crate::refusal::Refusal;
use ornis_compatibility::{BundledProvider, Row, Status, Table};
use ornis_delivery_check::signer_policy;
use ornis_findings::{Deliverer, Module, Version};
use ornis_module::Owner;
use ornis_release_files::{ChecksumsFile, FileKind, NamedFile, Platform, Sha256};
use ornis_release_sheet::{ReleaseSheet, SheetReader};
use ornis_services::{Part, RowFiles, SystemError, open_foreign};
use ornis_sigstore::{Request, Verdict, Verifier};
use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

/// The most bytes of one file: that of a file of a GitHub release (INS-1.12).
const FILE_LIMIT: u64 = 2 << 30;
/// The most bytes of a table or of a sheet.
const DOCUMENT_LIMIT: u64 = 16 << 20;
/// The ending of the signature of a file.
const SIGNATURE: &str = ".sigstore.json";

/// A row whose every file is verified.
#[derive(Clone, Debug)]
pub struct VerifiedRow {
    /// The version of `ornis`, which identifies it.
    pub version: Version,
    /// Its table, the files of `ornis` and of each module, and the program of the provider.
    pub files: RowFiles,
}

/// Where the files of a row come from.
pub trait RowSource {
    /// Copy the files and verify them. It installs nothing.
    fn verified(&self) -> Result<VerifiedRow, Refusal>;

    /// Delete the copies.
    fn clear(&self) -> Result<(), Refusal>;
}

/// The files of a folder laid out as the package of a row (INS-1.10): `ornis/` with the table, and one
/// folder for each module, each file beside its signature.
pub struct StagedRow<'updater> {
    /// The folder that was given. Whoever wrote it is not trusted.
    pub given: PathBuf,
    /// The folder of the copies, inside that of the updater.
    pub copies: PathBuf,
    /// The row that may be installed: that of this program (CMP-1.2).
    pub version: Version,
    /// The system of this computer.
    pub platform: Platform,
    /// Who verifies the signatures, offline.
    pub verifier: &'updater dyn Verifier,
    /// The trust material (DLV-14.10).
    pub trust: PathBuf,
}

/// The copies that an earlier start left, when nothing is to be installed.
pub struct Leftovers(pub PathBuf);

impl RowSource for Leftovers {
    fn verified(&self) -> Result<VerifiedRow, Refusal> {
        Err(Refusal::NotInThisVersion)
    }

    fn clear(&self) -> Result<(), Refusal> {
        delete(&self.0)
    }
}

/// Delete `folder` and everything in it; one that does not exist is already deleted.
fn delete(folder: &Path) -> Result<(), Refusal> {
    match std::fs::remove_dir_all(folder) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(failed(&error)),
        _ => Ok(()),
    }
}

/// A failure of the disk while the files are copied.
fn failed(error: &std::io::Error) -> Refusal {
    Refusal::System(SystemError::Failed(error.kind()))
}

/// The content of the copy `path`, of at most [`DOCUMENT_LIMIT`] bytes.
fn read(path: &Path) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let file = File::open(path).ok()?;
    file.take(DOCUMENT_LIMIT + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= DOCUMENT_LIMIT).then_some(bytes)
}

impl StagedRow<'_> {
    /// Copy the file `name` of `folder`, which nobody may replace from then on.
    fn copy(&self, folder: &str, name: &str) -> Result<PathBuf, Refusal> {
        let unverified = || Refusal::Unverified(name.to_owned());
        // A link, a pipe or a folder in its place is not the file.
        let given = open_foreign(&self.given.join(folder).join(name)).map_err(|_| unverified())?;
        let own = self.copies.join(folder);
        std::fs::create_dir_all(&own).map_err(|error| failed(&error))?;
        let path = own.join(name);
        let mut copy = File::create_new(&path).map_err(|error| failed(&error))?;
        let copied = std::io::copy(&mut given.take(FILE_LIMIT + 1), &mut copy).map_err(|error| failed(&error))?;
        if copied > FILE_LIMIT {
            Err(unverified())
        } else {
            Ok(path)
        }
    }

    /// Copy the file `name` of a release of `deliverer` with its signature, and verify it.
    fn signed(&self, folder: &str, name: &str, deliverer: Deliverer, version: &Version) -> Result<PathBuf, Refusal> {
        let unverified = || Refusal::Unverified(name.to_owned());
        let file = self.copy(folder, name)?;
        let signature = self.copy(folder, &format!("{name}{SIGNATURE}"))?;
        let policy = signer_policy(deliverer, version).ok_or_else(unverified)?;
        let request = Request::new(signature, &self.trust, &file);
        match self.verifier.verify(&request, &policy) {
            Verdict::Verified => Ok(file),
            Verdict::SignatureInvalid | Verdict::SignerUnexpected | Verdict::Incomplete => Err(unverified()),
        }
    }

    /// The table of the row and its exact bytes.
    fn table(&self) -> Result<(Table, Vec<u8>), Refusal> {
        let name = format!("ornis-{}-compatibility.json", self.version.as_str());
        let file = self.signed("ornis", &name, Deliverer::Ornis, &self.version)?;
        let bytes = read(&file).ok_or_else(|| Refusal::Unverified(name.clone()))?;
        let table = Table::read(&bytes).map_err(|_| Refusal::Unverified(name))?;
        Ok((table, bytes))
    }

    /// Whether this version installs `row` on this computer (CMP-5, INS-1.9).
    fn may_be_installed(&self, row: &Row) -> bool {
        !matches!(row.status, Status::Withdrawn { .. }) && row.set.platforms.contains(&self.platform)
    }

    /// The program of the bundled provider for this computer, which the signed table names by its SHA-256: that one
    /// and no other (IDP-4.3). A provider whose program the table does not name is not installed.
    fn provider(&self, provider: &BundledProvider) -> Result<PathBuf, Refusal> {
        let named = provider.file(self.platform).ok_or(Refusal::RowRefused)?;
        let copy = self.copy(Owner::Provider.as_str(), &named.name)?;
        let digest = File::open(&copy)
            .and_then(Sha256::of_reader)
            .map_err(|error| failed(&error))?;
        let is_that_one = digest.to_hex() == named.sha256;
        is_that_one
            .then_some(copy)
            .ok_or_else(|| Refusal::Unverified(named.name.clone()))
    }

    /// The verified files of one release: its sheet, its checksums and its archive for this computer,
    /// which agree with each other and with the row.
    fn part(&self, deliverer: Deliverer, version: &Version) -> Result<Part, Refusal> {
        let folder = deliverer.as_str();
        let name = |kind| NamedFile::new(deliverer, version.clone(), kind).name();
        let file = |kind| self.signed(folder, &name(kind), deliverer, version);
        let (sheet_file, checksums_file) = (file(FileKind::ReleaseSheet)?, file(FileKind::Checksums)?);
        let archive = file(FileKind::Archive(self.platform))?;
        let archive_name = name(FileKind::Archive(self.platform));
        let unverified = |kind| Refusal::Unverified(name(kind));
        let sheet_bytes = read(&sheet_file).ok_or_else(|| unverified(FileKind::ReleaseSheet))?;
        let sheet = read_sheet(&sheet_bytes)
            .filter(|sheet| sheet.module() == deliverer && sheet.version() == version)
            .ok_or_else(|| unverified(FileKind::ReleaseSheet))?;
        let checksums = read(&checksums_file).and_then(|bytes| ChecksumsFile::parse(&bytes).ok());
        let checksums = checksums.ok_or_else(|| unverified(FileKind::Checksums))?;
        let digest = File::open(&archive)
            .and_then(Sha256::of_reader)
            .map_err(|error| failed(&error))?;
        let listed = sheet.files().iter().find(|file| file.name.as_str() == archive_name);
        let agree = checksums.digest_of(&archive_name) == Some(digest)
            && checksums.digest_of(&name(FileKind::ReleaseSheet)) == Some(Sha256::of(&sheet_bytes))
            && listed.is_some_and(|listed| listed.sha256 == digest);
        if !agree {
            return Err(Refusal::Unverified(archive_name));
        }
        Ok(Part {
            owner: owner_of(deliverer),
            archive,
            sheet,
            sheet_bytes,
        })
    }
}

const fn owner_of(deliverer: Deliverer) -> Owner {
    match deliverer {
        Deliverer::Ornis => Owner::Ornis,
        Deliverer::Module(module) => Owner::Module(module),
    }
}

fn read_sheet(bytes: &[u8]) -> Option<ReleaseSheet> {
    SheetReader::new().ok()?.read(bytes).ok()
}

impl RowSource for StagedRow<'_> {
    fn verified(&self) -> Result<VerifiedRow, Refusal> {
        self.clear()?;
        let (table, bytes) = self.table()?;
        let row = table.row(&self.version).ok_or(Refusal::RowRefused)?;
        if !self.may_be_installed(row) {
            return Err(Refusal::RowRefused);
        }
        let mut parts = vec![self.part(Deliverer::Ornis, &self.version)?];
        let modules: &[(Module, Version)] = &row.set.modules;
        for (module, version) in modules {
            parts.push(self.part(Deliverer::Module(*module), version)?);
        }
        let provider = row.set.bundled_provider.as_ref();
        Ok(VerifiedRow {
            version: self.version.clone(),
            files: RowFiles {
                table: bytes,
                parts,
                provider: provider.map(|provider| self.provider(provider)).transpose()?,
            },
        })
    }

    fn clear(&self) -> Result<(), Refusal> {
        delete(&self.copies)
    }
}
