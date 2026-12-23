//! The console through which a service asks its program to stop (DLV-7.2, PRC-2.1).

use std::io;
use windows_sys::Win32::System::Console::{AllocConsole, CTRL_BREAK_EVENT, GenerateConsoleCtrlEvent, GetConsoleWindow};
use windows_sys::Win32::System::Threading::CREATE_NEW_PROCESS_GROUP;

/// The flag with which a program is started in a process group of its own.
pub const SEPARATE_GROUP: u32 = CREATE_NEW_PROCESS_GROUP;

/// Give this process a console, which the programs that it starts share, unless it has one: a
/// service has none, and the event reaches only programs of the same console.
pub fn have_console() -> io::Result<()> {
    // SAFETY: both calls have no arguments and touch only the console of this process.
    let had_or_made = unsafe { !GetConsoleWindow().is_null() || AllocConsole() != 0 };
    let error = io::Error::last_os_error();
    // Access denied: it already has a console without a window, such as that of a test.
    if had_or_made || error.kind() == io::ErrorKind::PermissionDenied {
        Ok(())
    } else {
        Err(error)
    }
}

/// Send `CTRL_BREAK_EVENT` to the process group of `process`, which was started with
/// [`SEPARATE_GROUP`]. This process does not receive it.
pub fn send_break(process: u32) -> io::Result<()> {
    if process == 0 {
        // The group 0 is every process of the console, this one included.
        return Err(io::ErrorKind::InvalidInput.into());
    }
    // SAFETY: the call takes two numbers.
    if unsafe { GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, process) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
