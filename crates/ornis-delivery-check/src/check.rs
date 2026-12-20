//! The check of one directory of release files (DLV-14.2 to DLV-14.7): the sheet first, then
//! every rule group for the C6 version it declares, then the report and its conclusion.

use crate::archives::{ArchivePrograms, archive_check};
use crate::directory::ReleaseDirectory;
use crate::images::image_check;
use crate::incomplete;
use crate::inventory::{Classification, Inventory, classification};
use crate::listing::listing_findings;
use crate::sheet::{Header, SheetState, header, mismatch_findings, read};
use crate::signatures::{SignedFiles, signature_findings};
use ornis_bom::{bill_findings, missing_bill_findings};
use ornis_findings::{Code, DeliveryContract, Finding, ReleaseFileName, Report, Rule};
use ornis_release_files::{FileKind, NamedFile, ProgramName, Sha256, check_checksums, missing_platform_findings};
use ornis_release_sheet::{ReleaseSheet, SheetReader};
use ornis_sigstore::Verifier;
use std::collections::BTreeMap;
use std::path::Path;

/// What a check concludes, as its exit code gives it (DLV-14.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Conclusion {
    /// Exit code 0: the release meets the declared C6 version.
    Meets,
    /// Exit code 1: at least one finding.
    Findings,
    /// Exit code 2: the check could not be completed.
    Incomplete,
}

impl Conclusion {
    /// The conclusion of a report: incomplete when it holds `ORN_DLV_CHECK_INCOMPLETE`.
    pub fn of(report: &Report) -> Self {
        let findings = report.findings();
        if findings.iter().any(|finding| finding.code() == Code::CheckIncomplete) {
            Self::Incomplete
        } else if findings.is_empty() {
            Self::Meets
        } else {
            Self::Findings
        }
    }

    /// The exit code of the conclusion.
    pub const fn exit_code(self) -> u8 {
        match self {
            Self::Meets => 0,
            Self::Findings => 1,
            Self::Incomplete => 2,
        }
    }
}

/// The same report with more findings, sorted again in the order of DLV-14.5.
pub fn with_findings(report: &Report, more: Vec<Finding>) -> Report {
    let mut findings = report.findings().to_vec();
    findings.extend(more);
    Report::new(
        report.module(),
        report.version().cloned(),
        report.delivery_contract(),
        findings,
    )
}

/// Checks the release files of a directory: signatures are verified by `verifier` with the
/// trust directory of DLV-14.10.
pub fn check_directory(directory: &ReleaseDirectory, trust: &Path, verifier: &dyn Verifier) -> Report {
    match classification(directory) {
        Classification::SheetMissing(findings) => Report::new(None, None, None, findings),
        Classification::Release(inventory) => check_release(directory, &inventory, trust, verifier),
    }
}

/// Reads the sheet of the release, then runs the rule groups it allows.
fn check_release(directory: &ReleaseDirectory, inventory: &Inventory, trust: &Path, verifier: &dyn Verifier) -> Report {
    let Some(sheet_name) = ReleaseFileName::new(inventory.sheet.name()) else {
        return Report::new(None, None, None, Vec::new());
    };
    let (Ok(bytes), Ok(reader)) = (directory.read(sheet_name.as_str()), SheetReader::new()) else {
        let mut findings = inventory.findings.clone();
        findings.push(incomplete(sheet_name));
        return Report::new(None, None, None, findings);
    };
    let Header {
        module,
        version,
        delivery_contract,
    } = header(&bytes);
    let groups = Groups {
        directory,
        inventory,
        trust,
        verifier,
    };
    let findings = match read(&reader, &sheet_name, &bytes) {
        SheetState::ContractUnknown(finding) => return Report::new(module, version, None, vec![finding]),
        SheetState::Valid(sheet) => {
            let mut findings = mismatch_findings(&sheet_name, &sheet, inventory.module, &inventory.version);
            findings.extend(groups.findings(Some(&sheet), sheet.delivery_contract()));
            findings
        }
        SheetState::Invalid(mut findings, contract) => {
            findings.extend(groups.findings(None, contract));
            findings
        }
    };
    Report::new(module, version, delivery_contract, findings)
}

/// What every rule group reads.
struct Groups<'a> {
    directory: &'a ReleaseDirectory,
    inventory: &'a Inventory,
    trust: &'a Path,
    verifier: &'a dyn Verifier,
}

