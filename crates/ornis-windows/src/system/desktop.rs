//! What a program of the desktop of a person needs, with the rights of that person: to be the only one of its session, to wait for
//! the messages of its windows, and to open an address in the browser (PRC-3.1).

use super::accounts::wide;
use std::io;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Shell::{SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, PM_REMOVE, PeekMessageW, QS_ALLINPUT,
    SW_SHOWNORMAL, TranslateMessage, WM_QUIT,
};

/// The proof that this program is the only one of its name in the session of the person, for as long as it lives.
#[derive(Debug)]
pub struct OnlyOne(HANDLE);

impl OnlyOne {
    /// The proof for `name`, or `None` when another program of the session has it.
    pub fn of_session(name: &str) -> io::Result<Option<Self>> {
        let name = wide(&format!(r"Local\{name}"));
        // SAFETY: the name ends with a zero and lives until the call returns; without attributes the object has the default ones.
        let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        // SAFETY: it only reads the last error of this thread, that of the call above.
        let error = unsafe { GetLastError() };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        let one = Self(handle);
        Ok((error != ERROR_ALREADY_EXISTS).then_some(one))
    }
}

impl Drop for OnlyOne {
    fn drop(&mut self) {
        // SAFETY: the handle was opened for this value, and is closed once.
        unsafe { CloseHandle(self.0) };
    }
}

/// Give the windows of this thread their messages, and wait at most `longest` for the first ones. Whether the thread goes on:
/// not once it is told to end.
pub fn follow_messages(longest: Duration) -> bool {
    let began = Instant::now();
    loop {
        let left = longest.saturating_sub(began.elapsed());
        let left = u32::try_from(left.as_millis()).unwrap_or(u32::MAX - 1);
        // SAFETY: it waits for no handle, so the list may be null.
        unsafe { MsgWaitForMultipleObjectsEx(0, std::ptr::null(), left, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
        let mut message = MSG::default();
        let mut has_any = false;
        // SAFETY: `message` is a structure of this function, and null asks for every window of this thread.
        while unsafe { PeekMessageW(&raw mut message, std::ptr::null_mut(), 0, 0, PM_REMOVE) } != 0 {
            if message.message == WM_QUIT {
                return false;
            }
            has_any = true;
            // SAFETY: the message is the one that the system just gave.
            unsafe {
                TranslateMessage(&raw const message);
                DispatchMessageW(&raw const message);
            }
        }
        if has_any || began.elapsed() >= longest {
            return true;
        }
    }
}

/// Open `address` with the browser that the person chose. Only `https`: the system would run any other thing.
pub fn open_address(address: &str) -> io::Result<()> {
    if !address.starts_with("https://") {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let (verb, file) = (wide("open"), wide(address));
    let size = u32::try_from(size_of::<SHELLEXECUTEINFOW>()).map_err(io::Error::other)?;
    let mut asked = SHELLEXECUTEINFOW {
        cbSize: size,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: verb.as_ptr(),
        lpFile: file.as_ptr(),
        nShow: SW_SHOWNORMAL,
        ..Default::default()
    };
    // SAFETY: `asked` says its size, and each text ends with a zero and is alive until the end of this function.
    if unsafe { ShellExecuteExW(&raw mut asked) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prc_3_1_a_session_has_one_program_of_a_name_at_a_time() {
        let name = format!("ornis-test-{}", std::process::id());
        let one = OnlyOne::of_session(&name).expect("asked").expect("the first");
        assert!(OnlyOne::of_session(&name).expect("asked").is_none());
        drop(one);
        assert!(OnlyOne::of_session(&name).expect("asked").is_some());
    }

    #[test]
    fn prc_3_1_the_wait_for_messages_has_its_time_and_ends_when_the_thread_is_told_to() {
        let (began, longest) = (Instant::now(), Duration::from_millis(200));
        assert!(follow_messages(longest));
        assert!(began.elapsed() >= longest);
        // SAFETY: it only puts a message in the queue of this thread.
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostQuitMessage(0) };
        assert!(!follow_messages(Duration::from_secs(60)));
    }

    #[test]
    fn prc_3_1_nothing_but_an_address_is_opened() {
        for wrong in [
            "",
            "calc.exe",
            "http://tejidos-admin.local",
            r"\\server\share\x.exe",
            "file:///c:/x",
        ] {
            assert_eq!(
                open_address(wrong).expect_err("refused").kind(),
                io::ErrorKind::InvalidInput
            );
        }
    }
}
