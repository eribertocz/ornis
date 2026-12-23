//! A finding of the delivery check (DLV-14.5).

use crate::{Code, JsonPointer};
use serde::Serialize;

/// The identifier of the rule a finding breaks, for example `DLV-5.4`: one of the named rules
/// of C6, so that every rule matches `^DLV-[0-9]+\.[0-9]+$` and is a rule of the specification.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct Rule(&'static str);

impl Rule {
    /// The rule `DLV-2.1`.
    pub const DLV_2_1: Self = Self("DLV-2.1");
    /// The rule `DLV-2.3`.
    pub const DLV_2_3: Self = Self("DLV-2.3");
    /// The rule `DLV-2.5`.
    pub const DLV_2_5: Self = Self("DLV-2.5");
    /// The rule `DLV-3.2`.
    pub const DLV_3_2: Self = Self("DLV-3.2");
    /// The rule `DLV-3.4`.
    pub const DLV_3_4: Self = Self("DLV-3.4");
    /// The rule `DLV-3.5`.
    pub const DLV_3_5: Self = Self("DLV-3.5");
    /// The rule `DLV-4.1`.
    pub const DLV_4_1: Self = Self("DLV-4.1");
    /// The rule `DLV-4.2`.
    pub const DLV_4_2: Self = Self("DLV-4.2");
    /// The rule `DLV-4.3`.
    pub const DLV_4_3: Self = Self("DLV-4.3");
    /// The rule `DLV-4.5`.
    pub const DLV_4_5: Self = Self("DLV-4.5");
    /// The rule `DLV-5.1`.
    pub const DLV_5_1: Self = Self("DLV-5.1");
    /// The rule `DLV-5.2`.
    pub const DLV_5_2: Self = Self("DLV-5.2");
    /// The rule `DLV-5.3`.
    pub const DLV_5_3: Self = Self("DLV-5.3");
    /// The rule `DLV-5.4`.
    pub const DLV_5_4: Self = Self("DLV-5.4");
    /// The rule `DLV-5.5`.
    pub const DLV_5_5: Self = Self("DLV-5.5");
    /// The rule `DLV-5.6`.
    pub const DLV_5_6: Self = Self("DLV-5.6");
    /// The rule `DLV-5.7`.
    pub const DLV_5_7: Self = Self("DLV-5.7");
    /// The rule `DLV-6.6`.
    pub const DLV_6_6: Self = Self("DLV-6.6");
    /// The rule `DLV-6.8`.
    pub const DLV_6_8: Self = Self("DLV-6.8");
    /// The rule `DLV-9.6`.
    pub const DLV_9_6: Self = Self("DLV-9.6");
    /// The rule `DLV-14.3`.
    pub const DLV_14_3: Self = Self("DLV-14.3");
    /// The rule `DLV-14.7`.
    pub const DLV_14_7: Self = Self("DLV-14.7");
    /// The rule `DLV-14.11`.
    pub const DLV_14_11: Self = Self("DLV-14.11");

    /// Every rule a finding can carry, in the order of their numbers.
    pub const ALL: [Self; 23] = [
        Self::DLV_2_1,
        Self::DLV_2_3,
        Self::DLV_2_5,
        Self::DLV_3_2,
        Self::DLV_3_4,
        Self::DLV_3_5,
        Self::DLV_4_1,
        Self::DLV_4_2,
        Self::DLV_4_3,
        Self::DLV_4_5,
        Self::DLV_5_1,
        Self::DLV_5_2,
        Self::DLV_5_3,
        Self::DLV_5_4,
        Self::DLV_5_5,
        Self::DLV_5_6,
        Self::DLV_5_7,
        Self::DLV_6_6,
        Self::DLV_6_8,
        Self::DLV_9_6,
        Self::DLV_14_3,
        Self::DLV_14_7,
        Self::DLV_14_11,
    ];

    /// The identifier, for example `DLV-5.4`.
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

/// The name of a release file: never empty, as the report requires (`minLength: 1`).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct ReleaseFileName(String);

impl ReleaseFileName {
    /// The name of this text, or `None` when the text is empty.
    pub fn new(name: impl Into<String>) -> Option<Self> {
        let name = name.into();
        (!name.is_empty()).then_some(Self(name))
    }

    /// The name as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// One finding: its code, the rule it breaks, the release file and, for the sheet, where in it.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize)]
pub struct Finding {
    code: Code,
    rule: Rule,
    file: ReleaseFileName,
    #[serde(skip_serializing_if = "Option::is_none")]
    location: Option<JsonPointer>,
}

impl Finding {
    /// A finding about a release file as a whole.
    pub fn new(code: Code, rule: Rule, file: ReleaseFileName) -> Self {
        Self {
            code,
            rule,
            file,
            location: None,
        }
    }

    /// A finding about one place of a file, given by a JSON Pointer.
    pub fn at(code: Code, rule: Rule, file: ReleaseFileName, location: JsonPointer) -> Self {
        Self {
            code,
            rule,
            file,
            location: Some(location),
        }
    }

    /// The finding code.
    pub fn code(&self) -> Code {
        self.code
    }

    /// The rule the finding breaks.
    pub fn rule(&self) -> Rule {
        self.rule
    }

    /// The name of the release file.
    pub fn file(&self) -> &str {
        self.file.as_str()
    }

    /// Where in the file, for the sheet.
    pub fn location(&self) -> Option<&JsonPointer> {
        self.location.as_ref()
    }
}
