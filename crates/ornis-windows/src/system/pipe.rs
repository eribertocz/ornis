//! The named pipe of a local call (ARC-1.3, ARC-1.4): made as the first instance, closed to other
//! computers and to every account but two, and the administrators where the receiver says so, each end able to ask the system who the other is.

use super::accounts::{own_sid, sid_of_token, text_of_sid, wide};
use super::descriptor::Descriptor;
use super::elevation::is_of_an_elevated_administrator;
use super::overlapped::{Event, wait_for};
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::time::Duration;
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_NO_DATA, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, ERROR_SUCCESS, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Security::Authorization::{GetSecurityInfo, SE_KERNEL_OBJECT};
use windows_sys::Win32::Security::{
    OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, RevertToSelf, SECURITY_ATTRIBUTES, TOKEN_QUERY,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, OPEN_EXISTING, PIPE_ACCESS_DUPLEX, ReadFile,
    SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT, WriteFile,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, ImpersonateNamedPipeClient, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT, WaitNamedPipeW,
};
use windows_sys::Win32::System::Threading::{GetCurrentThread, OpenThreadToken};

/// What the caller may do with the pipe: read and write its bytes, and read who owns it. It has no
/// right to make another instance, which `FILE_GENERIC_WRITE` would give.
const CALLER_RIGHTS: u32 = 0x0012_0183;
/// The room of each direction in the system.
const ROOM: u32 = 64 * 1024;

/// How many times a caller tries again when another one took its turn.
const ATTEMPTS: usize = 100;

/// The one instance of the pipe of a receiver: while it lives, nobody else can take the name.
#[derive(Debug)]
pub struct PipeInstance {
    handle: OwnedHandle,
}

/// One end of a connection.
#[derive(Debug)]
pub struct PipeEnd {
    handle: OwnedHandle,
}

/// Who may call a pipe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PipeCallers<'caller> {
    /// The security identifier of one account.
    pub account: &'caller str,
    /// Whether the elevated administrators of the computer may too (PRC-5.2). The system lets no other of them open it.
    pub administrators: bool,
}

/// What the pipe allows: `owner` has every right; `callers` may only call. Nobody else, and nothing
/// inherited.
fn descriptor(owner: &str, callers: PipeCallers<'_>) -> io::Result<Descriptor> {
    let account = callers.account;
    let administrators = if callers.administrators {
        format!("(A;;{CALLER_RIGHTS:#x};;;BA)")
    } else {
        String::new()
    };
    Descriptor::parse(&format!(
        "O:{owner}D:P(A;;GA;;;{owner})(A;;GA;;;SY)(A;;{CALLER_RIGHTS:#x};;;{account}){administrators}"
    ))
}

/// The handle that a call of the system returned, or its error.
fn owned(handle: HANDLE) -> io::Result<OwnedHandle> {
    if handle == INVALID_HANDLE_VALUE {
        Err(io::Error::last_os_error())
    } else {
        // SAFETY: the handle is open and belongs to nobody else.
        Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
    }
}

impl PipeInstance {
    /// Make the pipe `name`, which `callers` may call. It fails when the name is taken: this is the
    /// first instance, or none (ARC-1.4).
    pub fn create(name: &str, callers: PipeCallers<'_>) -> io::Result<Self> {
        let descriptor = descriptor(&own_sid()?, callers)?;
        let security = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor.get(),
            bInheritHandle: 0,
        };
        let name = wide(name);
        // SAFETY: `name` is zero-terminated and `security` with its descriptor lives until the call
        // returns; the handle is owned by the value returned.
        let handle = owned(unsafe {
            CreateNamedPipeW(
                name.as_ptr(),
                PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED | FILE_FLAG_FIRST_PIPE_INSTANCE,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                1,
                ROOM,
                ROOM,
                0,
                &security,
            )
        })?;
        Ok(Self { handle })
    }

    /// Wait for the next caller, for ever. The connection ends when the guard drops; the name
    /// stays taken. A caller that already left is a connection too: what it wrote is still there,
    /// and nobody else can connect until the guard ends it.
    pub fn accept(&self) -> io::Result<Accepted<'_>> {
        let handle = self.handle.as_raw_handle();
        let mut event = Event::new()?;
        let accepted = Accepted { instance: self };
        // SAFETY: the pipe is open for overlapped use, and `event` lives until `wait_for` has seen
        // the end of the operation.
        let connected = unsafe { ConnectNamedPipe(handle, event.operation()) };
        if connected == 0 {
            let error = io::Error::last_os_error().raw_os_error();
            let already = [ERROR_PIPE_CONNECTED, ERROR_NO_DATA].map(|code| Some(code.cast_signed()));
            if already.contains(&error) {
                return Ok(accepted);
            }
        }
        wait_for(handle, connected, &mut event, None)?;
        Ok(accepted)
    }
}

