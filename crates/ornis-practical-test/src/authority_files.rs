//! Step 2, the authority (PRT-4.1, PRT-3.5, PRT-3.6): the root certificate, the intermediate and
//! its key kept in `<data>/authority/` with the installation they were made for; the root key is
//! never written.

use crate::permissions::{create_private_folder, replace_secret, write_secret};
use ornis_authority::{AuthorityError, AuthorityLifetimes, Certificate, Intermediate, SecretKey, create_authority};
use ornis_clock::Clock;
use ornis_names::InstallationName;
use std::path::Path;
use std::time::Duration;

/// A year of 365 days.
const YEAR: Duration = Duration::from_secs(365 * 24 * 60 * 60);
/// The lifetimes of NET-2.3 [Default]: the root 20 years, the intermediate 10.
pub const LIFETIMES: AuthorityLifetimes = AuthorityLifetimes {
    root: Duration::from_secs(20 * YEAR.as_secs()),
    intermediate: Duration::from_secs(10 * YEAR.as_secs()),
};

/// The file of the installation the authority was made for.
pub const INSTALLATION_FILE: &str = "installation";
/// The file of the root certificate, served at `/root`.
pub const ROOT_FILE: &str = "root.pem";
/// The file of the intermediate certificate.
pub const INTERMEDIATE_FILE: &str = "intermediate.pem";
/// The file of the key of the intermediate.
pub const INTERMEDIATE_KEY_FILE: &str = "intermediate-key.pem";

/// The authority of this run.
#[derive(Debug)]
pub struct Authority {
    /// The root certificate.
    pub root: Certificate,
    /// The intermediate, which issues the leaves.
    pub intermediate: Intermediate,
    /// Whether this run replaced the authority of another installation (PRT-3.6).
    pub changed_address: bool,
}

/// Why the authority could not be made or read.
#[derive(Debug)]
pub enum AuthorityFilesError {
    /// The authority itself failed.
    Authority(AuthorityError),
    /// A file could not be written or read.
    File,
}

impl From<AuthorityError> for AuthorityFilesError {
    fn from(error: AuthorityError) -> Self {
        Self::Authority(error)
    }
}

impl From<std::io::Error> for AuthorityFilesError {
    fn from(_: std::io::Error) -> Self {
        Self::File
    }
}

/// The authority kept in `folder` when it was made for `installation`; otherwise a new one,
/// written in place of the old (PRT-3.5, PRT-3.6).
pub fn authority_of(
    folder: &Path,
    installation: &InstallationName,
    clock: &dyn Clock,
) -> Result<Authority, AuthorityFilesError> {
    let kept = std::fs::read_to_string(folder.join(INSTALLATION_FILE)).ok();
    if kept.as_deref() == Some(installation.as_str()) {
        let key = SecretKey::read_from(&folder.join(INTERMEDIATE_KEY_FILE))?;
        let intermediate_pem = std::fs::read_to_string(folder.join(INTERMEDIATE_FILE))?;
        let root_pem = std::fs::read_to_string(folder.join(ROOT_FILE))?;
        return Ok(Authority {
            root: Certificate::from_pem(&root_pem)?,
            intermediate: Intermediate::restore(installation, &intermediate_pem, key)?,
            changed_address: false,
        });
    }
    let created = create_authority(installation, LIFETIMES, clock)?;
    create_private_folder(folder)?;
    for name in [INSTALLATION_FILE, ROOT_FILE, INTERMEDIATE_FILE, INTERMEDIATE_KEY_FILE] {
        match std::fs::remove_file(folder.join(name)) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
    }
    created
        .intermediate
        .key()
        .write_to(&folder.join(INTERMEDIATE_KEY_FILE))?;
    write_secret(
        &folder.join(INTERMEDIATE_FILE),
        created.intermediate.certificate().pem().as_bytes(),
    )?;
    write_secret(&folder.join(ROOT_FILE), created.root.pem().as_bytes())?;
    replace_secret(&folder.join(INSTALLATION_FILE), installation.as_str().as_bytes())?;
    Ok(Authority {
        root: created.root,
        intermediate: created.intermediate,
        changed_address: kept.is_some(),
    })
}
