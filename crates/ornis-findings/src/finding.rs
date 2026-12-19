//! A finding of the delivery check (DLV-14.5).

use crate::{Code, JsonPointer};
use serde::Serialize;

/// The identifier of the rule a finding breaks, for example `DLV-5.4`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct Rule(&'static str);

impl Rule {
    /// The rule of this identifier, as the specification writes it.
    pub const fn new(identifier: &'static str) -> Self {
        Self(identifier)
    }

    /// The identifier, for example `DLV-5.4`.
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

/// One finding: its code, the rule it breaks, the release file and, for the sheet, where in it.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize)]
pub struct Finding {
    code: Code,
    rule: Rule,
    file: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    location: Option<JsonPointer>,
}

impl Finding {
    /// A finding about a release file as a whole.
    pub fn new(code: Code, rule: Rule, file: impl Into<String>) -> Self {
        Self {
            code,
            rule,
            file: file.into(),
            location: None,
        }
    }

    /// A finding about one place of a file, given by a JSON Pointer.
    pub fn at(code: Code, rule: Rule, file: impl Into<String>, location: JsonPointer) -> Self {
        Self {
            code,
            rule,
            file: file.into(),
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
        &self.file
    }

    /// Where in the file, for the sheet.
    pub fn location(&self) -> Option<&JsonPointer> {
        self.location.as_ref()
    }
}