/// A connection of the receiver, ended when it drops.
#[derive(Debug)]
pub struct Accepted<'pipe> {
    instance: &'pipe PipeInstance,
}

impl Accepted<'_> {
    /// Read at most `bytes.len()` bytes in at most `time`.
    pub fn read(&self, bytes: &mut [u8], time: Duration) -> io::Result<usize> {
        read(self.instance.handle.as_raw_handle(), bytes, time)
    }

    /// Write at most `bytes.len()` bytes in at most `time`.
    pub fn write(&self, bytes: &[u8], time: Duration) -> io::Result<usize> {
        write(self.instance.handle.as_raw_handle(), bytes, time)
    }

    /// The security identifier of the account of the caller, as the system knows it. The system
    /// says it only once something was read from the pipe.
    pub fn caller(&self) -> io::Result<String> {
        self.of_the_caller(sid_of_token)
    }

    /// Whether the system says that the caller is an elevated administrator of this computer (PRC-5.2). It says it
    /// only once something was read from the pipe.
    pub fn is_of_an_administrator(&self) -> io::Result<bool> {
        self.of_the_caller(is_of_an_elevated_administrator)
    }

    /// What `ask` says of the token of the caller, which this thread has only meanwhile.
    fn of_the_caller<T>(&self, ask: fn(HANDLE) -> io::Result<T>) -> io::Result<T> {
        // SAFETY: the handle is that of the receiver of an open pipe.
        if unsafe { ImpersonateNamedPipeClient(self.instance.handle.as_raw_handle()) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let said = of_this_thread(ask);
        // SAFETY: it only gives this thread its own account back.
        if unsafe { RevertToSelf() } == 0 {
            // Going on with the rights of another account is never safe.
            std::process::abort();
        }
        said
    }
}

impl Drop for Accepted<'_> {
    fn drop(&mut self) {
        // SAFETY: the handle is that of the receiver of a pipe that this value borrows.
        unsafe { DisconnectNamedPipe(self.instance.handle.as_raw_handle()) };
    }
}

/// What `ask` says of the token of this thread, which now is that of the caller, only to be identified.
fn of_this_thread<T>(ask: fn(HANDLE) -> io::Result<T>) -> io::Result<T> {
    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: the pseudo handle of the thread needs no closing; the token is opened with the rights
    // of this process and closed below.
    if unsafe { OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, 1, &mut token) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let said = ask(token);
    // SAFETY: `token` was opened above and is used no more.
    unsafe { CloseHandle(token) };
    said
}

impl PipeEnd {
    /// Open the pipe `name`, waiting at most `time` while another caller has it. The receiver may
    /// only identify this account, never act as it (ARC-1.4).
    pub fn open(name: &str, time: Duration) -> io::Result<Self> {
        let name = wide(name);
        let open = || {
            // SAFETY: `name` is zero-terminated; the handle is owned by the value returned.
            owned(unsafe {
                CreateFileW(
                    name.as_ptr(),
                    CALLER_RIGHTS,
                    0,
                    std::ptr::null(),
                    OPEN_EXISTING,
                    FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                    std::ptr::null_mut(),
                )
            })
        };
        let milliseconds = u32::try_from(time.as_millis()).unwrap_or(u32::MAX - 1);
        for _ in 0..ATTEMPTS {
            match open() {
                Err(error) if error.raw_os_error() == Some(ERROR_PIPE_BUSY.cast_signed()) => {}
                other => return other.map(|handle| Self { handle }),
            }
            // SAFETY: `name` is zero-terminated.
            if unsafe { WaitNamedPipeW(name.as_ptr(), milliseconds) } == 0 {
                break;
            }
        }
        Err(io::ErrorKind::TimedOut.into())
    }

    /// The security identifier of the account that made the pipe. Only an account itself, or one
    /// with the right to restore files, can make what it owns.
    pub fn owner(&self) -> io::Result<String> {
        let mut owner: PSID = std::ptr::null_mut();
        let mut descriptor: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
        // SAFETY: the handle is open with the right to read its security; `descriptor` receives an
        // allocation that holds `owner`, freed below.
        let status = unsafe {
            GetSecurityInfo(
                self.handle.as_raw_handle(),
                SE_KERNEL_OBJECT,
                OWNER_SECURITY_INFORMATION,
                &mut owner,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut descriptor,
            )
        };
        if status != ERROR_SUCCESS {
            return Err(io::Error::from_raw_os_error(status.cast_signed()));
        }
        let descriptor = Descriptor::of_the_system(descriptor);
        // SAFETY: `owner` points inside `descriptor`, which lives until the end of this function.
        let sid = unsafe { text_of_sid(owner) };
        drop(descriptor);
        sid
    }

