//! The disks of Linux and its sleep, as the kernel and the settings show them to every account (INS-5.2).

use std::collections::BTreeSet;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// Where the kernel shows the devices of blocks by their numbers and by their names.
const BLOCKS: [&str; 2] = ["/sys/dev/block", "/sys/class/block"];
/// The most layers between a folder and its disk.
const LAYERS: u8 = 8;

/// The file system of a folder: what it is made on, in the table of the mounts.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Mount {
    /// The numbers of its device.
    device: String,
    /// What was mounted, such as `/dev/sda1` or `server:/backups`.
    source: String,
}

/// The mount of `table`, the text of `/proc/self/mountinfo`, that holds `folder`: the deepest one, and the last of
/// those at one place.
fn mount_of(table: &str, folder: &Path) -> Option<Mount> {
    let of_line = |line: &str| {
        let (first, second) = line.split_once(" - ")?;
        let fields: Vec<&str> = first.split(' ').collect();
        // The kernel writes a space as `\\040`.
        let place = PathBuf::from(fields.get(4)?.replace("\\040", " "));
        let mount = Mount {
            device: (*fields.get(2)?).to_owned(),
            source: second.split(' ').nth(1)?.to_owned(),
        };
        folder.starts_with(&place).then(|| (place.components().count(), mount))
    };
    let mounts = table.lines().filter_map(of_line);
    mounts.max_by_key(|(depth, _)| *depth).map(|(_, mount)| mount)
}

/// The folder of the kernel of the device of `folder`, or what was mounted there, when it is no device.
fn device_of(folder: &Path) -> Option<Result<PathBuf, String>> {
    let folder = std::fs::canonicalize(folder).ok()?;
    let mount = mount_of(&std::fs::read_to_string("/proc/self/mountinfo").ok()?, &folder)?;
    let numbered = |numbers: &str| std::fs::canonicalize(Path::new(BLOCKS[0]).join(numbers)).ok();
    if let Some(device) = numbered(&mount.device) {
        return Some(Ok(device));
    }
    // A file system over several devices, such as Btrfs, has numbers of its own.
    let source = std::fs::metadata(&mount.source).ok();
    let numbers = source.map(|source| {
        // The numbers of a device as the kernel packs them.
        let (packed, low) = (source.rdev(), source.rdev() & 0xFF);
        let major = (packed >> 8) & 0xFFF | (packed >> 32) & !0xFFF;
        format!("{major}:{}", low | (packed >> 12) & !0xFF)
    });
    Some(numbers.and_then(|numbers| numbered(&numbers)).ok_or(mount.source))
}

/// The devices that `device` is made on.
fn below(device: &Path) -> Vec<PathBuf> {
    let slaves = std::fs::read_dir(device.join("slaves")).into_iter().flatten().flatten();
    slaves
        .filter_map(|slave| std::fs::canonicalize(slave.path()).ok())
        .collect()
}

/// The physical disks of `device`.
fn disks(device: &Path, layers: u8) -> BTreeSet<PathBuf> {
    let below = below(device);
    match layers.checked_sub(1) {
        Some(layers) if !below.is_empty() => below.iter().flat_map(|device| disks(device, layers)).collect(),
        // A partition is a folder inside that of its disk.
        _ if device.join("partition").exists() => device.parent().map(Path::to_owned).into_iter().collect(),
        _ => [device.to_owned()].into(),
    }
}

/// Whether everything of `device` goes through a layer that encrypts.
fn is_covered(device: &Path, layers: u8) -> bool {
    let kind = std::fs::read_to_string(device.join("dm/uuid")).unwrap_or_default();
    let below = below(device);
    kind.starts_with("CRYPT-")
        || layers
            .checked_sub(1)
            .is_some_and(|layers| !below.is_empty() && below.iter().all(|device| is_covered(device, layers)))
}

/// Whether `one` and `other` are on different disks.
pub(super) fn are_apart(one: &Path, other: &Path) -> Option<bool> {
    let names = |folder| match device_of(folder)? {
        Ok(device) => Some(disks(&device, LAYERS)),
        Err(source) => Some([PathBuf::from(source)].into()),
    };
    Some(names(one)?.is_disjoint(&names(other)?))
}

/// Whether the disk of `folder` is encrypted; `None` when its file system is on no device, and may do it itself.
pub(super) fn is_encrypted(folder: &Path) -> Option<bool> {
    Some(is_covered(&device_of(folder)?.ok()?, LAYERS))
}

/// Whether the computer whose files are under `root` sleeps while it is plugged in. A desktop decides it for each
/// person, in settings that no other account reads: then nobody knows.
pub(super) fn sleeps(root: &Path) -> Option<bool> {
    let target = std::fs::read_link(root.join("etc/systemd/system/sleep.target"));
    if target.is_ok_and(|target| target == Path::new("/dev/null")) {
        return Some(false);
    }
    let read = |file: &Path| std::fs::read_to_string(file).unwrap_or_default();
    let more = std::fs::read_dir(root.join("etc/systemd/logind.conf.d"))
        .into_iter()
        .flatten()
        .flatten();
    let mut more: Vec<PathBuf> = more.map(|entry| entry.path()).collect();
    more.sort();
    let texts = std::iter::once(root.join("etc/systemd/logind.conf")).chain(more);
    let action = texts.map(|file| read(&file)).fold(None, |found, text| {
        let last = text
            .lines()
            .filter_map(|line| line.trim().strip_prefix("IdleAction="))
            .next_back();
        last.map(|action| action.trim().to_owned()).or(found)
    });
    if action.is_some_and(|action| {
        ["suspend", "hibernate", "sleep"]
            .iter()
            .any(|word| action.contains(word))
    }) {
        return Some(true);
    }
    let has_desktop = ["xsessions", "wayland-sessions"].iter().any(|sessions| {
        let sessions = std::fs::read_dir(root.join("usr/share").join(sessions));
        sessions.is_ok_and(|mut sessions| sessions.next().is_some())
    });
    (!has_desktop).then_some(false)
}

