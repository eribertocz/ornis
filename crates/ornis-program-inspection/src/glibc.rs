//! The versions of the GNU C library (DLV-2.3).

use crate::needs::{ProgramError, needed_glibc};
use ornis_findings::{Code, Finding, ReleaseFileName, Rule};

/// The prefix of the symbol versions of the GNU C library.
const PREFIX: &str = "GLIBC_";

/// A version of the GNU C library, as a symbol version names it: `GLIBC_2.34` is 2.34.0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GlibcVersion {
    major: u32,
    minor: u32,
    patch: u32,
}

impl GlibcVersion {
    /// The newest version a program may need: the library of the oldest reference systems of
    /// DLV-2.3, 2.34.
    pub const NEWEST_ALLOWED: Self = Self::new(2, 34, 0);

    /// The version `major.minor.patch`.
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self { major, minor, patch }
    }

    /// The version of a symbol version name such as `GLIBC_2.34` or `GLIBC_2.2.5`, or `None`
    /// when the name is not a numbered version of the GNU C library, such as `GLIBC_PRIVATE`.
    pub fn from_symbol_version(name: &[u8]) -> Option<Self> {
        let text = std::str::from_utf8(name).ok()?.strip_prefix(PREFIX)?;
        let mut numbers = text.split('.').map(|part| {
            let digits = !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
            digits.then(|| part.parse::<u32>().ok()).flatten()
        });
        let major = numbers.next()??;
        let minor = numbers.next()??;
        let patch = numbers.next().unwrap_or(Some(0))?;
        numbers.next().is_none().then_some(Self::new(major, minor, patch))
    }

    /// The major version.
    pub const fn major(self) -> u32 {
        self.major
    }

    /// The minor version.
    pub const fn minor(self) -> u32 {
        self.minor
    }

    /// The patch version, 0 when the name has none.
    pub const fn patch(self) -> u32 {
        self.patch
    }
}

/// `ORN_DLV_GLIBC_TOO_NEW` (DLV-2.3) for the archive that holds a Linux program, when the program
/// needs a symbol version of the GNU C library newer than 2.34. A program that needs none, such
/// as a statically linked one, has no finding.
pub fn glibc_findings(archive: &ReleaseFileName, program: &[u8]) -> Result<Vec<Finding>, ProgramError> {
    let too_new = needed_glibc(program)?.is_some_and(|needed| needed > GlibcVersion::NEWEST_ALLOWED);
    Ok(if too_new {
        vec![Finding::new(Code::GlibcTooNew, Rule::DLV_2_3, archive.clone())]
    } else {
        Vec::new()
    })
}
