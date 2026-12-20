//! The names of the release files (DLV-3.1 to DLV-3.4).

use crate::platform::{ImagePlatform, Platform, System};
use ornis_findings::{Code, Deliverer, Finding, ReleaseFileName, Rule, Version};

/// The ending of a signature file (DLV-3.2): `<file>.sigstore.json`.
const SIGNATURE_ENDING: &str = ".sigstore.json";

/// What a release file of DLV-3.2 or DLV-3.3 is, with its platform when it has one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FileKind {
    /// `<module>-<version>-<platform>.tar.gz`, or `.zip` on Windows.
    Archive(Platform),
    /// `<module>-<version>-<platform>.cdx.json`.
    BillOfMaterials(Platform),
    /// `<module>-<version>-<platform>.oci.tar`, of a Linux platform (DLV-3.3).
    Image(ImagePlatform),
    /// `<module>-<version>-release.json`.
    ReleaseSheet,
    /// `<module>-<version>-sha256sums.txt`.
    Checksums,
}

/// The reserved endings of DLV-3.4, each with the kinds of file that may carry it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ending {
    TarGzip,
    Zip,
    BillOfMaterials,
    Image,
    ReleaseSheet,
    Checksums,
}

impl Ending {
    /// Longer endings first, so that `.cdx.json` is not read as another ending.
    const ALL: [Self; 6] = [
        Self::Checksums,
        Self::ReleaseSheet,
        Self::BillOfMaterials,
        Self::Image,
        Self::TarGzip,
        Self::Zip,
    ];

    const fn as_str(self) -> &'static str {
        match self {
            Self::TarGzip => ".tar.gz",
            Self::Zip => ".zip",
            Self::BillOfMaterials => ".cdx.json",
            Self::Image => ".oci.tar",
            Self::ReleaseSheet => "-release.json",
            Self::Checksums => "-sha256sums.txt",
        }
    }

    const fn has_platform(self) -> bool {
        !matches!(self, Self::ReleaseSheet | Self::Checksums)
    }

    /// The kind of a file with this ending and this platform, or `None` when DLV-3.2 or DLV-3.3
    /// gives no such file.
    fn kind(self, platform: Option<Platform>) -> Option<FileKind> {
        match (self, platform) {
            (Self::ReleaseSheet, None) => Some(FileKind::ReleaseSheet),
            (Self::Checksums, None) => Some(FileKind::Checksums),
            (Self::BillOfMaterials, Some(platform)) => Some(FileKind::BillOfMaterials(platform)),
            (Self::Image, Some(platform)) => ImagePlatform::of(platform).map(FileKind::Image),
            (Self::Zip, Some(platform)) if platform.system() == System::Windows => Some(FileKind::Archive(platform)),
            (Self::TarGzip, Some(platform)) if platform.system() != System::Windows => {
                Some(FileKind::Archive(platform))
            }
            _ => None,
        }
    }

    fn of(kind: FileKind) -> Self {
        match kind {
            FileKind::Archive(platform) if platform.system() == System::Windows => Self::Zip,
            FileKind::Archive(_) => Self::TarGzip,
            FileKind::BillOfMaterials(_) => Self::BillOfMaterials,
            FileKind::Image(_) => Self::Image,
            FileKind::ReleaseSheet => Self::ReleaseSheet,
            FileKind::Checksums => Self::Checksums,
        }
    }
}

/// A release file of DLV-3.2 or DLV-3.3: its module (or `ornis`, DLV-14.16), its version and
/// what it is. Its name is
/// derived from these, so that every value has a valid name.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct NamedFile {
    module: Deliverer,
    version: Version,
    kind: FileKind,
}

impl NamedFile {
    /// The release file of this module, version and kind.
    pub fn new(module: Deliverer, version: Version, kind: FileKind) -> Self {
        Self { module, version, kind }
    }

    /// The module of the name, or `ornis` (DLV-3.1).
    pub fn module(&self) -> Deliverer {
        self.module
    }

    /// The version of the name.
    pub fn version(&self) -> &Version {
        &self.version
    }

    /// What the file is.
    pub fn kind(&self) -> FileKind {
        self.kind
    }

    /// The platform of the file, when it has one.
    pub fn platform(&self) -> Option<Platform> {
        match self.kind {
            FileKind::Archive(platform) | FileKind::BillOfMaterials(platform) => Some(platform),
            FileKind::Image(platform) => Some(platform.platform()),
            FileKind::ReleaseSheet | FileKind::Checksums => None,
        }
    }

    /// The file name of DLV-3.2 or DLV-3.3, for example `ceyx-0.2.0-windows-x86-64.zip`.
    pub fn name(&self) -> String {
        let platform = self.platform().map(|platform| format!("-{}", platform.as_str()));
        format!(
            "{}-{}{}{}",
            self.module.as_str(),
            self.version.as_str(),
            platform.unwrap_or_default(),
            Ending::of(self.kind).as_str()
        )
    }
}

/// What a file name found among the release files is (DLV-3.2 to DLV-3.4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Classified {
    /// A file of DLV-3.2 or DLV-3.3.
    Release(NamedFile),
    /// `<file>.sigstore.json`, the signature of a file of DLV-3.2 or DLV-3.3 (DLV-4.2).
    Signature(NamedFile),
    /// Another attached file of DLV-3.4, which `ornis` ignores unless the sheet names it.
    Attached,
}

/// A file name with a reserved ending of DLV-3.4 that is not a name of DLV-3.2 or DLV-3.3.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileNameError {
    name: ReleaseFileName,
}

impl FileNameError {
    /// The file name.
    pub fn name(&self) -> &str {
        self.name.as_str()
    }

    /// `ORN_DLV_FILE_NAME` for the file, under DLV-3.4: a reserved ending without a valid name.
    pub fn finding(&self) -> Finding {
        Finding::new(Code::FileName, Rule::DLV_3_4, self.name.clone())
    }
}

/// What a file name is: a release file, a signature or another attached file; an error when the
/// name has a reserved ending without being a name of DLV-3.2 or DLV-3.3.
pub fn classify(name: &str) -> Result<Classified, FileNameError> {
    if let Some(signed) = name.strip_suffix(SIGNATURE_ENDING) {
        return Ok(match classify(signed) {
            Ok(Classified::Release(file)) => Classified::Signature(file),
            _ => Classified::Attached,
        });
    }
    let ending = Ending::ALL.into_iter().find(|ending| name.ends_with(ending.as_str()));
    let (Some(ending), Some(file_name)) = (ending, ReleaseFileName::new(name)) else {
        return Ok(Classified::Attached);
    };
    parse_release_name(name, ending)
        .map(Classified::Release)
        .ok_or(FileNameError { name: file_name })
}

fn parse_release_name(name: &str, ending: Ending) -> Option<NamedFile> {
    let stem = name.strip_suffix(ending.as_str())?;
    let (module, rest) = Deliverer::ALL
        .into_iter()
        .find_map(|module| Some((module, stem.strip_prefix(module.as_str())?.strip_prefix('-')?)))?;
    let (version, platform) = if ending.has_platform() {
        let (version, platform) = Platform::ALL.into_iter().find_map(|platform| {
            let version = rest.strip_suffix(platform.as_str())?.strip_suffix('-')?;
            Some((version, platform))
        })?;
        (version, Some(platform))
    } else {
        (rest, None)
    };
    let kind = ending.kind(platform)?;
    Some(NamedFile::new(module, Version::parse(version)?, kind))
}
