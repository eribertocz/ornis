//! Security descriptors made from their text (SDDL).

use super::accounts::wide;
use std::io;
use windows_sys::Win32::Foundation::{HLOCAL, LocalFree};
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::PSECURITY_DESCRIPTOR;

/// A security descriptor that the system allocated, freed when it drops.
pub struct Descriptor(PSECURITY_DESCRIPTOR);

impl Descriptor {
    /// The descriptor written in `text`.
    pub fn parse(text: &str) -> io::Result<Self> {
        let text = wide(text);
        let mut descriptor: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
        // SAFETY: `text` is zero-terminated; `descriptor` receives an allocation freed on drop.
        let made = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                text.as_ptr(),
                SDDL_REVISION_1,
                &mut descriptor,
                std::ptr::null_mut(),
            )
        };
        if made == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(descriptor))
        }
    }

    /// Own `descriptor`, which a call of the system allocated for its caller to free.
    pub const fn of_the_system(descriptor: PSECURITY_DESCRIPTOR) -> Self {
        Self(descriptor)
    }

    /// The descriptor, valid while this value lives.
    pub const fn get(&self) -> PSECURITY_DESCRIPTOR {
        self.0
    }
}

impl Drop for Descriptor {
    fn drop(&mut self) {
        // SAFETY: the descriptor was allocated by the system for this value, and is freed once.
        unsafe { LocalFree(self.0 as HLOCAL) };
    }
}
