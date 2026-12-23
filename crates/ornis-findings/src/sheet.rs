//! The values of the release sheet that the report repeats: the module, the version and the C6
//! version (DLV-14.5, `spec/contracts/schemas/delivery-report-1.schema.json`).

/// A module of the platform, by the name its release sheet gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Module {
    /// Mergus.
    Mergus,
    /// Menura.
    Menura,
    /// Accipiter.
    Accipiter,
    /// Ceyx.
    Ceyx,
    /// Nucifraga.
    Nucifraga,
}

impl Module {
    /// Every module, in the order of the schema of the report.
    pub const ALL: [Self; 5] = [Self::Mergus, Self::Menura, Self::Accipiter, Self::Ceyx, Self::Nucifraga];

    /// The name of the module in the release sheet and the report, for example `menura`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Mergus => "mergus",
            Self::Menura => "menura",
            Self::Accipiter => "accipiter",
            Self::Ceyx => "ceyx",
            Self::Nucifraga => "nucifraga",
        }
    }
}

/// What delivers a release under C6: a module of the platform, or `ornis` itself for its own
/// release (DLV-14.16). `ornis` is never a module: it is never in `accepts[].module`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Deliverer {
    /// `ornis`, for its own release.
    Ornis,
    /// A module of the platform.
    Module(Module),
}

impl Deliverer {
    /// Every deliverer, in the order of the schema of the report: the modules, then `ornis`.
    pub const ALL: [Self; 6] = [
        Self::Module(Module::Mergus),
        Self::Module(Module::Menura),
        Self::Module(Module::Accipiter),
        Self::Module(Module::Ceyx),
        Self::Module(Module::Nucifraga),
        Self::Ornis,
    ];

    /// The deliverer of this name, for example `ornis` or `menura`.
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|deliverer| deliverer.as_str() == text)
    }

    /// The name in the release sheet, the file names and the report, for example `ornis`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ornis => "ornis",
            Self::Module(module) => module.as_str(),
        }
    }
}

/// A version of the form the report accepts: `MAJOR.MINOR.PATCH`, numbers without leading
/// zeros, then an optional `-` pre-release and an optional `+` build of `[0-9A-Za-z.-]`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Version(String);

impl Version {
    /// The version of this text, or nothing when the text does not have the form.
    pub fn parse(text: &str) -> Option<Self> {
        let (core_and_pre_release, build) = split_once_optional(text, '+');
        let (core, pre_release) = split_once_optional(core_and_pre_release, '-');
        let numbers: Vec<&str> = core.split('.').collect();
        let valid = numbers.len() == 3
            && numbers.iter().all(|number| is_number(number))
            && pre_release.is_none_or(is_identifier_text)
            && build.is_none_or(is_identifier_text);
        valid.then(|| Self(text.to_owned()))
    }

    /// The version as text, for example `1.2.0`.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn split_once_optional(text: &str, separator: char) -> (&str, Option<&str>) {
    match text.split_once(separator) {
        Some((before, after)) => (before, Some(after)),
        None => (text, None),
    }
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()) && (text == "0" || !text.starts_with('0'))
}

fn is_identifier_text(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'-')
}

/// A version of the delivery contract C6 that this check knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DeliveryContract {
    /// C6 1.0.
    V1_0,
    /// C6 1.1.
    V1_1,
}

impl DeliveryContract {
    /// Every version this check knows, oldest first.
    pub const ALL: [Self; 2] = [Self::V1_0, Self::V1_1];

    /// The version of this text, or `None` when it is not one this check knows.
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|contract| contract.as_str() == text)
    }

    /// The version as the release sheet writes it, for example `1.0`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::V1_0 => "1.0",
            Self::V1_1 => "1.1",
        }
    }
}
