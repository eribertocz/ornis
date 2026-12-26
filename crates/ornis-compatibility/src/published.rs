//! The check of a row against the sheets that its modules published (CMP-2.5).

use crate::completeness::row_findings;
use crate::finding::{FitFinding, ModuleName, RowFinding};
use crate::fit::fit_findings;
use crate::row::{Row, Status};
use ornis_findings::{Deliverer, Module, Version};
use ornis_release_files::Sha256;
use ornis_release_sheet::{ReleaseSheet, SheetReader};
use std::fmt;

/// Why a row may not be published.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PublishedFinding {
    /// It does not name the release sheet of each module that it includes, and of no other (CMP-1.5).
    SheetsNotStated,
    /// The module published no sheet for the version of the row, or one that is not valid or of another release.
    Unreadable(ModuleName),
    /// The sheet that the module published is not the one of the row (CMP-1.5).
    OtherSheet(ModuleName),
    /// It lacks a module (CMP-1.3).
    Row(RowFinding),
    /// Two of its releases do not fit (CMP-2).
    Fit(FitFinding),
}

impl fmt::Display for PublishedFinding {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SheetsNotStated => formatter.write_str("the row does not name the sheet of each of its modules"),
            Self::Unreadable(ModuleName(module)) => {
                write!(formatter, "{}: no valid sheet of that release", module.as_str())
            }
            Self::OtherSheet(ModuleName(module)) => {
                write!(formatter, "{}: another sheet than the one of the row", module.as_str())
            }
            Self::Row(finding) => write!(formatter, "{} {}", finding.code.as_str(), finding.missing.0.as_str()),
            Self::Fit(finding) => {
                let (code, release, accepted) = (
                    finding.code.as_str(),
                    finding.release.0.as_str(),
                    finding.accepted.0.as_str(),
                );
                write!(formatter, "{code} {release} {accepted}")?;
                let contract = finding.contract.as_ref().map(|contract| contract.as_str());
                let place = finding.place.as_ref().map(|place| place.as_str());
                contract.or(place).map_or(Ok(()), |what| write!(formatter, " {what}"))
            }
        }
    }
}

/// The sheet `bytes` of the release `version` of `module`, when it is that one.
fn sheet_of(bytes: &[u8], module: Module, version: &Version) -> Option<ReleaseSheet> {
    let sheet = SheetReader::new().ok()?.read(bytes).ok()?;
    (sheet.module() == Deliverer::Module(module) && sheet.version() == version).then_some(sheet)
}

/// What keeps `row` from being published (CMP-1.3, CMP-1.5, CMP-2), where `published` gives the bytes of the sheet that a
/// module published for a version. A withdrawn row is not checked: nobody installs it.
pub fn published_findings(row: &Row, published: &dyn Fn(Module, &Version) -> Option<Vec<u8>>) -> Vec<PublishedFinding> {
    if matches!(row.status, Status::Withdrawn { .. }) {
        return Vec::new();
    }
    let mut findings = Vec::new();
    if !row.names_its_sheets() {
        findings.push(PublishedFinding::SheetsNotStated);
    }
    let mut sheets = Vec::new();
    for (module, version) in &row.set.modules {
        let bytes = published(*module, version);
        let named = row.sheet(*module);
        if bytes
            .as_ref()
            .is_some_and(|bytes| named.is_some_and(|named| Sha256::of(bytes) != named))
        {
            findings.push(PublishedFinding::OtherSheet(ModuleName(*module)));
            continue;
        }
        match bytes.and_then(|bytes| sheet_of(&bytes, *module, version)) {
            Some(sheet) => sheets.push(sheet),
            None => findings.push(PublishedFinding::Unreadable(ModuleName(*module))),
        }
    }
    findings.extend(row_findings(&row.set).into_iter().map(PublishedFinding::Row));
    let sheets: Vec<&ReleaseSheet> = sheets.iter().collect();
    findings.extend(fit_findings(&sheets).into_iter().map(PublishedFinding::Fit));
    findings
}
