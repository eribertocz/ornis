//! What the names of a directory are (DLV-3.2 to DLV-3.4), and which release they belong to
//! (DLV-5.3): the name of the release sheet gives the module and the version, and every other
//! release file or signature named for another module or version is `ORN_DLV_VERSION_MISMATCH`.

use crate::directory::ReleaseDirectory;
use ornis_findings::{Code, Deliverer, Finding, ReleaseFileName, Rule, Version};
use ornis_release_files::{Classified, FileKind, NamedFile, classify};

/// The name DLV-5.1 gives the sheet when no file gives the module and the version.
pub const LITERAL_SHEET_NAME: &str = "<module>-<version>-release.json";

/// The release files of one release, classified.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Inventory {
    /// The module of the release, or `ornis` (DLV-14.16).
    pub module: Deliverer,
    /// The version of the release.
    pub version: Version,
    /// The release sheet.
    pub sheet: NamedFile,
    /// The files of DLV-3.2 and DLV-3.3 of the release, the sheet included.
    pub files: Vec<NamedFile>,
    /// The signatures of files of the release, each by the file it signs.
    pub signatures: Vec<NamedFile>,
    /// The names of the files of another module or version, which are not checked further.
    pub foreign: Vec<String>,
    /// `ORN_DLV_FILE_NAME` and `ORN_DLV_VERSION_MISMATCH` of the names.
    pub findings: Vec<Finding>,
}

/// What the names of a directory give: a release, or no sheet among them.
pub(crate) enum Classification {
    /// A release sheet is among the names.
    Release(Inventory),
    /// No release sheet: the finding of DLV-5.1, naming the expected sheet.
    SheetMissing(Vec<Finding>),
}

/// The names of the directory, classified by the release of the first sheet in byte order.
pub(crate) fn classification(directory: &ReleaseDirectory) -> Classification {
    let mut named = Vec::new();
    let mut findings = Vec::new();
    for name in directory.names() {
        match classify(name) {
            Ok(Classified::Release(file)) => named.push((file, false)),
            Ok(Classified::Signature(file)) => named.push((file, true)),
            Ok(Classified::Attached) => {}
            Err(error) => findings.push(error.finding()),
        }
    }
    let Some(sheet) = named
        .iter()
        .find(|(file, signature)| !signature && file.kind() == FileKind::ReleaseSheet)
        .map(|(file, _)| file.clone())
    else {
        return Classification::SheetMissing(sheet_missing(named.first().map(|(file, _)| file)));
    };
    let mut inventory = Inventory {
        module: sheet.module(),
        version: sheet.version().clone(),
        sheet,
        files: Vec::new(),
        signatures: Vec::new(),
        foreign: Vec::new(),
        findings,
    };
    for (file, signature) in named {
        inventory.admit(file, signature);
    }
    Classification::Release(inventory)
}

impl Inventory {
    /// Adds one named file: to the release when its module and version are the release's,
    /// otherwise as `ORN_DLV_VERSION_MISMATCH` naming it.
    fn admit(&mut self, file: NamedFile, signature: bool) {
        if file.module() == self.module && *file.version() == self.version {
            if signature {
                self.signatures.push(file);
            } else {
                self.files.push(file);
            }
            return;
        }
        let name = if signature {
            format!("{}.sigstore.json", file.name())
        } else {
            file.name()
        };
        if let Some(name) = ReleaseFileName::new(name.as_str()) {
            self.findings
                .push(Finding::new(Code::VersionMismatch, Rule::DLV_5_3, name));
        }
        self.foreign.push(name);
    }

    /// The present files of one kind.
    pub fn of_kind(&self, kind: FileKind) -> Option<&NamedFile> {
        self.files.iter().find(|file| file.kind() == kind)
    }
}

/// `ORN_DLV_SHEET_MISSING` naming the sheet expected for the module and version of the first
/// named file, or [`LITERAL_SHEET_NAME`] when there is none.
fn sheet_missing(first: Option<&NamedFile>) -> Vec<Finding> {
    let expected = first
        .map(|file| NamedFile::new(file.module(), file.version().clone(), FileKind::ReleaseSheet).name())
        .unwrap_or_else(|| LITERAL_SHEET_NAME.to_owned());
    ReleaseFileName::new(expected)
        .map(|name| Finding::new(Code::SheetMissing, Rule::DLV_5_1, name))
        .into_iter()
        .collect()
}
