//! Files and tools of Linux that only the system touches.

use crate::error::SystemError;
use ornis_clock::Deadline;
use std::fs::{File, OpenOptions, Permissions};
use std::io::{Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::Duration;

/// The longest time of one tool: more than the longest command of a service, which is that of a copy of the provider.
const LONGEST: Duration = Duration::from_secs(300);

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
    let mut running = command.stdout(Stdio::piped()).spawn()?;
    let written = running.stdout.take();
    // It is read while the tool runs: a tool whose pipe is full never ends.
    let reader = std::thread::spawn(move || {
        let mut text = Vec::new();
        let read = written.map(|mut written| written.read_to_end(&mut text));
        read.transpose().map(|_| text)
    });
    let status = ended(&mut running, LONGEST)?.ok_or(SystemError::Tool(name))?;
    if !status.success() {
        return Err(SystemError::Tool(name));
    }
    let text = reader.join().map_err(|_| SystemError::Tool(name))??;
    Ok(String::from_utf8_lossy(&text).into_owned())
}

/// Wait until `running` ends; `None` when it did not in `longest`, and was ended by force.
fn ended(running: &mut Child, longest: Duration) -> std::io::Result<Option<ExitStatus>> {
    let limit = Deadline::after(longest);
    let mut pause = Duration::from_millis(1);
    loop {
        if let Some(status) = running.try_wait()? {
            return Ok(Some(status));
        }
        if limit.remaining().is_none() {
            running.kill()?;
            running.wait()?;
            return Ok(None);
        }
        std::thread::sleep(pause);
        pause = (pause * 2).min(Duration::from_millis(50));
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

/// Write what will take the place of `path`, in a folder that only the system writes, beside it: with
/// `mode`, and on the disk when it returns. `prepare` may give the new file its owner first.
pub(crate) fn write_beside(
    path: &Path,
    bytes: &[u8],
    mode: u32,
    prepare: impl FnOnce(&File) -> std::io::Result<()>,
) -> Result<(), SystemError> {
    let new = unfinished(path);
    forget_beside(path)?;
    let written = (|| {
        // A new file, closed to everybody until its owner and its mode are given.
        let mut file = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&new)?;
        file.write_all(bytes)?;
        prepare(&file)?;
        file.set_permissions(Permissions::from_mode(mode))?;
        file.sync_all()
    })();
    if written.is_err() {
        let _removed = std::fs::remove_file(&new);
    }
    Ok(written?)
}

/// Delete what [`write_beside`] left for `path`.
pub(crate) fn forget_beside(path: &Path) -> Result<(), SystemError> {
    match std::fs::remove_file(unfinished(path)) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

/// Give what is beside `path` its place, on the disk when it returns.
pub(crate) fn put_in_place(path: &Path) -> Result<(), SystemError> {
    std::fs::rename(unfinished(path), path)?;
    path.parent().map_or(Ok(()), sync_names)
}

/// Replace `path` by `bytes` with `mode`, of the system.
pub(crate) fn replace_file(path: &Path, bytes: &[u8], mode: u32) -> Result<(), SystemError> {
    write_beside(path, bytes, mode, |_| Ok(()))?;
    put_in_place(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prc_5_4_a_tool_that_hangs_is_ended() {
        let mut hangs = Command::new("sleep").arg("600").spawn().expect("it runs");
        let ended_in_time = ended(&mut hangs, Duration::from_millis(50)).expect("asked");
        assert_eq!(ended_in_time, None);
        assert!(hangs.try_wait().expect("asked").is_some(), "it does not run any more");
    }

    #[test]
    fn prc_5_4_a_long_answer_of_a_tool_is_read_whole() {
        let text = run("/bin/sh", "sh", &["-c", "head -c 300000 /dev/zero | tr '\\0' x"]).expect("it ran");
        assert_eq!(text.len(), 300_000);
        assert_eq!(run("/bin/false", "false", &[]).err(), Some(SystemError::Tool("false")));
    }
}
