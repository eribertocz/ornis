//! The files the sheet lists against the files of the release (DLV-5.4): every archive, bill of
//! materials and image listed once, present, and with the SHA-256 of the file.

use ornis_findings::{Code, Finding, ReleaseFileName, Rule};
use ornis_release_files::{FileKind, NamedFile, Sha256};
use ornis_release_sheet::ReleaseSheet;
use std::collections::BTreeMap;

/// `ORN_DLV_FILE_MISSING` for every file the sheet lists that is absent;
/// `ORN_DLV_CHECKSUM_MISMATCH` for every listed file whose SHA-256 is not the sheet's; and
/// `ORN_DLV_FILE_UNLISTED` for every present archive, bill of materials or image the sheet does
/// not list. `present` holds the SHA-256 of every present file, by name.
pub(crate) fn listing_findings(
    sheet: &ReleaseSheet,
    files: &[NamedFile],
    present: &BTreeMap<String, Sha256>,
) -> Vec<Finding> {
    let mut findings = Vec::new();
    for entry in sheet.files() {
        let Some(name) = ReleaseFileName::new(entry.name.as_str()) else {
            continue;
        };
        match present.get(entry.name.as_str()) {
            None => findings.push(Finding::new(Code::FileMissing, Rule::DLV_5_4, name)),
            Some(digest) if *digest != entry.sha256 => {
                findings.push(Finding::new(Code::ChecksumMismatch, Rule::DLV_5_4, name));
            }
            Some(_) => {}
        }
    }
    let listed = |name: &str| sheet.files().iter().any(|entry| entry.name.as_str() == name);
    for file in files {
        let reserved = matches!(
            file.kind(),
            FileKind::Archive(_) | FileKind::BillOfMaterials(_) | FileKind::Image(_)
        );
        let name = file.name();
        if reserved && !listed(&name) {
            findings
                .extend(ReleaseFileName::new(name).map(|name| Finding::new(Code::FileUnlisted, Rule::DLV_5_4, name)));
        }
    }
    findings
}
