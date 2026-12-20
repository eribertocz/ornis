//! The format of the checksums file (DLV-4.1): the output of `sha256sum`.

use crate::digest::Sha256;

/// The separator between the digest and the file name: two spaces.
const SEPARATOR: &str = "  ";

/// One line of the checksums file: the SHA-256 of a file and its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChecksumLine {
    sha256: Sha256,
    name: String,
}

impl ChecksumLine {
    /// The SHA-256 the line gives.
    pub fn sha256(&self) -> Sha256 {
        self.sha256
    }

    /// The file name the line gives.
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// A checksums file in the format of DLV-4.1: its lines, sorted by name in byte order, each name
/// once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChecksumsFile {
    lines: Vec<ChecksumLine>,
}

/// How a checksums file breaks the format of DLV-4.1. Every one is `ORN_DLV_CHECKSUMS_FORMAT`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChecksumsFormatError {
    /// The file is not UTF-8.
    NotUtf8,
    /// The file is not empty and its last line does not end with a line feed.
    MissingFinalLineFeed,
    /// A line, numbered from 1, is not 64 lower-case hexadecimal digits, two spaces and a name.
    MalformedLine(usize),
    /// A line, numbered from 1, does not come after the previous one in byte order of names.
    Unsorted(usize),
}

impl ChecksumsFile {
    /// The checksums file of these bytes, or how they break the format.
    pub fn parse(bytes: &[u8]) -> Result<Self, ChecksumsFormatError> {
        let text = std::str::from_utf8(bytes).map_err(|_| ChecksumsFormatError::NotUtf8)?;
        if text.is_empty() {
            return Ok(Self { lines: Vec::new() });
        }
        let body = text
            .strip_suffix('\n')
            .ok_or(ChecksumsFormatError::MissingFinalLineFeed)?;
        let mut lines: Vec<ChecksumLine> = Vec::new();
        for (index, text) in body.split('\n').enumerate() {
            let number = index + 1;
            let line = parse_line(text).ok_or(ChecksumsFormatError::MalformedLine(number))?;
            if lines
                .last()
                .is_some_and(|previous| previous.name.as_bytes() >= line.name.as_bytes())
            {
                return Err(ChecksumsFormatError::Unsorted(number));
            }
            lines.push(line);
        }
        Ok(Self { lines })
    }

    /// The lines, in the order of the file.
    pub fn lines(&self) -> &[ChecksumLine] {
        &self.lines
    }

    /// The SHA-256 the file gives for a name, when it lists that name.
    pub fn digest_of(&self, name: &str) -> Option<Sha256> {
        self.lines
            .binary_search_by(|line| line.name.as_bytes().cmp(name.as_bytes()))
            .ok()
            .and_then(|index| self.lines.get(index))
            .map(|line| line.sha256)
    }
}

fn parse_line(text: &str) -> Option<ChecksumLine> {
    let digits = text.get(..64)?;
    let name = text.get(64..)?.strip_prefix(SEPARATOR)?;
    let valid_name = !name.is_empty() && !name.starts_with(' ') && !name.contains('\r');
    valid_name.then_some(ChecksumLine {
        sha256: Sha256::from_lower_hex(digits)?,
        name: name.to_owned(),
    })
}
