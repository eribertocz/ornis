//! The environment of a service in the registry (PRT-2.7): the value `Environment` of its key,
//! which the Service Control Manager gives to the service's process.

use std::io;
use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, REG_MULTI_SZ, RegSetKeyValueW};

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
