//! The check of the checksums file against the files of a release (DLV-4.1).

use crate::checksums::ChecksumsFile;
use crate::digest::Sha256;
use crate::name::{Classified, FileKind, classify};
use ornis_findings::{Code, Finding, ReleaseFileName, Rule};
use std::collections::BTreeMap;

/// What a name listed in the checksums file is, against the files present.
enum Listed {
    /// A file of DLV-3.2 or DLV-3.3 other than the checksums file: it must be listed.
    Required,
    /// Another attached file of DLV-3.4: it may be listed.
    Attached,
    /// The checksums file, a signature, a reserved name that is not valid, or a release file
    /// that is not present: it must not be listed.
    Unknown,
}

fn listed(name: &str, present: &BTreeMap<String, Sha256>) -> Listed {
    match classify(name) {
        Ok(Classified::Release(file)) if file.kind() == FileKind::Checksums => Listed::Unknown,
        Ok(Classified::Release(_)) if present.contains_key(name) => Listed::Required,
        Ok(Classified::Attached) => Listed::Attached,
        Ok(Classified::Release(_) | Classified::Signature(_)) | Err(_) => Listed::Unknown,
    }
}

/// The findings of DLV-4.1 for the checksums file `name` with this content, against the files of
/// the release, each by its name and its SHA-256 (the checksums file among them or not).
///
/// `ORN_DLV_CHECKSUMS_FORMAT`, once and for the checksums file, when the format is broken, when
/// a file of DLV-3.2 or DLV-3.3 is not listed, or when a name is listed that must not be;
/// `ORN_DLV_CHECKSUM_MISMATCH`, naming the file, for every present file whose SHA-256 differs
/// from its line. An attached file listed but absent is not verified.
pub fn check_checksums(name: &ReleaseFileName, content: &[u8], present: &BTreeMap<String, Sha256>) -> Vec<Finding> {
    let format = || Finding::new(Code::ChecksumsFormat, Rule::DLV_4_1, name.clone());
    let Ok(file) = ChecksumsFile::parse(content) else {
        return vec![format()];
    };
    let unlisted = present.keys().any(|present_name| {
        matches!(listed(present_name, present), Listed::Required) && file.digest_of(present_name).is_none()
    });
    let unknown = file
        .lines()
        .iter()
        .any(|line| matches!(listed(line.name(), present), Listed::Unknown));
    let mismatches = file.lines().iter().filter_map(|line| {
        if matches!(listed(line.name(), present), Listed::Unknown) {
            return None;
        }
        let actual = present.get(line.name())?;
        (*actual != line.sha256()).then(|| ReleaseFileName::new(line.name()))?
    });
    let mut findings: Vec<Finding> = (unlisted || unknown).then(format).into_iter().collect();
    findings.extend(mismatches.map(|file| Finding::new(Code::ChecksumMismatch, Rule::DLV_4_1, file)));
    findings.sort_by(|first, second| first.file().as_bytes().cmp(second.file().as_bytes()));
    findings
}