    /// Read at most `bytes.len()` bytes in at most `time`.
    pub fn read(&self, bytes: &mut [u8], time: Duration) -> io::Result<usize> {
        read(self.handle.as_raw_handle(), bytes, time)
    }

    /// Write at most `bytes.len()` bytes in at most `time`.
    pub fn write(&self, bytes: &[u8], time: Duration) -> io::Result<usize> {
        write(self.handle.as_raw_handle(), bytes, time)
    }
}

fn read(handle: HANDLE, bytes: &mut [u8], time: Duration) -> io::Result<usize> {
    let length = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
    let mut event = Event::new()?;
    // SAFETY: `bytes` has at least `length` bytes, and it and `event` live until `wait_for` has
    // seen the end of the operation, also when its time ends.
    let done = unsafe {
        ReadFile(
            handle,
            bytes.as_mut_ptr(),
            length,
            std::ptr::null_mut(),
            event.operation(),
        )
    };
    wait_for(handle, done, &mut event, Some(time))
}

fn write(handle: HANDLE, bytes: &[u8], time: Duration) -> io::Result<usize> {
    let length = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
    let mut event = Event::new()?;
    // SAFETY: `bytes` has at least `length` bytes, and it and `event` live until `wait_for` has
    // seen the end of the operation, also when its time ends.
    let done = unsafe { WriteFile(handle, bytes.as_ptr(), length, std::ptr::null_mut(), event.operation()) };
    wait_for(handle, done, &mut event, Some(time))
}

#[cfg(test)]
#[allow(
    clippy::expect_used,
    reason = "tests: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]
mod tests {
    use super::super::elevation::is_elevated_administrator;
    use super::*;
    use windows_sys::Win32::Security::{
        CreateRestrictedToken, ImpersonateLoggedOnUser, LUA_TOKEN, TOKEN_ASSIGN_PRIMARY, TOKEN_DUPLICATE,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    const TIME: Duration = Duration::from_secs(10);

    /// Do `act` as this account without its elevation, which is what a program of an administrator that nobody
    /// elevated has.
    fn without_elevation<T>(act: impl FnOnce() -> T) -> T {
        let (mut own, mut limited): (HANDLE, HANDLE) = (std::ptr::null_mut(), std::ptr::null_mut());
        let rights = TOKEN_QUERY | TOKEN_DUPLICATE | TOKEN_ASSIGN_PRIMARY;
        // SAFETY: the pseudo handle needs no closing; `own` receives a handle that is closed below.
        assert_ne!(unsafe { OpenProcessToken(GetCurrentProcess(), rights, &mut own) }, 0);
        let (accounts, rights) = (std::ptr::null(), std::ptr::null());
        // SAFETY: `own` is open; no list is given, as the numbers say; `limited` receives a handle closed below.
        let made = unsafe { CreateRestrictedToken(own, LUA_TOKEN, 0, accounts, 0, rights, 0, accounts, &mut limited) };
        assert_ne!(made, 0, "{}", io::Error::last_os_error());
        // SAFETY: `limited` is an open token of this account.
        let acts = unsafe { ImpersonateLoggedOnUser(limited) };
        assert_ne!(acts, 0, "{}", io::Error::last_os_error());
        let done = act();
        // SAFETY: it only gives this thread its own account back.
        assert_ne!(unsafe { RevertToSelf() }, 0);
        for token in [own, limited] {
            // SAFETY: both were opened above and are used no more.
            unsafe { CloseHandle(token) };
        }
        done
    }

    /// The list of the pipe lets this account in as its owner, so that what the system says of the token is all that
    /// is left to refuse it.
    #[test]
    fn prc_5_2_an_administrator_that_is_not_elevated_is_none() {
        let own = own_sid().expect("an account");
        for (is_elevated, expected) in [(true, is_elevated_administrator()), (false, false)] {
            let name = format!(r"\\.\pipe\ornis-test-elevated-{}-{is_elevated}", std::process::id());
            let callers = PipeCallers {
                account: "S-1-5-19",
                administrators: true,
            };
            let pipe = PipeInstance::create(&name, callers).expect("made");
            let open = || PipeEnd::open(&name, TIME).expect("open");
            let caller = if is_elevated { open() } else { without_elevation(open) };
            let accepted = pipe.accept().expect("accepted");
            assert_eq!(caller.write(b"x", TIME).expect("written"), 1);
            assert_eq!(accepted.read(&mut [0], TIME).expect("read"), 1);
            assert_eq!(accepted.caller().expect("known"), own);
            assert_eq!(
                accepted.is_of_an_administrator().expect("known"),
                expected,
                "{is_elevated}"
            );
        }
    }
}
