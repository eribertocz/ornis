//! Files and tools of Linux that only the system touches.

use crate::error::SystemError;
use std::fs::{File, OpenOptions, Permissions};
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Run a tool of the system, with none of the variables of this process, and give what it writes.
/// What it says of a failure is for nobody: it could hold anything.
pub(crate) fn run(program: &str, name: &'static str, arguments: &[&str]) -> Result<String, SystemError> {
    let mut command = Command::new(program);
    command
        .args(arguments)
        .env_clear()
        .env("LC_ALL", "C")
        .env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin");
    command.current_dir("/").stdin(Stdio::null()).stderr(Stdio::null());
    let output = command.output()?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(SystemError::Tool(name))
    }
}

/// The unfinished copy of `path`: no key and no name of a unit begins with a point.
pub(crate) fn unfinished(path: &Path) -> PathBuf {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    path.with_file_name(format!(".new-{name}"))
}

/// Bring the names of `folder` to the disk.
pub(crate) fn sync_names(folder: &Path) -> Result<(), SystemError> {
    Ok(File::open(folder)?.sync_all()?)
}

/// Replace `path`, in a folder that only the system writes, by `bytes` with `mode`, on the disk when
/// it returns. `prepare` may give the new file its owner before it takes the place of the old one.
pub(crate) fn replace_with(
    path: &Path,
    bytes: &[u8],
    mode: u32,
    prepare: impl FnOnce(&File) -> std::io::Result<()>,
) -> Result<(), SystemError> {
    let new = unfinished(path);
    if let Err(error) = std::fs::remove_file(&new)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        return Err(error.into());
    }
    let written = (|| {
        // A new file, closed to everybody until its owner and its mode are given.
        let mut file = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&new)?;
        file.write_all(bytes)?;
        prepare(&file)?;
        file.set_permissions(Permissions::from_mode(mode))?;
        file.sync_all()?;
        std::fs::rename(&new, path)
    })();
    if let Err(error) = written {
        let _removed = std::fs::remove_file(&new);
        return Err(error.into());
    }
    path.parent().map_or(Ok(()), sync_names)
}

/// Replace `path` by `bytes` with `mode`, of the system.
pub(crate) fn replace_file(path: &Path, bytes: &[u8], mode: u32) -> Result<(), SystemError> {
    replace_with(path, bytes, mode, |_| Ok(()))
}