impl Groups<'_> {
    /// The findings of every rule group; those that need a valid sheet run only with one.
    fn findings(&self, sheet: Option<&ReleaseSheet>, contract: DeliveryContract) -> Vec<Finding> {
        let inventory = self.inventory;
        let (present, mut findings) = self.digests();
        findings.extend(inventory.findings.iter().cloned());
        findings.extend(missing_platform_findings(
            contract,
            inventory.module,
            &inventory.version,
            &inventory.files,
        ));
        findings.extend(self.checksums(&present));
        let signed = SignedFiles {
            module: inventory.module,
            version: &inventory.version,
            files: &inventory.files,
            signatures: &inventory.signatures,
        };
        findings.extend(signature_findings(
            &signed,
            self.directory.path(),
            self.trust,
            self.verifier,
        ));
        let programs: Vec<ProgramName> = sheet
            .map(|sheet| sheet.programs().iter().map(|program| program.name.clone()).collect())
            .unwrap_or_default();
        let archives = self.archives(&programs, &mut findings);
        findings.extend(self.bills(&programs));
        if let Some(sheet) = sheet {
            let main_program = |image: &NamedFile| main_program_digest(sheet, &archives, image);
            findings.extend(image_check(self.directory, sheet, &inventory.files, &main_program));
            findings.extend(listing_findings(sheet, &inventory.files, &present));
        }
        findings
    }

    /// The SHA-256 of every present file but those of another module or version, by name, and
    /// `ORN_DLV_CHECK_INCOMPLETE` for every such file that cannot be read.
    fn digests(&self) -> (BTreeMap<String, Sha256>, Vec<Finding>) {
        let mut present = BTreeMap::new();
        let mut findings = Vec::new();
        for name in self.directory.names() {
            if self.inventory.foreign.contains(name) {
                continue;
            }
            match self.directory.digest(name) {
                Ok(digest) => {
                    present.insert(name.clone(), digest);
                }
                Err(_) => findings.extend(ReleaseFileName::new(name.as_str()).map(incomplete)),
            }
        }
        (present, findings)
    }

    /// The checksums file against the files (DLV-4.1); `ORN_DLV_FILE_MISSING` under DLV-4.1,
    /// naming the expected file, when there is none.
    fn checksums(&self, present: &BTreeMap<String, Sha256>) -> Vec<Finding> {
        let inventory = self.inventory;
        let expected = NamedFile::new(inventory.module, inventory.version.clone(), FileKind::Checksums);
        let Some(name) = ReleaseFileName::new(expected.name()) else {
            return Vec::new();
        };
        if inventory.of_kind(FileKind::Checksums).is_none() {
            return vec![Finding::new(Code::FileMissing, Rule::DLV_4_1, name)];
        }
        match self.directory.read(name.as_str()) {
            Ok(content) => check_checksums(&name, &content, present),
            Err(_) => vec![incomplete(name)],
        }
    }

    /// The findings of every archive, and the programs each one holds, by platform.
    fn archives(&self, programs: &[ProgramName], findings: &mut Vec<Finding>) -> BTreeMap<FileKind, ArchivePrograms> {
        let mut held = BTreeMap::new();
        for archive in self
            .inventory
            .files
            .iter()
            .filter(|file| matches!(file.kind(), FileKind::Archive(_)))
        {
            let checked = archive_check(self.directory, archive, programs);
            findings.extend(checked.findings);
            if let Some(programs) = checked.programs {
                held.insert(archive.kind(), programs);
            }
        }
        held
    }

    /// `ORN_DLV_BOM_MISSING` for every archive without its bill, and the findings of every
    /// present bill (DLV-4.5).
    fn bills(&self, programs: &[ProgramName]) -> Vec<Finding> {
        let files = &self.inventory.files;
        let mut findings = missing_bill_findings(files);
        for bill in files
            .iter()
            .filter(|file| matches!(file.kind(), FileKind::BillOfMaterials(_)))
        {
            let Some(name) = ReleaseFileName::new(bill.name()) else {
                continue;
            };
            match self.directory.read(name.as_str()) {
                Ok(bytes) => findings.extend(bill_findings(&name, &bytes, programs)),
                Err(_) => findings.push(incomplete(name)),
            }
        }
        findings
    }
}

/// The SHA-256 of the main program in the archive of the platform of an image.
fn main_program_digest(
    sheet: &ReleaseSheet,
    archives: &BTreeMap<FileKind, ArchivePrograms>,
    image: &NamedFile,
) -> Option<Sha256> {
    let platform = image.platform()?;
    let main = sheet.main_program()?;
    archives
        .get(&FileKind::Archive(platform))?
        .digests
        .get(main.name.as_str())
        .copied()
}
