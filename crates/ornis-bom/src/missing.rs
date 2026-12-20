//! An archive without its bill of materials (DLV-4.5).

use ornis_findings::{Code, Finding, ReleaseFileName, Rule};
use ornis_release_files::{FileKind, NamedFile};

/// `ORN_DLV_BOM_MISSING` for every archive among the files without its bill of materials
/// `<module>-<version>-<platform>.cdx.json` (DLV-3.2, DLV-4.5), naming the expected bill.
pub fn missing_bill_findings(files: &[NamedFile]) -> Vec<Finding> {
    files
        .iter()
        .filter_map(|file| match file.kind() {
            FileKind::Archive(platform) => Some((file, platform)),
            _ => None,
        })
        .map(|(archive, platform)| {
            NamedFile::new(
                archive.module(),
                archive.version().clone(),
                FileKind::BillOfMaterials(platform),
            )
        })
        .filter(|bill| !files.contains(bill))
        .filter_map(|bill| ReleaseFileName::new(bill.name()))
        .map(|bill| Finding::new(Code::BomMissing, Rule::DLV_4_5, bill))
        .collect()
}
