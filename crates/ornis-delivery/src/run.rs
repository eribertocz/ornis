//! One run of `ornis-delivery check` (DLV-14.2, DLV-14.5, DLV-14.7): the release files, the
//! check, one line per rule group on standard output, the report and the exit code.

use crate::arguments::{Command, Source};
use crate::download::{Downloaded, download_release};
use crate::transport::Transport;
use ornis_delivery_check::{
    Conclusion, LITERAL_SHEET_NAME, ReleaseDirectory, check_directory, group_lines, incomplete, with_findings,
};
use ornis_findings::{Deliverer, ReleaseFileName, Report, Version};
use ornis_sigstore::Verifier;
use std::io::Write;
use std::path::{Path, PathBuf};

/// What a run uses besides its command: the verifier of signatures and its trust directory,
/// the transport of `--release` (made only when the command downloads), and the directory
/// that holds the files of a downloaded release.
pub struct Context<'a> {
    /// The verifier of signatures.
    pub verifier: &'a dyn Verifier,
    /// The trust directory of DLV-14.10.
    pub trust: &'a Path,
    /// Makes the transport of `--release`; `None` when it cannot be made.
    pub transport: &'a dyn Fn() -> Option<Box<dyn Transport>>,
    /// The directory a downloaded release is written into.
    pub downloads: &'a dyn Fn(Deliverer, &Version) -> PathBuf,
}

/// A directory of its own for the files of one downloaded release: new, under the system's
/// temporary directory, and named for the release and this process (DLV-14.15).
pub fn download_directory(module: Deliverer, version: &Version) -> PathBuf {
    let name = format!(
        "ornis-delivery-{}-{}-{}",
        module.as_str(),
        version.as_str(),
        std::process::id()
    );
    std::env::temp_dir().join(name)
}

/// Creates the download directory, only when it does not exist yet: on Unix, readable and
/// writable only by the user that runs the program (DLV-14.15).
fn create_own_directory(directory: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    let created = std::os::unix::fs::DirBuilderExt::mode(&mut std::fs::DirBuilder::new(), 0o700).create(directory);
    #[cfg(not(unix))]
    let created = std::fs::DirBuilder::new().create(directory);
    created
}

/// The report of a check that could not begin: `ORN_DLV_CHECK_INCOMPLETE` naming the sheet.
fn not_begun(sheet: &str) -> Report {
    let findings = ReleaseFileName::new(sheet).map(incomplete).into_iter().collect();
    Report::new(None, None, None, findings)
}

/// The report of the release files of a local directory.
fn check_local(path: &Path, context: &Context<'_>) -> Report {
    match ReleaseDirectory::open(path) {
        Ok(directory) => check_directory(&directory, context.trust, context.verifier),
        Err(_) => not_begun(LITERAL_SHEET_NAME),
    }
}

/// The report of a published release, downloaded into a directory of its own, removed after.
/// A directory that already exists is not used: the check does not begin.
fn check_published(module: Deliverer, version: &Version, context: &Context<'_>) -> Report {
    let sheet = format!("{}-{}-release.json", module.as_str(), version.as_str());
    let directory = (context.downloads)(module, version);
    let Some(transport) = (context.transport)() else {
        return not_begun(&sheet);
    };
    if create_own_directory(&directory).is_err() {
        return not_begun(&sheet);
    }
    let report = match download_release(module, version, transport.as_ref(), &directory) {
        Downloaded::Unlisted(finding) => Report::new(None, None, None, vec![finding]),
        Downloaded::Listed(findings) => with_findings(&check_local(&directory, context), findings),
    };
    let _ = std::fs::remove_dir_all(&directory);
    report
}

/// The report of a command.
pub fn report_of(command: &Command, context: &Context<'_>) -> Report {
    match &command.source {
        Source::Directory(path) => check_local(path, context),
        Source::Release(module, version) => check_published(*module, version, context),
    }
}

/// The one line `ornis-delivery --version` writes: `ornis-delivery <version>` and a line end
/// (DLV-14.16).
pub fn version_line() -> String {
    format!("ornis-delivery {}\n", env!("CARGO_PKG_VERSION"))
}

/// Runs a command: writes the lines to `output` and the report to its file, and gives the exit
/// code. A report that cannot be written is exit code 2.
pub fn run(command: &Command, context: &Context<'_>, output: &mut dyn Write) -> u8 {
    let report = report_of(command, context);
    let mut lines = String::new();
    for line in group_lines(report.findings()) {
        lines.push_str(&line);
        lines.push('\n');
    }
    let written = output.write_all(lines.as_bytes()).and_then(|()| output.flush());
    let reported = command
        .report
        .as_ref()
        .map_or(Ok(()), |file| std::fs::write(file, report.to_json()));
    if written.is_err() || reported.is_err() {
        return Conclusion::Incomplete.exit_code();
    }
    Conclusion::of(&report).exit_code()
}
