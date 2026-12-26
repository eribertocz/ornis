//! The platforms of C6 (DLV-2.1, DLV-2.2).

use crate::name::{FileKind, NamedFile};
use ornis_findings::{Code, Deliverer, DeliveryContract, Finding, ReleaseFileName, Rule, Version};

/// A platform of the one platform list of DLV-2.2.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Platform {
    /// `linux-x86-64`: Linux on 64-bit x86.
    LinuxX64,
    /// `linux-arm64`: Linux on 64-bit ARM.
    LinuxArm64,
    /// `macos-x86-64`: macOS on Intel.
    MacosX64,
    /// `macos-arm64`: macOS on Apple silicon.
    MacosArm64,
    /// `windows-x86-64`: Windows on 64-bit x86.
    WindowsX64,
}

/// The operating system of a platform.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum System {
    /// Linux.
    Linux,
    /// macOS.
    Macos,
    /// Windows.
    Windows,
}

/// Whether a version of C6 requires an archive for a platform (DLV-2.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Requirement {
    /// Every release MUST publish the archive.
    Required,
    /// A release SHOULD publish the archive.
    Recommended,
}

impl Platform {
    /// Every platform, in the order of the table of DLV-2.2.
    pub const ALL: [Self; 5] = [
        Self::LinuxX64,
        Self::LinuxArm64,
        Self::MacosX64,
        Self::MacosArm64,
        Self::WindowsX64,
    ];

    /// The platform of the computer where this program runs; `None` for one that is not on the list.
    pub fn of_this_computer() -> Option<Self> {
        match (std::env::consts::OS, std::env::consts::ARCH) {
            ("linux", "x86_64") => Some(Self::LinuxX64),
            ("linux", "aarch64") => Some(Self::LinuxArm64),
            ("macos", "x86_64") => Some(Self::MacosX64),
            ("macos", "aarch64") => Some(Self::MacosArm64),
            ("windows", "x86_64") => Some(Self::WindowsX64),
            _ => None,
        }
    }

    /// The identifier of DLV-2.2, for example `linux-x86-64`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LinuxX64 => "linux-x86-64",
            Self::LinuxArm64 => "linux-arm64",
            Self::MacosX64 => "macos-x86-64",
            Self::MacosArm64 => "macos-arm64",
            Self::WindowsX64 => "windows-x86-64",
        }
    }

    /// The platform of this identifier, or `None` when it is not one of DLV-2.2.
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|platform| platform.as_str() == text)
    }

    /// The operating system of the platform.
    pub const fn system(self) -> System {
        match self {
            Self::LinuxX64 | Self::LinuxArm64 => System::Linux,
            Self::MacosX64 | Self::MacosArm64 => System::Macos,
            Self::WindowsX64 => System::Windows,
        }
    }

    /// Whether this version of C6 requires an archive for the platform (DLV-2.2).
    pub const fn requirement(self, contract: DeliveryContract) -> Requirement {
        match (contract, self) {
            (DeliveryContract::V1_0 | DeliveryContract::V1_1, Self::LinuxArm64) => Requirement::Recommended,
            (DeliveryContract::V1_0 | DeliveryContract::V1_1, _) => Requirement::Required,
        }
    }

    /// The platforms this version of C6 requires, in the order of DLV-2.2.
    pub fn required(contract: DeliveryContract) -> impl Iterator<Item = Self> {
        Self::ALL
            .into_iter()
            .filter(move |platform| platform.requirement(contract) == Requirement::Required)
    }
}

/// A Linux platform, the only kind of platform an image has (DLV-3.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ImagePlatform {
    /// `linux-x86-64`.
    LinuxX64,
    /// `linux-arm64`.
    LinuxArm64,
}

impl ImagePlatform {
    /// The image platform of a platform, or `None` when the platform is not Linux.
    pub const fn of(platform: Platform) -> Option<Self> {
        match platform {
            Platform::LinuxX64 => Some(Self::LinuxX64),
            Platform::LinuxArm64 => Some(Self::LinuxArm64),
            Platform::MacosX64 | Platform::MacosArm64 | Platform::WindowsX64 => None,
        }
    }

    /// The platform of DLV-2.2.
    pub const fn platform(self) -> Platform {
        match self {
            Self::LinuxX64 => Platform::LinuxX64,
            Self::LinuxArm64 => Platform::LinuxArm64,
        }
    }
}

/// `ORN_DLV_MISSING_PLATFORM` for every platform the C6 version requires without an archive
/// among the files (DLV-2.1), naming the archive expected for the module and version. An archive
/// of a platform the version does not require is ignored.
pub fn missing_platform_findings(
    contract: DeliveryContract,
    module: Deliverer,
    version: &Version,
    files: &[NamedFile],
) -> Vec<Finding> {
    Platform::required(contract)
        .filter(|platform| !files.iter().any(|file| file.kind() == FileKind::Archive(*platform)))
        .filter_map(|platform| {
            let expected = NamedFile::new(module, version.clone(), FileKind::Archive(platform));
            ReleaseFileName::new(expected.name())
        })
        .map(|file| Finding::new(Code::MissingPlatform, Rule::DLV_2_1, file))
        .collect()
}
