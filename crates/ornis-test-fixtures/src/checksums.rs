//! The checksums file of DLV-4.1, and the SHA-256 of a file.

use crate::release::ChecksumsChange;
use aws_lc_rs::digest;
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// The SHA-256 of some data as 64 lower-case hexadecimal digits.
pub(crate) fn sha256_hex(data: &[u8]) -> String {
    let digest = digest::digest(&digest::SHA256, data);
    digest
        .as_ref()
        .iter()
        .fold(String::with_capacity(64), |mut text, byte| {
            let _ = write!(text, "{byte:02x}");
            text
        })
}

/// The checksums file listing these files, then changed as the test asked.
pub(crate) fn render(listed: &BTreeMap<String, &[u8]>, changes: &[ChecksumsChange]) -> Vec<u8> {
    let mut lines: BTreeMap<String, String> = listed
        .iter()
        .map(|(name, content)| (name.clone(), sha256_hex(content)))
        .collect();
    for change in changes {
        match change {
            ChecksumsChange::Wrong(name) => {
                if let Some(digest) = lines.get_mut(name) {
                    *digest = sha256_hex(format!("not {digest}").as_bytes());
                }
            }
            ChecksumsChange::WithoutLine(name) => {
                lines.remove(name);
            }
            ChecksumsChange::WithLine(name) => {
                lines.insert(name.clone(), sha256_hex(name.as_bytes()));
            }
            ChecksumsChange::UpperCase | ChecksumsChange::Unsorted | ChecksumsChange::Listed(_) => {}
        }
    }
    let upper_case = changes.contains(&ChecksumsChange::UpperCase);
    let mut text: Vec<String> = lines
        .iter()
        .map(|(name, digest)| {
            let digest = if upper_case {
                digest.to_ascii_uppercase()
            } else {
                digest.clone()
            };
            format!("{digest}  {name}\n")
        })
        .collect();
    if changes.contains(&ChecksumsChange::Unsorted) {
        text.reverse();
    }
    text.concat().into_bytes()
}
