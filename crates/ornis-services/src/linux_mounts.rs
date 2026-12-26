//! The mounts of Linux, as the kernel shows them, and whether the system makes one at every start (PRC-5.2, operation 8).

use crate::error::{SystemError, Unfit};
use crate::systemd::systemctl;
use rustix::fs::fstatfs;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};

/// The numbers of the file systems that keep no owner of a file: FAT32 with its earlier kinds, and exFAT.
const WITHOUT_OWNERS: [i128; 2] = [0x4D44, 0x2011_BAB0];
/// Where the service manager keeps the mounts that a program asked for, which are gone at the next start.
const TRANSIENT: &str = "/run/systemd/transient";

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

/// What the service manager says of a unit that mounts a disk.
#[derive(Debug, Default, PartialEq, Eq)]
struct MountUnit {
    /// Its file. A mount that a desktop made has none.
    fragment: String,
    /// The units that start it with them.
    starters: Vec<String>,
    /// The units that start it when somebody uses its place.
    triggers: Vec<String>,
}

impl MountUnit {
    /// The unit that `shown`, the properties that were asked for, describes.
    fn read(shown: &str) -> Self {
        let mut unit = Self::default();
        for (key, value) in shown.lines().filter_map(|line| line.split_once('=')) {
            let names = || value.split_whitespace().map(str::to_owned);
            match key {
                "FragmentPath" => value.trim().clone_into(&mut unit.fragment),
                "RequiredBy" | "WantedBy" => unit.starters.extend(names()),
                "TriggeredBy" => unit.triggers.extend(names()),
                _ => {}
            }
        }
        unit
    }

    /// Ask for the unit `name`, or for that of the place `name`.
    fn of(name: &str) -> Result<Self, SystemError> {
        let asked = "--property=FragmentPath,RequiredBy,WantedBy,TriggeredBy";
        systemctl(&["show", asked, "--", name]).map(|shown| Self::read(&shown))
    }

    /// Whether the start of the computer starts it: a target of the configuration asks for it. A disk of `fstab` with
    /// `noauto` has a unit too, which nothing starts.
    fn is_started_by_the_system(&self) -> bool {
        let is_of_the_configuration = !self.fragment.is_empty() && !Path::new(&self.fragment).starts_with(TRANSIENT);
        is_of_the_configuration && self.starters.iter().any(|unit| unit.ends_with(".target"))
    }
}

/// Whether the system itself mounts the disk of `folder`, a path that the kernel gave, at every start, or when its place is
/// used.
fn is_mounted_at_start(folder: &Path) -> Result<bool, SystemError> {
    let table = std::fs::read_to_string("/proc/self/mountinfo")?;
    let unknown = || SystemError::from(std::io::Error::from(std::io::ErrorKind::NotFound));
    let place = mount_of(&table, folder).ok_or_else(unknown)?.place;
    if place == Path::new("/") {
        // Without it there is no start.
        return Ok(true);
    }
    let unit = MountUnit::of(place.to_str().ok_or_else(unknown)?)?;
    if unit.is_started_by_the_system() {
        return Ok(true);
    }
    for trigger in unit.triggers.iter().filter(|trigger| trigger.ends_with(".automount")) {
        if MountUnit::of(trigger)?.is_started_by_the_system() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Refuse the disk of the open `folder`, whose path is `path`, when it does not serve.
pub(crate) fn check_disk(folder: &OwnedFd, path: &Path) -> Result<(), SystemError> {
    let kind = fstatfs(folder).map_err(std::io::Error::from)?.f_type;
    if WITHOUT_OWNERS.contains(&i128::from(kind)) {
        return Err(SystemError::Unfit(Unfit::NoOwners));
    }
    if is_mounted_at_start(path)? {
        Ok(())
    } else {
        Err(SystemError::Unfit(Unfit::NotMountedAtStart))
    }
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

    #[test]
    fn prc_5_2_case_22m_only_a_mount_that_the_system_starts_by_itself_is_there_at_every_start() {
        let of = |fragment: &str, starters: &str| {
            let shown = format!("FragmentPath={fragment}\nRequiredBy={starters}\nWantedBy=\nTriggeredBy=\n");
            MountUnit::read(&shown).is_started_by_the_system()
        };
        let generated = "/run/systemd/generator/mnt-disk.mount";
        assert!(of(generated, "local-fs.target"));
        assert!(of(
            "/etc/systemd/system/mnt-disk.mount",
            "umount.service multi-user.target"
        ));
        // `noauto` in `fstab`; one that only another service starts; the program of a desktop.
        assert!(!of(generated, ""));
        assert!(!of(generated, "other.service"));
        assert!(!of("", ""));
        assert!(!of("/run/systemd/transient/mnt-disk.mount", "local-fs.target"));
        let shown =
            "TriggeredBy=mnt-disk.automount\nWantedBy=a.target b.target\nRequiredBy=c.target\nFragmentPath=/x\n";
        let unit = MountUnit::read(shown);
        assert_eq!(unit.triggers, ["mnt-disk.automount"]);
        assert_eq!(unit.starters, ["a.target", "b.target", "c.target"]);
    }
}
