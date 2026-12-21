//! The permissions of `<data>` (PRT-2.8): on Linux root's folders of mode `0700`, keys and
//! secrets `0600` and the candidate's program `0755`; on Windows explicit, non-inherited entries
//! for SYSTEM and Administrators only, through the door of TEC-3.

use std::io::Write;
use std::path::Path;

/// The mode of a private folder on Linux.
pub const FOLDER_MODE: u32 = 0o700;
/// The mode of a key or a secret on Linux.
pub const SECRET_MODE: u32 = 0o600;
/// The mode of the candidate's program on Linux.
pub const PROGRAM_MODE: u32 = 0o755;

/// Create `folder` and its parents where missing, each new one private, and make `folder`
/// itself private even when it existed.
pub fn create_private_folder(folder: &Path) -> std::io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(FOLDER_MODE);
    }
    builder.create(folder)?;
    restrict(folder, FOLDER_MODE)
}

/// Write `content` to the new file `path`, private (mode `0600` on Linux).
pub fn write_secret(path: &Path, content: &[u8]) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(SECRET_MODE);
    }
    let mut file = options.open(path)?;
    file.write_all(content)?;
    file.sync_all()?;
    drop(file);
    restrict(path, SECRET_MODE)
}

/// Replace the private file `path` with `content`.
pub fn replace_secret(path: &Path, content: &[u8]) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    write_secret(path, content)
}

/// Give `path` the mode `mode` on Linux; on Windows, explicit entries for SYSTEM and
/// Administrators only (PRT-2.8).
pub fn restrict(path: &Path, mode: u32) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
    }
    #[cfg(windows)]
    {
        let _mode = mode;
        ornis_windows::protect(path, &[])
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _unused = (path, mode);
        Ok(())
    }
}