#[cfg(test)]
#[allow(clippy::expect_used, reason = "tests: a failed expectation is a failed test")]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    /// An empty folder for `test`.
    fn folder(test: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("ornis-{test}-{}", std::process::id()));
        let _absent = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("made");
        std::fs::canonicalize(folder).expect("there")
    }

    #[test]
    fn ins_5_2_the_mount_that_holds_a_folder() {
        let table = "25 1 253:0 / / rw - ext4 /dev/mapper/root rw\n\
                     30 25 8:17 / /mnt/my\\040disk rw,nosuid shared:1 - ext4 /dev/sdb1 rw\n\
                     31 25 0:50 / /mnt/server rw - nfs4 server:/backups rw\ndamaged\n";
        let source = |folder: &str| mount_of(table, Path::new(folder)).map(|mount| mount.source);
        assert_eq!(source("/var/lib").as_deref(), Some("/dev/mapper/root"));
        assert_eq!(source("/mnt/my disk/ornis").as_deref(), Some("/dev/sdb1"));
        assert_eq!(source("/mnt/server/a").as_deref(), Some("server:/backups"));
        assert_eq!(source("/mnt/serverless").as_deref(), Some("/dev/mapper/root"));
        assert_eq!(mount_of("", Path::new("/")), None);
    }

    #[test]
    fn ins_5_2_case_23_a_volume_over_an_encrypted_partition() {
        let root = folder("disks");
        let device = |name: &str, files: &[(&str, &str)], below: &[&str]| {
            let folder = root.join(name);
            std::fs::create_dir_all(folder.join("slaves")).expect("made");
            std::fs::create_dir_all(folder.join("dm")).expect("made");
            for (file, text) in files {
                std::fs::write(folder.join(file), text).expect("written");
            }
            for name in below {
                let last = Path::new(name).file_name().expect("a name");
                symlink(root.join(name), folder.join("slaves").join(last)).expect("linked");
            }
            folder
        };
        device("sda", &[], &[]);
        device("sda/sda1", &[("partition", "1")], &[]);
        device("sda/sda2", &[("partition", "2")], &[]);
        device("sdb", &[], &[]);
        device("dm-0", &[("dm/uuid", "CRYPT-LUKS2-1")], &["sda/sda2"]);
        let volume = device("dm-1", &[("dm/uuid", "LVM-1")], &["dm-0"]);
        let mixed = device("dm-2", &[("dm/uuid", "LVM-2")], &["dm-0", "sdb"]);
        assert!(is_covered(&volume, LAYERS));
        assert!(!is_covered(&mixed, LAYERS) && !is_covered(&root.join("sda/sda1"), LAYERS));
        assert_eq!(disks(&volume, LAYERS), [root.join("sda")].into());
        assert_eq!(disks(&root.join("sda/sda1"), LAYERS), [root.join("sda")].into());
        assert_eq!(disks(&mixed, LAYERS), [root.join("sda"), root.join("sdb")].into());
        std::fs::remove_dir_all(root).expect("removed");
    }

    #[test]
    fn ins_5_2_the_sleep_of_a_server_and_of_a_desktop() {
        let root = folder("sleep");
        let write = |file: &str, text: &str| {
            let file = root.join(file);
            std::fs::create_dir_all(file.parent().expect("a folder")).expect("made");
            std::fs::write(file, text).expect("written");
        };
        assert_eq!(sleeps(&root), Some(false), "a server");
        write("usr/share/wayland-sessions/a.desktop", "");
        assert_eq!(sleeps(&root), None, "each person decides");
        write(
            "etc/systemd/logind.conf",
            "#IdleAction=suspend\n[Login]\nIdleAction=ignore\n",
        );
        assert_eq!(sleeps(&root), None);
        write(
            "etc/systemd/logind.conf.d/a.conf",
            "[Login]\nIdleAction=suspend-then-hibernate\n",
        );
        assert_eq!(sleeps(&root), Some(true));
        std::fs::create_dir_all(root.join("etc/systemd/system")).expect("made");
        symlink("/dev/null", root.join("etc/systemd/system/sleep.target")).expect("linked");
        assert_eq!(sleeps(&root), Some(false), "somebody turned it off");
        std::fs::remove_dir_all(root).expect("removed");
    }

    #[test]
    fn ins_5_2_two_folders_of_one_disk_are_together() {
        let here = std::env::temp_dir();
        assert_ne!(are_apart(&here, &here), Some(true));
        assert_eq!(are_apart(&here, Path::new("/proc")), Some(true), "that is no disk");
    }
}
