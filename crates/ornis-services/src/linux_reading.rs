//! The right of `ornis` to read the backups of a folder that a person chose, on Linux (PRC-5.2, operation 8, only to read). It is
//! one more entry of the list of each file (`acl(5)`): its owner, its group and its mode stay as they are.

use crate::chosen::is_a_backup;
use crate::error::SystemError;
use crate::ground::Inside;
use crate::linux_chosen::{Accounts, open_checked, open_folder};
use crate::systemd::account;
use ornis_module::ServiceName;
use rustix::fs::{Dir, Mode, OFlags, XattrFlags, fgetxattr, fsetxattr, fstat, openat};
use rustix::io::Errno;
use std::fs::File;
use std::io::Error;
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::fs::MetadataExt;
use std::path::Path;

/// The name of the list of a file.
const LIST: &str = "system.posix_acl_access";
/// The version of its form, which comes first.
const VERSION: u32 = 2;
/// More than any list of the disks of Linux has.
const LONGEST: usize = 64 * 1024;
/// The kinds of its entries, in their order.
const OWNER: u16 = 0x01;
const USER: u16 = 0x02;
const GROUP: u16 = 0x04;
const OTHER_GROUP: u16 = 0x08;
const MASK: u16 = 0x10;
const OTHERS: u16 = 0x20;
/// The account of an entry that is of none.
const NOBODY: u32 = u32::MAX;
/// The rights to read a file, and to look for a name in a folder.
const READ: u16 = 4;
const SEARCH: u16 = 1;

/// One entry of a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Entry {
    kind: u16,
    rights: u16,
    account: u32,
}

/// The entries that `bytes` write; `None` for another form.
fn read_list(bytes: &[u8]) -> Option<Vec<Entry>> {
    let (version, entries) = bytes.split_first_chunk::<4>()?;
    let is_whole = u32::from_le_bytes(*version) == VERSION && entries.len() % 8 == 0;
    is_whole.then_some(())?;
    let entry = |bytes: &[u8]| {
        let [a, b, c, d, rest @ ..] = bytes else { return None };
        Some(Entry {
            kind: u16::from_le_bytes([*a, *b]),
            rights: u16::from_le_bytes([*c, *d]),
            account: u32::from_le_bytes(rest.try_into().ok()?),
        })
    };
    entries.as_chunks::<8>().0.iter().map(|bytes| entry(bytes)).collect()
}

fn write_list(entries: &[Entry]) -> Vec<u8> {
    let mut bytes = VERSION.to_le_bytes().to_vec();
    for entry in entries {
        bytes.extend(entry.kind.to_le_bytes());
        bytes.extend(entry.rights.to_le_bytes());
        bytes.extend(entry.account.to_le_bytes());
    }
    bytes
}

/// The entries that the mode `mode` stands for in a file without a list.
fn of_mode(mode: u32) -> Vec<Entry> {
    let of = |kind, shift: u32| Entry {
        kind,
        rights: u16::try_from(mode >> shift & 7).unwrap_or(0),
        account: NOBODY,
    };
    vec![of(OWNER, 6), of(GROUP, 3), of(OTHERS, 0)]
}

/// `entries` where `user` has `rights` besides, and everybody else exactly what it had.
fn with_reader(entries: &[Entry], user: u32, rights: u16) -> Vec<Entry> {
    let limit = entries
        .iter()
        .find(|entry| entry.kind == MASK)
        .map_or(7, |mask| mask.rights);
    let (mut list, mut own) = (Vec::new(), rights);
    for entry in entries.iter().filter(|entry| entry.kind != MASK) {
        let is_limited = matches!(entry.kind, USER | GROUP | OTHER_GROUP);
        // The mask below is wider: what the one of before kept from somebody is kept in its own entry.
        let rights = if is_limited { entry.rights & limit } else { entry.rights };
        if (entry.kind, entry.account) == (USER, user) {
            own |= rights;
        } else {
            list.push(Entry { rights, ..*entry });
        }
    }
    list.push(Entry {
        kind: USER,
        rights: own,
        account: user,
    });
    let limited = list
        .iter()
        .filter(|entry| matches!(entry.kind, USER | GROUP | OTHER_GROUP));
    let mask = limited.fold(0, |mask, entry| mask | entry.rights);
    list.push(Entry {
        kind: MASK,
        rights: mask,
        account: NOBODY,
    });
    list.sort_by_key(|entry| (entry.kind, entry.account));
    list
}

