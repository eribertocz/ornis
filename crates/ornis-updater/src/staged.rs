//! The files of a row, copied to a folder that only the updater writes and verified there (PRC-5.5,
//! INS-1.3). What was given is read once: a file replaced afterwards changes nothing.

use crate::refusal::Refusal;
use ornis_findings::{Deliverer, Version};
use ornis_module::Owner;
use ornis_release_files::Platform;
use ornis_row_files::{FilesOfRow, NotVerified, VerifiedPart};
use ornis_services::{Part, RowFiles, SystemError, open_foreign};
use ornis_sigstore::Verifier;
use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

/// The most bytes of one file: that of a file of a GitHub release (INS-1.12).
const FILE_LIMIT: u64 = 2 << 30;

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
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

impl From<NotVerified<Self>> for Refusal {
    fn from(not_verified: NotVerified<Self>) -> Self {
        match not_verified {
            NotVerified::File(name) => Self::Unverified(name),
            NotVerified::Row => Self::RowRefused,
            NotVerified::Disk(kind) => Self::System(SystemError::Failed(kind, None)),
            NotVerified::Copy(refusal) => refusal,
        }
    }
}

/// Copy the file `name` of `folder` from `given` to `copies`, where nobody may replace it from then on.
fn copy(given: &Path, copies: &Path, (folder, name): (&str, &str)) -> Result<PathBuf, NotVerified<Refusal>> {
    let unverified = || NotVerified::File(name.to_owned());
    let failed = |error: std::io::Error| NotVerified::Copy(error.into());
    // A link, a pipe or a folder in its place is not the file.
    let given = open_foreign(&given.join(folder).join(name)).map_err(|_| unverified())?;
    let own = copies.join(folder);
    std::fs::create_dir_all(&own).map_err(failed)?;
    let path = own.join(name);
    let mut copy = File::create_new(&path).map_err(failed)?;
    let copied = std::io::copy(&mut given.take(FILE_LIMIT + 1), &mut copy).map_err(failed)?;
    if copied > FILE_LIMIT {
        Err(unverified())
    } else {
        Ok(path)
    }
}

fn part_of(part: VerifiedPart) -> Part {
    Part {
        owner: match part.deliverer {
            Deliverer::Ornis => Owner::Ornis,
            Deliverer::Module(module) => Owner::Module(module),
        },
        archive: part.archive,
        sheet: part.sheet,
        sheet_bytes: part.sheet_bytes,
    }
}

impl RowSource for StagedRow<'_> {
    fn verified(&self) -> Result<VerifiedRow, Refusal> {
        self.clear()?;
        let files = FilesOfRow {
            version: &self.version,
            platform: self.platform,
            verifier: self.verifier,
            trust: &self.trust,
            copy: &|folder, name| copy(&self.given, &self.copies, (folder, name)),
        };
        let files = files.verified()?;
        Ok(VerifiedRow {
            version: self.version.clone(),
            files: RowFiles {
                table: files.table,
                parts: files.parts.into_iter().map(part_of).collect(),
                provider: files.provider,
            },
        })
    }

    fn clear(&self) -> Result<(), Refusal> {
        delete(&self.copies)
    }
}
