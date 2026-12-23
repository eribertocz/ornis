//! The findings of the release sheet (DLV-5, DLV-14.3).

use ornis_findings::{Code, JsonPointer};

/// The rule a finding of the sheet breaks: the rule its failing check verifies (DLV-14.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SheetRule {
    /// DLV-5.1: UTF-8 without a byte order mark, one JSON object valid against the schema.
    Dlv5_1,
    /// DLV-5.2: no field the declared C6 version does not define.
    Dlv5_2,
    /// DLV-5.5: exactly one program with the role `main`.
    Dlv5_5,
    /// DLV-5.6: placeholders written as whole arguments.
    Dlv5_6,
    /// DLV-5.7: the form of a version range.
    Dlv5_7,
    /// DLV-6.8: a place read is of another module.
    Dlv6_8,
    /// DLV-9.6: at most one place without a configuration key, which accepts only `directory`.
    Dlv9_6,
    /// DLV-14.3: a C6 version the check does not know.
    Dlv14_3,
}

impl SheetRule {
    /// The identifier, for example `DLV-5.2`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Dlv5_1 => "DLV-5.1",
            Self::Dlv5_2 => "DLV-5.2",
            Self::Dlv5_5 => "DLV-5.5",
            Self::Dlv5_6 => "DLV-5.6",
            Self::Dlv5_7 => "DLV-5.7",
            Self::Dlv6_8 => "DLV-6.8",
            Self::Dlv9_6 => "DLV-9.6",
            Self::Dlv14_3 => "DLV-14.3",
        }
    }
}

/// A finding of the sheet: its code, the rule it breaks and where in the sheet, as a JSON
/// Pointer. The file is the sheet, whose name the caller holds.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SheetFinding {
    location: JsonPointer,
    rule: SheetRule,
    code: Code,
}

impl SheetFinding {
    /// `ORN_DLV_SHEET_INVALID` at a place of the sheet.
    pub(crate) fn invalid(rule: SheetRule, location: JsonPointer) -> Self {
        Self {
            location,
            rule,
            code: Code::SheetInvalid,
        }
    }

    /// `ORN_DLV_CONTRACT_UNKNOWN` at `/delivery_contract` (DLV-14.3).
    pub(crate) fn contract_unknown() -> Self {
        Self {
            location: JsonPointer::from_tokens(&["delivery_contract"]),
            rule: SheetRule::Dlv14_3,
            code: Code::ContractUnknown,
        }
    }

    /// The finding code: `ORN_DLV_SHEET_INVALID` or `ORN_DLV_CONTRACT_UNKNOWN`.
    pub fn code(&self) -> Code {
        self.code
    }

    /// The rule the finding breaks.
    pub fn rule(&self) -> SheetRule {
        self.rule
    }

    /// Where in the sheet; the empty pointer for the whole sheet.
    pub fn location(&self) -> &JsonPointer {
        &self.location
    }
}
