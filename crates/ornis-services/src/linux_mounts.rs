//! The mounts of Linux, as the kernel shows them.

use std::path::{Path, PathBuf};

/// The file system of a folder: what it is made on, in the table of the mounts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mount {
    /// Where it is mounted.
    pub place: PathBuf,
    /// The numbers of its device.
    pub device: String,
    /// What was mounted, such as `/dev/sda1` or `server:/backups`.
    pub source: String,
}

/// `field` of the table with the letters that the kernel writes as three octal digits after `\`.
fn plain(field: &str) -> PathBuf {
    let codes = [("\\040", " "), ("\\011", "\t"), ("\\012", "\n"), ("\\134", "\\")];
    // The sign itself comes last, so that nothing it begins is read again.
    PathBuf::from(
        codes
            .iter()
            .fold(field.to_owned(), |text, (code, letter)| text.replace(code, letter)),
    )
}

/// The mount of `table`, the text of `/proc/self/mountinfo`, that holds `folder`: the deepest one, and the last of
/// those at one place.
pub fn mount_of(table: &str, folder: &Path) -> Option<Mount> {
    let of_line = |line: &str| {
        let (first, second) = line.split_once(" - ")?;
        let fields: Vec<&str> = first.split(' ').collect();
        let mount = Mount {
            place: plain(fields.get(4)?),
            device: (*fields.get(2)?).to_owned(),
            source: second.split(' ').nth(1)?.to_owned(),
        };
        folder.starts_with(&mount.place).then_some(mount)
    };
    let mounts = table.lines().filter_map(of_line);
    mounts.max_by_key(|mount| mount.place.components().count())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ins_5_2_the_mount_that_holds_a_folder() {
        let table = "25 1 253:0 / / rw - ext4 /dev/mapper/root rw\n\
                     30 25 8:17 / /mnt/my\\040disk rw,nosuid shared:1 - ext4 /dev/sdb1 rw\n\
                     32 25 8:33 / /mnt/a\\134b rw - ext4 /dev/sdc1 rw\n\
                     31 25 0:50 / /mnt/server rw - nfs4 server:/backups rw\ndamaged\n";
        let source = |folder: &str| mount_of(table, Path::new(folder)).map(|mount| mount.source);
        assert_eq!(source("/var/lib").as_deref(), Some("/dev/mapper/root"));
        assert_eq!(source("/mnt/my disk/ornis").as_deref(), Some("/dev/sdb1"));
        assert_eq!(source("/mnt/a\\b/ornis").as_deref(), Some("/dev/sdc1"));
        assert_eq!(source("/mnt/server/a").as_deref(), Some("server:/backups"));
        assert_eq!(source("/mnt/serverless").as_deref(), Some("/dev/mapper/root"));
        assert_eq!(mount_of("", Path::new("/")), None);
    }
}
