//! The permission to write in the domain (NET-3.8): the server, the zone and the key that the administrator gave, as the
//! folder of the helper keeps them. No other program ever has the key.

use crate::kept::WipedText;
use ornis_certificates::Address;
use ornis_configuration::{DnsKeyAlgorithm, DnsName, DnsServer};
use ornis_durable::Version;
use serde::{Deserialize, Serialize};
use std::fmt;

/// The file of the permission (PRC-7.13).
pub const PERMISSION_FILE: &str = "dns-permission.json";
/// The fewest and the most bytes of a key: one shorter than half of its digest protects nothing (RFC 2104, 3).
const KEY_BYTES: std::ops::RangeInclusive<usize> = 16..=512;

/// The permission as `ornis` gives it and as the file keeps it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Permission {
    /// `address.dns_server`.
    pub server: String,
    /// `address.dns_zone`.
    pub zone: String,
    /// `<address>`.
    pub address: String,
    /// `address.dns_key_name`.
    pub key_name: String,
    /// `address.dns_key_algorithm`.
    pub algorithm: String,
    /// The key, in base64.
    pub key: WipedText,
}

impl fmt::Debug for Permission {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Permission")
    }
}

/// The document of `dns-permission.json`.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeptPermission {
    /// The version of the document.
    pub version: Version<1>,
    /// The task that gave the one in use; empty for one that came back.
    pub task: String,
    /// The permission in use.
    pub permission: Option<Permission>,
    /// Whether a value was added with the one in use: its task has ended.
    pub is_used: bool,
    /// The one before, until this one is used, because its task may still be undone, and while a value is left that only its key
    /// deletes.
    pub before: Option<Permission>,
    /// The one that is tried now, or whose trial a cut stopped: only its key deletes the record of that trial.
    pub trying: Option<Permission>,
}

/// A permission whose every part has its form.
pub struct Checked {
    /// The server.
    pub server: DnsServer,
    /// The zone.
    pub zone: DnsName,
    /// The address of the installation.
    pub address: Address,
    /// The name of the key.
    pub key_name: DnsName,
    /// The algorithm of the key.
    pub algorithm: DnsKeyAlgorithm,
    /// The key.
    pub key: zeroize::Zeroizing<Vec<u8>>,
}

impl Permission {
    /// The permission, when every part has its form.
    pub fn checked(&self) -> Option<Checked> {
        let key = zeroize::Zeroizing::new(bytes_of_base64(self.key.text())?);
        Some(Checked {
            server: DnsServer::parse(&self.server)?,
            zone: DnsName::parse(&self.zone).filter(|zone| zone.as_str() == self.zone)?,
            address: Address::parse(&self.address)?,
            key_name: DnsName::parse(&self.key_name)?,
            algorithm: DnsKeyAlgorithm::parse(&self.algorithm)?,
            key: KEY_BYTES.contains(&key.len()).then_some(key)?,
        })
    }
}

/// What everybody may know of the permission: never its key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ToldPermission {
    /// The task that gave it.
    pub task: String,
    /// The server.
    pub server: String,
    /// The zone.
    pub zone: String,
    /// The address of the installation.
    pub address: String,
    /// The name of the key.
    pub key_name: String,
    /// The algorithm of the key.
    pub algorithm: String,
}

impl KeptPermission {
    /// What is told of the one in use.
    pub fn told(&self) -> Option<ToldPermission> {
        let permission = self.permission.clone()?;
        Some(ToldPermission {
            task: self.task.clone(),
            server: permission.server,
            zone: permission.zone,
            address: permission.address,
            key_name: permission.key_name,
            algorithm: permission.algorithm,
        })
    }
}

/// The bytes that `text` writes in base64 (RFC 4648, 4), or `None` when it is not exactly that: no other letter, no line
/// and no bit that is lost.
fn bytes_of_base64(text: &str) -> Option<Vec<u8>> {
    let digits = text.trim_end_matches('=');
    let is_padded = text.len().is_multiple_of(4) && text.len() - digits.len() <= 2;
    let mut bytes = Vec::with_capacity(digits.len());
    let (mut bits, mut count) = (0u32, 0);
    for letter in digits.bytes() {
        let value = match letter {
            b'A'..=b'Z' => letter - b'A',
            b'a'..=b'z' => letter - b'a' + 26,
            b'0'..=b'9' => letter - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        (bits, count) = ((bits << 6 | u32::from(value)) & 0xFFFF, count + 6);
        if count >= 8 {
            count -= 8;
            bytes.push(u8::try_from(bits >> count & 0xFF).ok()?);
        }
    }
    (is_padded && bits & ((1 << count) - 1) == 0).then_some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn net_3_8_a_key_is_whole_base64_and_nothing_else() {
        for (text, bytes) in [
            ("", &b""[..]),
            ("Zg==", b"f"),
            ("Zm8=", b"fo"),
            ("Zm9v", b"foo"),
            ("+/+/", b"\xfb\xff\xbf"),
        ] {
            assert_eq!(bytes_of_base64(text).as_deref(), Some(bytes), "{text}");
        }
        for wrong in [
            "Z", "Zg", "Zg=", "Zh==", "Zm9v\n", "Zm9-", "Zm9v====", "====", "Zg==Zg==",
        ] {
            assert_eq!(bytes_of_base64(wrong), None, "{wrong}");
        }
    }
}
