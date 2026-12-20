//! The precedence of two versions, as Semantic Versioning 2.0 orders them: the numbers first,
//! then a version with a pre-release before the same version without one, then the pre-release
//! identifiers one by one. Build metadata does not count.

use ornis_findings::Version;
use std::cmp::Ordering;

/// The numbers and the pre-release identifiers of a version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Parts<'a> {
    pub(crate) numbers: (u64, u64, u64),
    pub(crate) pre_release: Option<&'a str>,
}

/// The parts of a version. `Version` holds only valid versions, so the numbers always read.
pub(crate) fn parts(version: &Version) -> Option<Parts<'_>> {
    let text = version.as_str();
    let without_build = text.split_once('+').map_or(text, |(core, _)| core);
    let (core, pre_release) = match without_build.split_once('-') {
        Some((core, pre_release)) => (core, Some(pre_release)),
        None => (without_build, None),
    };
    let mut numbers = core.split('.').map(|number| number.parse::<u64>().ok());
    let numbers = (numbers.next()??, numbers.next()??, numbers.next()??);
    Some(Parts { numbers, pre_release })
}

/// The order of two versions by their precedence.
pub(crate) fn compare(left: &Version, right: &Version) -> Ordering {
    match (parts(left), parts(right)) {
        (Some(left), Some(right)) => left
            .numbers
            .cmp(&right.numbers)
            .then_with(|| compare_pre_release(left.pre_release, right.pre_release)),
        _ => left.as_str().cmp(right.as_str()),
    }
}

fn compare_pre_release(left: Option<&str>, right: Option<&str>) -> Ordering {
    match (left, right) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(left), Some(right)) => {
            let mut left = left.split('.');
            let mut right = right.split('.');
            loop {
                match (left.next(), right.next()) {
                    (None, None) => return Ordering::Equal,
                    (None, Some(_)) => return Ordering::Less,
                    (Some(_), None) => return Ordering::Greater,
                    (Some(left), Some(right)) => match compare_identifier(left, right) {
                        Ordering::Equal => {}
                        other => return other,
                    },
                }
            }
        }
    }
}

/// Numeric identifiers by their value and before alphanumeric ones, which compare as text.
fn compare_identifier(left: &str, right: &str) -> Ordering {
    let numeric = |text: &str| -> Option<u64> {
        text.bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| text.parse().ok())
            .flatten()
    };
    match (numeric(left), numeric(right)) {
        (Some(left), Some(right)) => left.cmp(&right),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => left.as_bytes().cmp(right.as_bytes()),
    }
}
