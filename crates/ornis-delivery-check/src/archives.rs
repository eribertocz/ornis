//! The archives of a release (DLV-2.3, DLV-3.5, DLV-5.5, DLV-14.4, DLV-14.11): each read once,
//! as a stream and never extracted, for its layout, its programs and, on Linux, the versions
//! of the GNU C library its programs need.

use crate::directory::ReleaseDirectory;
use crate::incomplete;
use ornis_archive::{ArchiveError, Entry, EntryKind, Limits, layout_findings, read_tar_gzip, read_zip};
use ornis_findings::{Code, Finding, ReleaseFileName, Rule};
use ornis_program_inspection::glibc_findings;
use ornis_release_files::{FileKind, NamedFile, Platform, ProgramName, Sha256, System};
use std::collections::BTreeMap;
use std::io::Read;

/// What the check keeps of one archive: the SHA-256 of each program of the sheet it holds at
/// its root, by program name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ArchivePrograms {
    /// The SHA-256 of each program found, by name.
    pub digests: BTreeMap<String, Sha256>,
}

/// The findings of one archive and what it holds.
pub(crate) struct ArchiveCheck {
    /// The findings of the archive.
    pub findings: Vec<Finding>,
    /// Its programs, when it could be read.
    pub programs: Option<ArchivePrograms>,
}

/// The program of the sheet a root entry is, when it is a regular file.
fn program_of<'a>(entry: &Entry, platform: Platform, programs: &'a [ProgramName]) -> Option<&'a ProgramName> {
    if !matches!(entry.kind(), EntryKind::File) {
        return None;
    }
    let path = entry.normalized_path();
    programs.iter().find(|program| program.file_name(platform) == path)
}

/// The entries of an archive and the content of the programs of the sheet it holds, by name.
type ReadArchive = (Vec<Entry>, BTreeMap<String, Vec<u8>>);

/// Reads an archive and keeps the content of the programs of the sheet.
fn read_archive(
    directory: &ReleaseDirectory,
    archive: &NamedFile,
    platform: Platform,
    programs: &[ProgramName],
) -> Result<ReadArchive, ArchiveError> {
    let mut contents = BTreeMap::new();
    let mut visit = |entry: &Entry, content: &mut dyn Read| {
        if let Some(program) = program_of(entry, platform, programs) {
            let mut bytes = Vec::new();
            content.read_to_end(&mut bytes)?;
            contents.insert(program.as_str().to_owned(), bytes);
        }
        Ok(())
    };
    let file = directory.open_file(&archive.name())?;
    let entries = if platform.system() == System::Windows {
        read_zip(file, Limits::DLV_14_11, &mut visit)?
    } else {
        read_tar_gzip(file, Limits::DLV_14_11, &mut visit)?
    };
    Ok((entries, contents))
}

/// The findings of an archive: its refusal, or its layout (DLV-3.5), the programs of the sheet
/// it lacks (`ORN_DLV_PROGRAM_MISSING`, DLV-5.5) and, on Linux, the versions of the GNU C
/// library they need (DLV-2.3). An archive that cannot be read in its format, and a Linux
/// program whose symbol versions cannot be read, are `ORN_DLV_CHECK_INCOMPLETE` (DLV-14.7).
pub(crate) fn archive_check(
    directory: &ReleaseDirectory,
    archive: &NamedFile,
    programs: &[ProgramName],
) -> ArchiveCheck {
    let (Some(name), FileKind::Archive(platform)) = (ReleaseFileName::new(archive.name()), archive.kind()) else {
        return ArchiveCheck {
            findings: Vec::new(),
            programs: None,
        };
    };
    let (entries, contents) = match read_archive(directory, archive, platform, programs) {
        Ok(read) => read,
        Err(error) => {
            return ArchiveCheck {
                findings: vec![error.finding(&name).unwrap_or_else(|| incomplete(name))],
                programs: None,
            };
        }
    };
    let mut findings = layout_findings(&name, &entries);
    if programs.iter().any(|program| !contents.contains_key(program.as_str())) {
        findings.push(Finding::new(Code::ProgramMissing, Rule::DLV_5_5, name.clone()));
    }
    if platform.system() == System::Linux {
        findings.extend(glibc(&name, &contents));
    }
    let digests = contents
        .iter()
        .map(|(program, bytes)| (program.clone(), Sha256::of(bytes)))
        .collect();
    ArchiveCheck {
        findings,
        programs: Some(ArchivePrograms { digests }),
    }
}

/// `ORN_DLV_GLIBC_TOO_NEW` once for the archive when one of its programs needs a newer GNU C
/// library; `ORN_DLV_CHECK_INCOMPLETE` once when the symbol versions of one cannot be read.
fn glibc(name: &ReleaseFileName, contents: &BTreeMap<String, Vec<u8>>) -> Vec<Finding> {
    let mut findings = Vec::new();
    for program in contents.values() {
        match glibc_findings(name, program) {
            Ok(found) => findings.extend(found),
            Err(_) => findings.push(incomplete(name.clone())),
        }
    }
    findings.sort_by_key(Finding::code);
    findings.dedup();
    findings
}
