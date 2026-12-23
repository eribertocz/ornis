//! The free room of a disk (PRC-8.2).

use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

/// The bytes that this account may still write on the disk of `folder`, and the size of the disk.
pub fn disk_room(folder: &Path) -> io::Result<(u64, u64)> {
    let path: Vec<u16> = folder.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let (mut free, mut total) = (0, 0);
    // SAFETY: `path` is a zero-terminated text that lives until the call returns, `free` and
    // `total` receive one number each, and the last argument may be null.
    let read = unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut free, &mut total, std::ptr::null_mut()) };
    if read == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok((free, total))
}
