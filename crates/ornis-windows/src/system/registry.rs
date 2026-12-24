//! The environment of a service in the registry (PRT-2.7): the value `Environment` of its key,
//! which the Service Control Manager gives to the service's process.

use std::io;
use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, KEY_READ, REG_MULTI_SZ, REG_OPTION_VOLATILE, RegCloseKey, RegCreateKeyExW, RegDeleteKeyW,
    RegOpenKeyExW, RegSetKeyValueW,
};

/// The text as a wide string with its final zero.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Write `variables`, each `NAME=value`, as the environment of the service `service`.
pub fn set_service_environment(service: &str, variables: &[String]) -> io::Result<()> {
    let key = wide(&format!(r"SYSTEM\CurrentControlSet\Services\{service}"));
    let value = wide("Environment");
    let mut data: Vec<u16> = Vec::new();
    for variable in variables {
        data.extend(variable.encode_utf16());
        data.push(0);
    }
    data.push(0);
    let bytes = u32::try_from(data.len() * 2).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
    // SAFETY: the key, the value name and the data are zero-terminated buffers that live until
    // the call returns; `bytes` is the size of `data` in bytes.
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            value.as_ptr(),
            REG_MULTI_SZ,
            data.as_ptr().cast(),
            bytes,
        )
    };
    if status == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(i32::try_from(status).unwrap_or(i32::MAX)))
    }
}

/// The key that says that the updater has settled since the computer started (PRC-7.8). It is only in the
/// memory of the system: it goes with the power, whatever the disk does. Every account may see it, and
/// only the system and the administrators make or delete one there.
const SETTLED: &str = r"SOFTWARE\OrnisSettled";

/// Say whether the updater has settled since the computer started.
pub fn say_settled(is_settled: bool) -> io::Result<()> {
    let key = wide(SETTLED);
    let status = if is_settled {
        let mut opened: HKEY = std::ptr::null_mut();
        // SAFETY: the key is a zero-terminated text; `opened` receives a key that is closed below; the
        // other pointers may be null.
        let status = unsafe {
            RegCreateKeyExW(
                HKEY_LOCAL_MACHINE,
                key.as_ptr(),
                0,
                std::ptr::null(),
                REG_OPTION_VOLATILE,
                KEY_READ,
                std::ptr::null(),
                &mut opened,
                std::ptr::null_mut(),
            )
        };
        if status == ERROR_SUCCESS {
            // SAFETY: the key was opened above and is used no more.
            unsafe { RegCloseKey(opened) };
        }
        status
    } else {
        // SAFETY: the key is a zero-terminated text.
        match unsafe { RegDeleteKeyW(HKEY_LOCAL_MACHINE, key.as_ptr()) } {
            ERROR_FILE_NOT_FOUND => ERROR_SUCCESS,
            status => status,
        }
    };
    if status == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(status.cast_signed()))
    }
}

/// Whether the updater has settled since the computer started.
pub fn updater_has_settled() -> bool {
    let key = wide(SETTLED);
    let mut opened: HKEY = std::ptr::null_mut();
    // SAFETY: the key is a zero-terminated text; `opened` receives a key that is closed below.
    let status = unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, key.as_ptr(), 0, KEY_READ, &mut opened) };
    if status == ERROR_SUCCESS {
        // SAFETY: the key was opened above and is used no more.
        unsafe { RegCloseKey(opened) };
    }
    status == ERROR_SUCCESS
}
