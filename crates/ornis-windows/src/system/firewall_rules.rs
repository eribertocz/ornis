//! The rules of the firewall as the system keeps them in the registry (NET-5.1): each value is one rule,
//! named by its identifier. They are only read here.

use crate::system::accounts::wide;
use std::collections::BTreeMap;
use std::io;
use windows_sys::Win32::Foundation::{ERROR_NO_MORE_ITEMS, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, KEY_READ, REG_SZ, RegCloseKey, RegEnumValueW, RegOpenKeyExW,
};

/// The key of the rules of this computer, without those of a domain.
const RULES: &str = r"SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters\FirewallPolicy\FirewallRules";
/// The longest name of a value, in units, with its final zero.
const NAME_UNITS: usize = 16_384;
/// The longest rule that is read, in units.
const RULE_UNITS: usize = 65_536;

/// An open key, closed when it is dropped.
struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: the key was opened by `firewall_rules` and is used no more.
        unsafe { RegCloseKey(self.0) };
    }
}

fn failed(status: u32) -> io::Error {
    io::Error::from_raw_os_error(status.cast_signed())
}

/// Every rule of the firewall of this computer, by its identifier.
pub fn firewall_rules() -> io::Result<BTreeMap<String, String>> {
    let path = wide(RULES);
    let mut opened: HKEY = std::ptr::null_mut();
    // SAFETY: the path is zero-terminated; `opened` receives a key that `Key` closes.
    let status = unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, path.as_ptr(), 0, KEY_READ, &mut opened) };
    if status != ERROR_SUCCESS {
        return Err(failed(status));
    }
    let key = Key(opened);
    let (mut name, mut rule) = (vec![0u16; NAME_UNITS], vec![0u16; RULE_UNITS]);
    let mut rules = BTreeMap::new();
    for index in 0.. {
        let (mut name_units, mut rule_bytes) = (NAME_UNITS as u32, (RULE_UNITS * 2) as u32);
        let mut kind = 0;
        // SAFETY: `key` is open; both buffers live until the call returns and have the sizes that are
        // stated, the first in units and the second in bytes; the reserved pointer is null.
        let status = unsafe {
            RegEnumValueW(
                key.0,
                index,
                name.as_mut_ptr(),
                &mut name_units,
                std::ptr::null(),
                &mut kind,
                rule.as_mut_ptr().cast(),
                &mut rule_bytes,
            )
        };
        match status {
            ERROR_SUCCESS if kind == REG_SZ => {
                let units = &rule[..rule_bytes as usize / 2];
                let text = String::from_utf16_lossy(units);
                let identifier = String::from_utf16_lossy(&name[..name_units as usize]);
                rules.insert(identifier, text.trim_end_matches('\0').to_owned());
            }
            ERROR_SUCCESS => {}
            ERROR_NO_MORE_ITEMS => break,
            status => return Err(failed(status)),
        }
    }
    Ok(rules)
}
