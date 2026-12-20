//! The platforms of DLV-2.2, as the fixtures name them.

/// A platform of DLV-2.2. The fixtures hold their own list, so that they depend on no crate they
/// help to test.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Platform {
    /// `linux-x86-64`.
    LinuxX64,
    /// `linux-arm64`.
    LinuxArm64,
    /// `macos-x86-64`.
    MacosX64,
    /// `macos-arm64`.
    MacosArm64,
    /// `windows-x86-64`.
    WindowsX64,
}

impl Platform {
    /// The four platforms C6 1.0 requires.
    pub const REQUIRED: [Self; 4] = [Self::LinuxX64, Self::MacosX64, Self::MacosArm64, Self::WindowsX64];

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

    /// Whether the platform is Windows, whose archive is a zip and whose programs end in `.exe`.
    pub const fn is_windows(self) -> bool {
        matches!(self, Self::WindowsX64)
    }

    /// Whether the platform is Linux, whose programs are ELF programs.
    pub const fn is_linux(self) -> bool {
        matches!(self, Self::LinuxX64 | Self::LinuxArm64)
    }

    /// The architecture of the platform as an OCI image configuration writes it.
    pub(crate) const fn oci_architecture(self) -> &'static str {
        match self {
            Self::LinuxX64 | Self::MacosX64 | Self::WindowsX64 => "amd64",
            Self::LinuxArm64 | Self::MacosArm64 => "arm64",
        }
    }

    /// The file name of a program on this platform.
    pub(crate) fn program_file(self, program: &str) -> String {
        if self.is_windows() {
            format!("{program}.exe")
        } else {
            program.to_owned()
        }
    }
}
