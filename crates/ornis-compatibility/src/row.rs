//! A row of the table (CMP-1, "Fields" of `spec/platform/compatibility-table.md`).

use crate::client::ClientAddresses;
use crate::precedence;
use ornis_findings::{Module, Version};
use ornis_release_files::{Platform, Sha256};

/// A version of C6 as a row records it: `MAJOR.MINOR`, numbers without leading zeros.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ContractVersion {
    major: u64,
    minor: u64,
}

impl ContractVersion {
    /// The version of this text, or `None` when it is not `MAJOR.MINOR`.
    pub fn parse(text: &str) -> Option<Self> {
        let (major, minor) = text.split_once('.')?;
        Some(Self {
            major: number(major)?,
            minor: number(minor)?,
        })
    }

    /// The major version.
    pub fn major(self) -> u64 {
        self.major
    }

    /// The minor version.
    pub fn minor(self) -> u64 {
        self.minor
    }

    /// The version as the table writes it, for example `1.0`.
    pub fn text(self) -> String {
        format!("{}.{}", self.major, self.minor)
    }
}

fn number(text: &str) -> Option<u64> {
    let digits = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    let leading_zero = text.len() > 1 && text.starts_with('0');
    (digits && !leading_zero).then(|| text.parse().ok()).flatten()
}

/// The commit of `ornis` that ran CMP-4: 40 lower-case hexadecimal digits.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CommitId(String);

impl CommitId {
    /// The commit of this text, or `None` when it is not 40 lower-case hexadecimal digits.
    pub fn parse(text: &str) -> Option<Self> {
        let valid = text.len() == 40 && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
        valid.then(|| Self(text.to_owned()))
    }

    /// The commit as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A text of the table that is never empty.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Text(String);

impl Text {
    /// The text, or `None` when it is empty.
    pub fn new(text: impl Into<String>) -> Option<Self> {
        let text = text.into();
        (!text.is_empty()).then_some(Self(text))
    }

    /// The text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The program of the bundled provider for one platform (IDP-4.3).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ProviderFile {
    /// The platform.
    pub platform: Platform,
    /// The name of the file, which is never a path.
    pub name: String,
    /// The SHA-256 of its bytes, in lower-case hexadecimal digits.
    pub sha256: String,
}

/// The bundled provider of a row (IDP-4.3).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BundledProvider {
    /// The name of the provider.
    pub name: Text,
    /// Its version.
    pub version: Text,
    /// The identity that signed it, which is verified when the row is written (CMP-3.2).
    pub signer: Text,
    /// Its program, one for each platform of the row; empty in a row that is not installed.
    pub files: Vec<ProviderFile>,
}

impl BundledProvider {
    /// Its program for `platform`.
    pub fn file(&self, platform: Platform) -> Option<&ProviderFile> {
        self.files.iter().find(|file| file.platform == platform)
    }
}

/// The status of a row (CMP-5); a withdrawn row always names its advisories and the row to move
/// to, and no other row does.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Status {
    /// The latest published row of its major version.
    Current,
    /// An earlier row that no longer receives fixes.
    Superseded,
    /// A row that must not be installed.
    Withdrawn {
        /// The advisories it is withdrawn for; never empty.
        withdrawn_for: Vec<Text>,
        /// The row to move to, when there is one.
        move_to: Option<Version>,
    },
}

impl Status {
    /// The status as the table writes it.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Current => "current",
            Self::Superseded => "superseded",
            Self::Withdrawn { .. } => "withdrawn",
        }
    }
}

/// A platform set (CMP-1.1): one release of each module it includes, the bundled provider and the
/// C6 version under which they were admitted, tested on the required platforms.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PlatformSet {
    /// The C6 version of admission.
    pub delivery_contract: ContractVersion,
    /// The required platforms tested, in the order of the table.
    pub platforms: Vec<Platform>,
    /// The release of each module of the set, one per module, in byte order of the names.
    pub modules: Vec<(Module, Version)>,
    /// The bundled provider, `None` before IDP-5 passes.
    pub bundled_provider: Option<BundledProvider>,
}

impl PlatformSet {
    /// The release of a module in the set.
    pub fn release(&self, module: Module) -> Option<&Version> {
        self.modules
            .iter()
            .find(|(included, _)| *included == module)
            .map(|(_, version)| version)
    }
}

/// One row: one release of `ornis` and the platform set it installs (CMP-1.1, CMP-1.2).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Row {
    /// The `ornis` release of the row, which identifies it (CMP-1.2).
    pub ornis: Version,
    /// Its status at the time of the release of the table (CMP-7.2).
    pub status: Status,
    /// The platform set the installer of that release installs.
    pub set: PlatformSet,
    /// The SHA-256 of the release sheet of each module (CMP-1.5), in byte order of the names; `None` in a row that does
    /// not state them.
    pub sheets: Option<Vec<(Module, Sha256)>>,
    /// The modules the row does not include (CMP-1.3), in byte order of the names.
    pub not_included: Vec<Module>,
    /// The commit of `ornis` that ran CMP-4.
    pub tested_commit: CommitId,
    /// The addresses of the client of each module that signs persons in (IDP-7.10), in byte order of the names.
    pub clients: Vec<(Module, ClientAddresses)>,
}

/// The numbers of the first version of `ornis` whose row names the sheets (CMP-1.5).
const FIRST_WITH_SHEETS: (u64, u64, u64) = (0, 3, 0);

impl Row {
    /// The SHA-256 of the release sheet of `module`, the only one that is of this row (CMP-1.5).
    pub fn sheet(&self, module: Module) -> Option<Sha256> {
        let mut sheets = self.sheets.iter().flatten();
        sheets.find_map(|(named, sheet)| (*named == module).then_some(*sheet))
    }

    /// Whether it names the release sheet of each module that it includes, and of no other (CMP-1.5).
    pub fn names_its_sheets(&self) -> bool {
        let included = self.set.modules.iter().map(|(module, _)| *module);
        let sheets = self.sheets.as_ref();
        sheets.is_some_and(|sheets| included.eq(sheets.iter().map(|(module, _)| *module)))
    }

    /// Whether it has to: every row from 0.3.0 on, the releases before each one included.
    pub(crate) fn has_to_name_its_sheets(&self) -> bool {
        precedence::parts(&self.ornis).is_none_or(|parts| parts.numbers >= FIRST_WITH_SHEETS)
    }

    /// The addresses of the client of `module`; one without them gets no client.
    pub fn client(&self, module: Module) -> Option<&ClientAddresses> {
        let mut clients = self.clients.iter();
        clients
            .find(|(named, _)| *named == module)
            .map(|(_, addresses)| addresses)
    }
}
