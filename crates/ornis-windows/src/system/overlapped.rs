//! Operations of the system that end by themselves or after a time.

use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::time::Duration;
use windows_sys::Win32::Foundation::{ERROR_IO_PENDING, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Threading::{CreateEventW, INFINITE, WaitForSingleObject};

/// The event of one operation, which the system sets when the operation ends.
pub struct Event {
    event: OwnedHandle,
    operation: Box<OVERLAPPED>,
}

impl Event {
    /// A new event, not set.
    pub fn new() -> io::Result<Self> {
        // SAFETY: an event without a name and with the default security; the handle is owned below.
        let event = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
        if event.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: the handle was just opened and belongs to nobody else.
        let event = unsafe { OwnedHandle::from_raw_handle(event) };
        let mut operation = Box::new(OVERLAPPED::default());
        operation.hEvent = event.as_raw_handle();
        Ok(Self { event, operation })
    }

    /// The operation to give to the system. It stays where it is while this value lives.
    pub fn operation(&mut self) -> *mut OVERLAPPED {
        &raw mut *self.operation
    }
}

/// Wait at most `time`, or for ever, for the operation that `handle` began with `event`: `begun` is
/// what the call that began it returned. The bytes that it moved. An operation whose time ends is
/// cancelled, and the system no longer uses its memory when this returns.
pub fn wait_for(handle: HANDLE, begun: i32, event: &mut Event, time: Option<Duration>) -> io::Result<usize> {
    if begun == 0 {
        let error = io::Error::last_os_error();
        if error.raw_os_error() != Some(ERROR_IO_PENDING.cast_signed()) {
            return Err(error);
        }
    }
    let milliseconds = time.map_or(INFINITE, |time| u32::try_from(time.as_millis()).unwrap_or(INFINITE - 1));
    // SAFETY: the event is open while `event` lives.
    let waited = unsafe { WaitForSingleObject(event.event.as_raw_handle(), milliseconds) };
    if waited != WAIT_OBJECT_0 {
        // SAFETY: `handle` is open and the operation is that of `event`.
        unsafe { CancelIoEx(handle, event.operation()) };
    }
    let mut moved = 0;
    // SAFETY: the operation is that of `event`; the call waits until the system has ended it.
    let ended = unsafe { GetOverlappedResult(handle, event.operation(), &mut moved, 1) };
    let error = io::Error::last_os_error();
    if waited == WAIT_TIMEOUT && ended == 0 {
        return Err(io::ErrorKind::TimedOut.into());
    }
    if ended == 0 {
        return Err(error);
    }
    Ok(moved as usize)
}