/// Let `user` do `rights` with the open `file`. On a disk that has no lists nothing is given: there everybody reads what the
/// options of its mount say.
fn let_do(file: impl AsFd, user: u32, rights: u16) -> Result<(), SystemError> {
    let found = fstat(&file).map_err(Error::from)?;
    let of_the_owner = u16::try_from(found.st_mode >> 6 & 7).unwrap_or(0);
    if found.st_uid == user && of_the_owner & rights == rights {
        return Ok(());
    }
    let mut bytes = vec![0; LONGEST];
    let before = match fgetxattr(&file, LIST, &mut bytes[..]) {
        Ok(length) => {
            read_list(bytes.get(..length).unwrap_or_default()).ok_or(Error::from(std::io::ErrorKind::InvalidData))?
        }
        Err(Errno::NODATA) => of_mode(found.st_mode),
        Err(Errno::OPNOTSUPP) => return Ok(()),
        Err(error) => return Err(Error::from(error).into()),
    };
    let after = with_reader(&before, user, rights);
    if after == before {
        return Ok(());
    }
    match fsetxattr(&file, LIST, &write_list(&after), XattrFlags::empty()) {
        Ok(()) | Err(Errno::OPNOTSUPP) => Ok(()),
        Err(error) => Err(Error::from(error).into()),
    }
}

/// Open the regular file `name` of `folder`: no link is followed, no pipe waited for, and one with a second name may be that of
/// another place.
fn open_file(folder: &OwnedFd, name: &std::ffi::CStr) -> Option<File> {
    let flags = OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::NOCTTY | OFlags::RDONLY | OFlags::CLOEXEC;
    let file = File::from(openat(folder, name, flags, Mode::empty()).ok()?);
    let found = file.metadata().ok()?;
    (found.is_file() && found.nlink() == 1).then_some(file)
}

/// Let `ornis` read the folder `inside` of `chosen`: see [`Ground::let_read_backups`](crate::Ground::let_read_backups).
pub(crate) fn let_read(chosen: &Path, inside: &Inside<'_>) -> Result<bool, SystemError> {
    let (user, _) = account(ServiceName::ornis().as_str())?;
    let folder = open_checked(chosen, inside, &Accounts::of(inside.services)?)?;
    let Some(found) = open_folder(&folder, inside.name) else {
        return Ok(false);
    };
    for entry in Dir::read_from(&found).map_err(Error::from)? {
        let entry = entry.map_err(Error::from)?;
        let name = entry.file_name();
        if name.to_str().is_ok_and(is_a_backup)
            && let Some(file) = open_file(&found, name)
        {
            // One that does not take it, as on a disk that is only read, does not keep the others from it, and `ornis` tries to read it
            // all the same.
            let _given = let_do(&file, user, READ);
        }
    }
    let _given = let_do(&found, user, READ | SEARCH);
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::{Entry, GROUP, MASK, NOBODY, OTHERS, OWNER, READ, USER, of_mode, read_list, with_reader, write_list};

    const ORNIS: u32 = 990;

    fn entry(kind: u16, rights: u16, account: u32) -> Entry {
        Entry { kind, rights, account }
    }

    #[test]
    fn prc_5_2_case_29d_one_account_reads_more_and_nobody_else() {
        // A closed file: its group had nothing, and has nothing.
        let list = with_reader(&of_mode(0o100_600), ORNIS, READ);
        let expected = [
            entry(OWNER, 6, NOBODY),
            entry(USER, 4, ORNIS),
            entry(GROUP, 0, NOBODY),
            entry(MASK, 4, NOBODY),
            entry(OTHERS, 0, NOBODY),
        ];
        assert_eq!(list, expected);
        assert_eq!(with_reader(&list, ORNIS, READ), list, "the same again");
        assert_eq!(read_list(&write_list(&list)).as_deref(), Some(&list[..]));
        // What a narrower mask kept from another account stays kept from it.
        let before = [
            entry(OWNER, 6, NOBODY),
            entry(USER, 7, 1000),
            entry(GROUP, 5, NOBODY),
            entry(MASK, 1, NOBODY),
            entry(OTHERS, 0, NOBODY),
        ];
        let after = with_reader(&before, ORNIS, READ);
        assert!(after.contains(&entry(USER, 1, 1000)) && after.contains(&entry(GROUP, 1, NOBODY)));
        assert!(after.contains(&entry(MASK, 5, NOBODY)));
        for wrong in [&b""[..], b"\x02\0\0", b"\x03\0\0\0", b"\x02\0\0\0\x01"] {
            assert_eq!(read_list(wrong), None, "{wrong:?}");
        }
    }
}
