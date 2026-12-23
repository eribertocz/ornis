//! The named pipe of a local call (ARC-1.3, ARC-1.4): made as the first instance, closed to other
//! computers and to every account but two, each end able to ask the system who the other is.

use super::accounts::{own_sid, sid_of_token, text_of_sid, wide};
use super::overlapped::{Event, wait_for};
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::time::Duration;
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_NO_DATA, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, ERROR_SUCCESS, HANDLE, HLOCAL,
    INVALID_HANDLE_VALUE, LocalFree,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo, SDDL_REVISION_1, SE_KERNEL_OBJECT,
};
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

/// A security descriptor made from its text, freed when it drops.
struct Descriptor(PSECURITY_DESCRIPTOR);

impl Descriptor {
    /// Owned by `owner`, which has every right; `caller` may only call. Nobody else, and nothing
    /// inherited.
    fn new(owner: &str, caller: &str) -> io::Result<Self> {
        let text = wide(&format!(
            "O:{owner}D:P(A;;GA;;;{owner})(A;;GA;;;SY)(A;;{CALLER_RIGHTS:#x};;;{caller})"
        ));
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
}

impl Drop for Descriptor {
    fn drop(&mut self) {
        // SAFETY: the descriptor was allocated by the system for this value, and is freed once.
        unsafe { LocalFree(self.0 as HLOCAL) };
    }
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
    /// Make the pipe `name`, which the account of the security identifier `caller` may call. It
    /// fails when the name is taken: this is the first instance, or none (ARC-1.4).
    pub fn create(name: &str, caller: &str) -> io::Result<Self> {
        let descriptor = Descriptor::new(&own_sid()?, caller)?;
        let security = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor.0,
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
        // SAFETY: the handle is that of the receiver of an open pipe.
        if unsafe { ImpersonateNamedPipeClient(self.instance.handle.as_raw_handle()) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let sid = sid_of_this_thread();
        // SAFETY: it only gives this thread its own account back.
        if unsafe { RevertToSelf() } == 0 {
            // Going on with the rights of another account is never safe.
            std::process::abort();
        }
        sid
    }
}

impl Drop for Accepted<'_> {
    fn drop(&mut self) {
        // SAFETY: the handle is that of the receiver of a pipe that this value borrows.
        unsafe { DisconnectNamedPipe(self.instance.handle.as_raw_handle()) };
    }
}

/// The account of this thread, which now is that of the caller, only to be identified.
fn sid_of_this_thread() -> io::Result<String> {
    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: the pseudo handle of the thread needs no closing; the token is opened with the rights
    // of this process and closed below.
    if unsafe { OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, 1, &mut token) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let sid = sid_of_token(token);
    // SAFETY: `token` was opened above and is used no more.
    unsafe { CloseHandle(token) };
    sid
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
        let descriptor = Descriptor(descriptor);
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
