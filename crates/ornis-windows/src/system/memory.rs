//! The memory of the computer (PRC-6.1).

use std::io;
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

/// The bytes of memory of this computer.
pub fn computer_memory() -> io::Result<u64> {
    let mut status = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..MEMORYSTATUSEX::default()
    };
    // SAFETY: `status` says its own size, and the system writes no more than it.
    if unsafe { GlobalMemoryStatusEx(&mut status) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(status.ullTotalPhys)
    }
}
