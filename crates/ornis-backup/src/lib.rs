//! The format of a backup (BKP-2): one file of `age` for two post-quantum recipients, which holds an uncompressed tar
//! with one folder for each part, `manifest.json` and `manifest.sig`.
//!
//! [`BackupWriter`] makes one from what it is given, and [`read_backup`] reads one and trusts nothing of it: every
//! byte of the archive has the one form that the writer gives it, the manifest is signed by the key that is expected,
//! and every file is one that the manifest names. Neither touches the system: who calls them opens the files.
//!
//! Beside the format, what is decided without touching anything: the names that travel (BKP-2.7), the backups that are
//! kept (BKP-1.1), and the groups and the sheet of the recovery key (BKP-2.2, BKP-2.3).
#![forbid(unsafe_code)]

mod archive;
pub mod digits;
mod error;
mod file_key;
mod header;
mod instant;
mod keys;
mod limit;
mod manifest;
mod names;
mod openers;
mod pieces;
mod reading;
mod retention;
mod sheet;
mod writing;

pub use error::BackupError;
pub use file_key::FileKey;
pub use instant::{BackupInstant, archive_name, backup_name};
pub use keys::{InstallationKey, Recipient, RecoveryKey, Signer, SigningKey};
pub use limit::{MANIFEST_LIMIT, ManifestRoom};
pub use manifest::{
    AUTHORITY, FileEntry, MANIFEST_FILE, MANIFEST_VERSION, Manifest, Method, ORNIS, PROVIDER, Part, RECORD, SECRETS,
    SIGNATURE_FILE,
};
pub use names::{COMPONENT_LIMIT, Names, PATH_LIMIT};
pub use openers::{Opener, Signed, Signers};
pub use pieces::{Receiving, Sending};
pub use reading::{Checked, Place, read_backup, read_opened};
pub use retention::{Good, Kept, to_delete};
pub use sheet::{RecoveryGroups, sheet_code};
pub use writing::{About, BackupWriter, FileDigest, copy_wiped};
