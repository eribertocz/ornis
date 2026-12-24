//! Which process listens on a port, and which program and service it is (INS-5.1, INS-5.6).

use crate::system::accounts::wide;
use std::ffi::OsString;
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_INSUFFICIENT_BUFFER, NO_ERROR};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, MIB_TCP6ROW_OWNER_PID, MIB_TCPROW_OWNER_PID, TCP_TABLE_OWNER_PID_LISTENER,
};
use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6};
use windows_sys::Win32::System::Services::{
    CloseServiceHandle, ENUM_SERVICE_STATUS_PROCESSW, EnumServicesStatusExW, GetServiceDisplayNameW, OpenSCManagerW,
    SC_ENUM_PROCESS_INFO, SC_HANDLE, SC_MANAGER_CONNECT, SC_MANAGER_ENUMERATE_SERVICE, SERVICE_ACTIVE, SERVICE_WIN32,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};

/// How often a table is asked again because it grew meanwhile.
const TRIES: usize = 8;
/// The longest path of a program, in units.
const PATH_UNITS: usize = 32_768;

/// The table of the listeners of `family`, as the system writes it: its bytes, in units of eight so that
/// every row is aligned.
fn table(family: u16) -> io::Result<Vec<u64>> {
    let mut bytes = 0u32;
    let mut table: Vec<u64> = Vec::new();
    for _ in 0..TRIES {
        let place = if table.is_empty() {
            std::ptr::null_mut()
        } else {
            table.as_mut_ptr().cast()
        };
        let family = family.into();
        // SAFETY: `place` is null with 0 bytes, or a buffer of at least `bytes` bytes that lives until the
        // call returns.
        let status = unsafe { GetExtendedTcpTable(place, &mut bytes, 0, family, TCP_TABLE_OWNER_PID_LISTENER, 0) };
        match status {
            NO_ERROR => return Ok(table),
            ERROR_INSUFFICIENT_BUFFER => table = vec![0; bytes as usize / 8 + 1],
            status => return Err(io::Error::from_raw_os_error(status.cast_signed())),
        }
    }
    Err(io::ErrorKind::WouldBlock.into())
}

/// The rows of `table`, whose first number says how many there are.
fn rows<Row: Copy>(table: &[u64]) -> Vec<Row> {
    let Some(first) = table.first() else {
        return Vec::new();
    };
    // Both structures have the number and then the rows, whose fields are of four bytes and of one.
    let room = (table.len() * 8 - 4) / size_of::<Row>();
    let count = usize::try_from(*first & u64::from(u32::MAX)).unwrap_or(0).min(room);
    // SAFETY: the rows begin 4 bytes after the start of the buffer, they are plain numbers whose alignment
    // is 4, and `count` of them fit in it.
    let rows = unsafe { std::slice::from_raw_parts(table.as_ptr().cast::<u8>().add(4).cast::<Row>(), count) };
    rows.to_vec()
}

/// The processes that listen on `port` of TCP, each once: several may, each on another address.
pub fn listening_processes(port: u16) -> io::Result<Vec<u32>> {
    // The system writes the number of a port in the order of the network, in the lower half.
    let is_it = |number: u32| u16::from_be((number & 0xFFFF) as u16) == port;
    let v4 = rows::<MIB_TCPROW_OWNER_PID>(&table(AF_INET)?).into_iter();
    let v4 = v4.map(|row| (row.dwLocalPort, row.dwOwningPid));
    let v6 = rows::<MIB_TCP6ROW_OWNER_PID>(&table(AF_INET6)?).into_iter();
    let every = v4.chain(v6.map(|row| (row.dwLocalPort, row.dwOwningPid)));
    let mut processes: Vec<u32> = every
        .filter(|(port, _)| is_it(*port))
        .map(|(_, process)| process)
        .collect();
    processes.sort_unstable();
    processes.dedup();
    Ok(processes)
}

/// The program of the process `process`, when this account may know it.
pub fn process_program(process: u32) -> Option<PathBuf> {
    // SAFETY: only a number is given; the handle is closed below.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process) };
    if handle.is_null() {
        return None;
    }
    let (mut path, mut units) = (vec![0u16; PATH_UNITS], PATH_UNITS as u32);
    // SAFETY: `handle` is open and `path` has `units` units, as stated.
    let read = unsafe { QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, path.as_mut_ptr(), &mut units) };
    // SAFETY: `handle` was opened above and is used no more.
    unsafe { CloseHandle(handle) };
    (read != 0).then(|| OsString::from_wide(&path[..units as usize]).into())
}

