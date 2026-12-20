//! The installation name (NET-2.1): `<installation>` of `<installation>.local`.

use std::fmt;

/// The fewest characters of an installation name (NET-2.1).
pub const MINIMUM_LENGTH: usize = 3;
/// The most characters of an installation name (NET-2.1).
pub const MAXIMUM_LENGTH: usize = 40;

/// Every letter of the Latin blocks of Unicode (U+00C0 to U+024F) whose canonical decomposition is
/// one ASCII letter followed by accents, by that letter in lower case. A letter with no such
/// decomposition (`ß`, `æ`, `ø`, `ł`) is not an accented letter: it is another character.
const ACCENTED_LETTERS: [(char, &str); 19] = [
    ('a', "ÀÁÂÃÄÅàáâãäåĀāĂăĄąǍǎǞǟǠǡǺǻȀȁȂȃȦȧ"),
    ('c', "ÇçĆćĈĉĊċČč"),
    ('d', "Ďď"),
    ('e', "ÈÉÊËèéêëĒēĔĕĖėĘęĚěȄȅȆȇȨȩ"),
    ('g', "ĜĝĞğĠġĢģǦǧǴǵ"),
    ('h', "ĤĥȞȟ"),
    ('i', "ÌÍÎÏìíîïĨĩĪīĬĭĮįİǏǐȈȉȊȋ"),
    ('j', "Ĵĵǰ"),
    ('k', "ĶķǨǩ"),
    ('l', "ĹĺĻļĽľ"),
    ('n', "ÑñŃńŅņŇňǸǹ"),
    ('o', "ÒÓÔÕÖòóôõöŌōŎŏŐőƠơǑǒǪǫǬǭȌȍȎȏȪȫȬȭȮȯȰȱ"),
    ('r', "ŔŕŖŗŘřȐȑȒȓ"),
    ('s', "ŚśŜŝŞşŠšȘș"),
    ('t', "ŢţŤťȚț"),
    ('u', "ÙÚÛÜùúûüŨũŪūŬŭŮůŰűŲųƯưǓǔǕǖǗǘǙǚǛǜȔȕȖȗ"),
    ('w', "Ŵŵ"),
    ('y', "ÝýÿŶŷŸȲȳ"),
    ('z', "ŹźŻżŽž"),
];

/// The name chosen at the first start: 3 to 40 lower-case ASCII letters, digits and hyphens, the
/// first and the last a letter or a digit (NET-2.1).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct InstallationName(String);

/// Why a text is not an installation name (NET-2.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallationNameError {
    /// Fewer than 3 or more than 40 characters.
    Length,
    /// A character that is not a lower-case ASCII letter, a digit or a hyphen.
    Character,
    /// A hyphen as the first or the last character.
    Edge,
}

impl InstallationName {
    /// The installation name `text`, if it follows NET-2.1.
    pub fn parse(text: &str) -> Result<Self, InstallationNameError> {
        if !text
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        {
            return Err(InstallationNameError::Character);
        }
        if !(MINIMUM_LENGTH..=MAXIMUM_LENGTH).contains(&text.len()) {
            return Err(InstallationNameError::Length);
        }
        if text.starts_with('-') || text.ends_with('-') {
            return Err(InstallationNameError::Edge);
        }
        Ok(Self(text.to_owned()))
    }

    /// The name proposed from the organization's name (NET-2.1): lower case, accents removed,
    /// every other character a hyphen, each run of hyphens one hyphen, hyphens trimmed at both
    /// ends, cut at 40 characters and trimmed again. `None` when the proposal is shorter than 3
    /// characters: the person is then asked for a name.
    pub fn propose(organization: &str) -> Option<Self> {
        let mut proposal = String::with_capacity(organization.len());
        for character in organization.chars().map(proposed_character) {
            if !(character == '-' && proposal.ends_with('-')) {
                proposal.push(character);
            }
        }
        let trimmed = proposal.trim_matches('-');
        let cut = trimmed.get(..MAXIMUM_LENGTH).unwrap_or(trimmed).trim_end_matches('-');
        Self::parse(cut).ok()
    }

    /// The name as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for InstallationName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl fmt::Display for InstallationNameError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let rule = match self {
            Self::Length => "NET-2.1 length",
            Self::Character => "NET-2.1 character",
            Self::Edge => "NET-2.1 edge",
        };
        formatter.write_str(rule)
    }
}

impl std::error::Error for InstallationNameError {}

/// The character of the proposal for one character of the organization's name.
fn proposed_character(character: char) -> char {
    if character.is_ascii_alphanumeric() {
        return character.to_ascii_lowercase();
    }
    ACCENTED_LETTERS
        .iter()
        .find(|(_, accented)| accented.contains(character))
        .map_or('-', |(letter, _)| *letter)
}
