//! The rule groups of the lines on standard output (DLV-14.5): the rule families of C6, in the
//! order `DLV-2`, `DLV-3`, `DLV-4`, `DLV-5` and `DLV-14`.

use ornis_findings::{Finding, Rule};

/// A rule group of C6.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Group {
    /// `DLV-2`: platforms, programs and images.
    Platforms,
    /// `DLV-3`: names and archives.
    Names,
    /// `DLV-4`: checksums, signatures and bills of materials.
    Verification,
    /// `DLV-5`: the release sheet.
    Sheet,
    /// `DLV-14`: the check itself.
    Check,
}

impl Group {
    /// Every group, in the order of the lines.
    pub const ALL: [Self; 5] = [
        Self::Platforms,
        Self::Names,
        Self::Verification,
        Self::Sheet,
        Self::Check,
    ];

    /// The group as a line names it, for example `DLV-4`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Platforms => "DLV-2",
            Self::Names => "DLV-3",
            Self::Verification => "DLV-4",
            Self::Sheet => "DLV-5",
            Self::Check => "DLV-14",
        }
    }

    /// The group of a rule: its family. A rule of another family can only be carried by a
    /// finding of the release sheet (`DLV-6.6`, `DLV-9.6`), and counts in `DLV-5`.
    pub fn of(rule: Rule) -> Self {
        let family = rule
            .as_str()
            .strip_prefix("DLV-")
            .and_then(|number| number.split_once('.'))
            .map(|(family, _)| family);
        match family {
            Some("2") => Self::Platforms,
            Some("3") => Self::Names,
            Some("4") => Self::Verification,
            Some("14") => Self::Check,
            _ => Self::Sheet,
        }
    }
}

/// The lines of DLV-14.5 for these findings, in the order of the groups: `ok` or `failed`, a
/// space and the group, each line without its line feed.
pub fn group_lines(findings: &[Finding]) -> Vec<String> {
    Group::ALL
        .into_iter()
        .map(|group| {
            let failed = findings.iter().any(|finding| Group::of(finding.rule()) == group);
            let state = if failed { "failed" } else { "ok" };
            format!("{state} {}", group.as_str())
        })
        .collect()
}