/// The manager of the services, closed when it is dropped.
struct Manager(SC_HANDLE);

impl Manager {
    fn open() -> Option<Self> {
        // SAFETY: the two null texts name this computer and its only database.
        let handle = unsafe {
            OpenSCManagerW(
                std::ptr::null(),
                std::ptr::null(),
                SC_MANAGER_CONNECT | SC_MANAGER_ENUMERATE_SERVICE,
            )
        };
        (!handle.is_null()).then_some(Self(handle))
    }
}

impl Drop for Manager {
    fn drop(&mut self) {
        // SAFETY: the handle was opened by `open` and is used no more.
        unsafe { CloseServiceHandle(self.0) };
    }
}

/// The zero-terminated text at `text`.
///
/// # Safety
///
/// `text` is null, or points to a zero-terminated text that lives until the call returns.
// SAFETY: the caller keeps what "Safety" above states; every call says why it does.
unsafe fn text_at(text: *const u16) -> String {
    if text.is_null() {
        return String::new();
    }
    let mut length = 0;
    // SAFETY: every unit up to the final zero may be read, as the caller states.
    while unsafe { *text.add(length) } != 0 {
        length += 1;
    }
    // SAFETY: `text` has `length` units before its zero, as just counted.
    String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(text, length) })
}

/// The services that run in one process.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunningServices {
    /// Their names in the service manager.
    pub names: Vec<String>,
    /// The title of the first.
    pub title: String,
}

/// The services that run in the process `process`.
pub fn service_of_process(process: u32) -> Option<RunningServices> {
    let manager = Manager::open()?;
    let (mut buffer, mut bytes): (Vec<u64>, u32) = (Vec::new(), 0);
    for _ in 0..TRIES {
        let (mut needed, mut count, mut resume) = (0u32, 0u32, 0u32);
        let place = if buffer.is_empty() {
            std::ptr::null_mut()
        } else {
            buffer.as_mut_ptr().cast()
        };
        // SAFETY: the manager is open; `place` is null with 0 bytes, or a buffer of `bytes` bytes; the
        // numbers live until the call returns, and a null group means every one.
        let listed = unsafe {
            EnumServicesStatusExW(
                manager.0,
                SC_ENUM_PROCESS_INFO,
                SERVICE_WIN32,
                SERVICE_ACTIVE,
                place,
                bytes,
                &mut needed,
                &mut count,
                &mut resume,
                std::ptr::null(),
            )
        };
        if listed == 0 {
            // More room than now is needed, because a service may start meanwhile.
            bytes = (bytes + needed).next_multiple_of(8) + 4096;
            buffer = vec![0; bytes as usize / 8];
            continue;
        }
        // SAFETY: the system wrote `count` structures at the start of the aligned buffer.
        let services = unsafe {
            std::slice::from_raw_parts(buffer.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>(), count as usize)
        };
        let of_process = services.iter();
        let of_process = of_process.filter(|service| service.ServiceStatusProcess.dwProcessId == process);
        let texts_of = |one: &ENUM_SERVICE_STATUS_PROCESSW| {
            // SAFETY: the texts of the structures are in the same buffer, which lives until the end.
            unsafe { (text_at(one.lpServiceName), text_at(one.lpDisplayName)) }
        };
        let (names, titles): (Vec<String>, Vec<String>) = of_process.map(texts_of).unzip();
        return (!names.is_empty()).then(|| RunningServices {
            names,
            title: titles.into_iter().next().unwrap_or_default(),
        });
    }
    None
}

/// The title that a person sees of the service `name`.
pub fn service_title(name: &str) -> Option<String> {
    let manager = Manager::open()?;
    let (name, mut title, mut units) = (wide(name), vec![0u16; 512], 512u32);
    // SAFETY: the manager is open, `name` is zero-terminated and `title` has `units` units.
    let read = unsafe { GetServiceDisplayNameW(manager.0, name.as_ptr(), title.as_mut_ptr(), &mut units) };
    (read != 0).then(|| String::from_utf16_lossy(&title[..units as usize]))
}
