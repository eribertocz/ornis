//! The physical disks of a folder, and whether the computer sleeps while it is plugged in (INS-5.2).

use super::folders::wide_path;
use std::collections::BTreeSet;
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use windows_sys::Win32::Foundation::{INVALID_HANDLE_VALUE, LocalFree, NO_ERROR};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, GetVolumeNameForVolumeMountPointW, GetVolumePathNameW,
    IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS, OPEN_EXISTING,
};
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::System::Ioctl::VOLUME_DISK_EXTENTS;
use windows_sys::Win32::System::Power::{PowerGetActiveScheme, PowerReadACValueIndex};
use windows_sys::Win32::System::SystemServices::{GUID_SLEEP_SUBGROUP, GUID_STANDBY_TIMEOUT};

/// The longest path, and the longest name of a volume, in units.
const LONGEST: usize = 32_768;
/// The room of the answer: about 40 disks of one volume.
const ROOM: usize = 128;

/// `done`, or the last failure of the system.
fn checked(done: i32) -> io::Result<()> {
    if done == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// The volume of `folder`, opened without any access, which every account may do.
fn volume_of(folder: &Path) -> io::Result<OwnedHandle> {
    let path = wide_path(folder);
    let (mut place, mut volume) = (vec![0u16; LONGEST], vec![0u16; LONGEST]);
    // SAFETY: `path` is zero-terminated, and `place` has the units that are stated.
    checked(unsafe { GetVolumePathNameW(path.as_ptr(), place.as_mut_ptr(), LONGEST as u32) })?;
    // SAFETY: the system wrote a zero-terminated text in `place`; `volume` has the units that are stated.
    checked(unsafe { GetVolumeNameForVolumeMountPointW(place.as_ptr(), volume.as_mut_ptr(), LONGEST as u32) })?;
    // The device of the volume is its name without the last separator.
    let end = volume.iter().position(|unit| *unit == 0).unwrap_or(0);
    if let Some(last) = end.checked_sub(1) {
        volume[last] = 0;
    }
    let share = FILE_SHARE_READ | FILE_SHARE_WRITE;
    // SAFETY: `volume` is zero-terminated; no access is asked; the rest may be null.
    let handle = unsafe {
        CreateFileW(
            volume.as_ptr(),
            0,
            share,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the handle was just opened, is valid, and nothing else closes it.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

/// The numbers of the physical disks that hold `folder`.
pub fn disks_of(folder: &Path) -> io::Result<BTreeSet<u32>> {
    let volume = volume_of(folder)?;
    let (mut answer, mut written) = ([0u64; ROOM], 0u32);
    // SAFETY: the handle is open, there is no input, and `answer` has the bytes that are stated.
    checked(unsafe {
        DeviceIoControl(
            volume.as_raw_handle(),
            IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS,
            std::ptr::null(),
            0,
            answer.as_mut_ptr().cast(),
            size_of_val(&answer) as u32,
            &mut written,
            std::ptr::null_mut(),
        )
    })?;
    let extents: *const VOLUME_DISK_EXTENTS = answer.as_ptr().cast();
    // SAFETY: the system wrote the structure at the start of the aligned buffer, and said how many follow, all
    // inside it, or it would have failed.
    let extents = unsafe {
        let first = std::ptr::addr_of!((*extents).Extents).cast();
        std::slice::from_raw_parts::<windows_sys::Win32::System::Ioctl::DISK_EXTENT>(
            first,
            (*extents).NumberOfDiskExtents as usize,
        )
    };
    Ok(extents.iter().map(|extent| extent.DiskNumber).collect())
}

/// Whether the power plan in use lets the computer sleep while it is plugged in; `None` when it cannot be read.
pub fn sleeps_plugged_in() -> Option<bool> {
    let mut plan = std::ptr::null_mut();
    // SAFETY: a null root is the only one that is allowed, and `plan` receives a pointer that is freed below.
    if unsafe { PowerGetActiveScheme(std::ptr::null_mut(), &mut plan) } != NO_ERROR {
        return None;
    }
    let mut seconds = 0;
    // SAFETY: the plan is that of the call before, both identifiers are constants, and `seconds` receives one
    // number.
    let read = unsafe {
        PowerReadACValueIndex(
            std::ptr::null_mut(),
            plan,
            &GUID_SLEEP_SUBGROUP,
            &GUID_STANDBY_TIMEOUT,
            &mut seconds,
        )
    };
    // SAFETY: the system made the plan with `LocalAlloc`, and it is not used again.
    unsafe { LocalFree(plan.cast()) };
    // Zero is never.
    (read == NO_ERROR).then_some(seconds != 0)
}
