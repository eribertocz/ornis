//! Job objects (PRC-2.1, PRT-2.7): every process of the candidate ends with its job.

use std::io;
use std::os::windows::io::AsRawHandle;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_JOB_MEMORY, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectBasicProcessIdList, JobObjectExtendedLimitInformation,
    QueryInformationJobObject, SetInformationJobObject, TerminateJobObject,
};
use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

/// A job object whose processes end when it is closed or terminated.
#[derive(Debug)]
pub struct Job(HANDLE);

// SAFETY: a job handle may be used and closed from any thread.
unsafe impl Send for Job {}

impl Job {
    /// A new job that ends its processes when its last handle closes.
    pub fn new() -> io::Result<Self> {
        Self::with_limit(None)
    }

    /// The same, whose processes together take at most `memory` bytes (PRC-6.1).
    pub fn with_limit(memory: Option<u64>) -> io::Result<Self> {
        // SAFETY: a job without a name and with the default security; the handle is owned by the
        // value returned and closed when it drops.
        let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        let job = Self(handle);
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if let Some(memory) = memory {
            limits.BasicLimitInformation.LimitFlags |= JOB_OBJECT_LIMIT_JOB_MEMORY;
            limits.JobMemoryLimit = usize::try_from(memory).unwrap_or(usize::MAX);
        }
        let size = u32::try_from(size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>())
            .map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
        // SAFETY: `limits` is a structure of `size` bytes of the class given, alive during the call.
        let set = unsafe {
            SetInformationJobObject(
                job.0,
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size,
            )
        };
        if set == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(job)
    }

    /// Put this process in the job, and with it every process that it starts from now on: none of them
    /// is ever outside. This process ends with the job, so the job must live as long as it.
    pub fn hold_this_process(&self) -> io::Result<()> {
        // SAFETY: the job is open while this value lives; the pseudo handle needs no closing.
        let assigned = unsafe { AssignProcessToJobObject(self.0, GetCurrentProcess()) };
        if assigned == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }

    /// Put the process `child` in the job.
    pub fn assign(&self, child: &std::process::Child) -> io::Result<()> {
        // SAFETY: both handles are open: the job by this value, the process by `child`.
        let assigned = unsafe { AssignProcessToJobObject(self.0, child.as_raw_handle()) };
        if assigned == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }

    /// The bytes of memory that the processes of the job, of this account, use together.
    pub fn memory(&self) -> io::Result<u64> {
        // Room for 1 000 processes: a header of two numbers, and the number of each. Eight-byte units,
        // so that the structure is aligned.
        const NUMBERS: usize = 1000;
        let mut list = vec![0u64; NUMBERS + 1];
        let size = u32::try_from(list.len() * 8).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
        // SAFETY: the job is open; `list` has `size` bytes for the class given, and the system writes no
        // more than them.
        let read = unsafe {
            QueryInformationJobObject(
                self.0,
                JobObjectBasicProcessIdList,
                list.as_mut_ptr().cast(),
                size,
                std::ptr::null_mut(),
            )
        };
        if read == 0 {
            return Err(io::Error::last_os_error());
        }
        // The second half of the first unit is how many numbers follow.
        let count = usize::try_from(list[0] >> 32).unwrap_or(0).min(NUMBERS);
        let processes = list[1..=count].iter().filter_map(|number| u32::try_from(*number).ok());
        Ok(processes.filter_map(|process| memory_of(process).ok()).sum())
    }

    /// End every process of the job.
    pub fn terminate(&self) -> io::Result<()> {
        // SAFETY: the job handle is open while this value lives.
        let ended = unsafe { TerminateJobObject(self.0, 1) };
        if ended == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }
}

/// The bytes of memory that only the process `number` uses.
fn memory_of(number: u32) -> io::Result<u64> {
    // SAFETY: the call takes three numbers; the handle is closed below.
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, number) };
    if process.is_null() {
        return Err(io::Error::last_os_error());
    }
    let mut counters = PROCESS_MEMORY_COUNTERS_EX::default();
    let size = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    counters.cb = size;
    // SAFETY: the process is open; `counters` has `size` bytes, and its first part is the structure that
    // the call names.
    let read = unsafe { K32GetProcessMemoryInfo(process, (&raw mut counters).cast(), size) };
    let error = io::Error::last_os_error();
    // SAFETY: the handle was opened above and is used no more.
    unsafe { CloseHandle(process) };
    if read == 0 {
        Err(error)
    } else {
        Ok(counters.PrivateUsage as u64)
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        // SAFETY: the handle was opened by `new` and is closed once, here.
        unsafe { CloseHandle(self.0) };
    }
}
