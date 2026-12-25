//! Private keys: kept out of every log and message, and written only with the permissions of
//! PRC-5.4 (PRI-6, ENG-1.15).

use std::fmt;
use std::io::Write;
use std::path::Path;

/// A private key in PKCS #8 PEM. Its `Debug` form never shows the key, and its memory is overwritten when
/// it is dropped.
#[derive(Clone, PartialEq, Eq)]
pub struct SecretKey(String);

impl Drop for SecretKey {
    fn drop(&mut self) {
        let mut bytes = std::mem::take(&mut self.0).into_bytes();
        bytes.fill(0);
        // Without a reader the compiler may leave out what nobody sees.
        std::hint::black_box(&bytes);
    }
}

impl SecretKey {
    /// The key `pem`.
    pub(crate) const fn new(pem: String) -> Self {
        Self(pem)
    }

    /// The key that the text `pem` holds, given back by the place that keeps it.
    pub const fn from_pem(pem: String) -> Self {
        Self(pem)
    }

    /// The key kept in the file `path` by [`Self::write_to`] (PRT-3.5).
    pub fn read_from(path: &Path) -> std::io::Result<Self> {
        std::fs::read_to_string(path).map(Self)
    }

    /// The key in PEM, to be handed only to the place that keeps it.
    pub fn expose_pem(&self) -> &str {
        &self.0
    }

    /// Write the key to `path`, readable and writable by its owner only (mode `0600`, in a
    /// folder of mode `0700` it creates where missing; on Windows, explicit entries for SYSTEM
    /// and Administrators only, PRC-5.4). The file must not exist yet.
    pub fn write_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(folder) = path.parent() {
            create_private_folder(folder)?;
        }
        let mut file = private_file_options().open(path)?;
        file.write_all(self.0.as_bytes())?;
        file.sync_all()?;
        drop(file);
        #[cfg(windows)]
        ornis_windows::protect(path, &[])?;
        Ok(())
    }
}

impl fmt::Debug for SecretKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SecretKey(..)")
    }
}

/// The options of a new private file.
fn private_file_options() -> std::fs::OpenOptions {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options
}

/// Create `folder` and its parents where missing, the new ones of mode `0700`.
fn create_private_folder(folder: &Path) -> std::io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(folder)
}
