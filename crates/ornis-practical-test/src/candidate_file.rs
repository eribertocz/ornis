//! Step 1, the candidate (PRT-3.1): its file for this platform, downloaded into `<files>` and
//! kept only when its SHA-256 is the pinned one.

use crate::catalog::{Key, Message};
use crate::download::Fetch;
use crate::layout::Layout;
use crate::output::Output;
use crate::permissions::{PROGRAM_MODE, create_private_folder, restrict};
use crate::pins::{Pin, PinnedFile};
use crate::secrets::hexadecimal;
use crate::steps::StepFailed;
use aws_lc_rs::digest::{SHA256, digest};
use std::path::{Path, PathBuf};

/// The lower-case hexadecimal SHA-256 of `bytes`.
pub fn sha256_hexadecimal(bytes: &[u8]) -> String {
    hexadecimal(digest(&SHA256, bytes).as_ref())
}

/// Whether the file at `path` exists and has the SHA-256 `expected`.
fn holds(path: &Path, expected: &str) -> bool {
    std::fs::read(path).is_ok_and(|bytes| sha256_hexadecimal(&bytes) == expected)
}

/// The folders of the data of the candidate, each private (PRT-2.8).
pub fn create_folders(layout: &Layout) -> std::io::Result<()> {
    for folder in [
        layout.data().to_path_buf(),
        layout.candidate_folder(),
        layout.files(),
        layout.credentials(),
    ] {
        create_private_folder(&folder)?;
    }
    Ok(())
}

/// Get the program of the candidate for `platform` into `<files>` and give its path. A platform
/// with no file prints `practical-test.no-file`; a file whose SHA-256 differs from the pinned
/// one is removed, never run, and prints `practical-test.mismatch`.
pub fn get_candidate(
    pin: &Pin,
    platform: &str,
    layout: &Layout,
    fetch: &dyn Fetch,
    output: &mut dyn Output,
) -> Result<PathBuf, StepFailed> {
    let Some(file) = pin.file_of(platform) else {
        output.line(&Message::new(Key::NoFile).with("candidate", pin.candidate.clone()));
        return Err(StepFailed);
    };
    create_folders(layout).map_err(|_| StepFailed)?;
    let path = layout.program(file.program_name());
    if !holds(&path, &file.sha256) {
        download(file, &path, fetch, &pin.candidate, output)?;
    }
    restrict(&path, PROGRAM_MODE).map_err(|_| StepFailed)?;
    Ok(path)
}

/// Download `file` to `path` when its SHA-256 is the pinned one.
fn download(
    file: &PinnedFile,
    path: &Path,
    fetch: &dyn Fetch,
    candidate: &str,
    output: &mut dyn Output,
) -> Result<(), StepFailed> {
    let _stale = std::fs::remove_file(path);
    let bytes = fetch.fetch(&file.url).map_err(|_| StepFailed)?;
    if sha256_hexadecimal(&bytes) != file.sha256 {
        output.line(&Message::new(Key::Mismatch).with("candidate", candidate.to_owned()));
        return Err(StepFailed);
    }
    std::fs::write(path, &bytes).map_err(|_| StepFailed)
}
