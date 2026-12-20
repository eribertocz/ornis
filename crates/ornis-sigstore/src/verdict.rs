//! The verdict on one bundle and its finding (TEC-5.3).

use ornis_findings::{Code, Finding, ReleaseFileName, Rule};

/// What the verification of one bundle decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The bundle verifies and its signer is the one `ornis` holds.
    Verified,
    /// The bundle does not verify, or its subject is not the file (DLV-4.2).
    SignatureInvalid,
    /// The bundle verifies but its signer is not the one `ornis` holds (DLV-4.3, DLV-14.12).
    SignerUnexpected,
    /// The verifier could not run, or is not the one built with this crate (DLV-14.7, TEC-5.4).
    Incomplete,
}

impl Verdict {
    /// The finding code of the verdict, `None` when the bundle is verified (TEC-5.3).
    pub fn code(self) -> Option<Code> {
        match self {
            Self::Verified => None,
            Self::SignatureInvalid => Some(Code::SignatureInvalid),
            Self::SignerUnexpected => Some(Code::SignerUnexpected),
            Self::Incomplete => Some(Code::CheckIncomplete),
        }
    }

    /// The finding of the verdict about a release file, `None` when the bundle is verified.
    pub fn finding(self, file: ReleaseFileName) -> Option<Finding> {
        let rule = match self {
            Self::Verified => return None,
            Self::SignatureInvalid => Rule::DLV_4_2,
            Self::SignerUnexpected => Rule::DLV_4_3,
            Self::Incomplete => Rule::DLV_14_7,
        };
        self.code().map(|code| Finding::new(code, rule, file))
    }
}
