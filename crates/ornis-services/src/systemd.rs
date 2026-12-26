//! systemd, the service manager of Linux, and the accounts of its services (PRC-2.1, PRC-5.4).

use crate::error::SystemError;
use crate::linux_files::{replace_file, run};
use crate::linux_mounts::mount_of;
use crate::manager::{Phase, ServiceManager, Status};
use crate::unit::unit;
use ornis_module::{Hosted, Layout, Owner, Role, Service, ServiceName};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const SYSTEMCTL: &str = "/usr/bin/systemctl";
const SYSUSERS: &str = "/usr/bin/systemd-sysusers";
/// Where the units of the installation are.
const UNITS: &str = "/etc/systemd/system";
/// The accounts of the installation, for systemd-sysusers.
const ACCOUNTS: &str = "/etc/sysusers.d/ornis.conf";
/// The greatest identifier of an account of a service, not of a person.
pub(crate) const LAST_SERVICE_ACCOUNT: u32 = 999;

/// The service manager of this computer.
#[derive(Clone, Debug)]
pub struct Systemd {
    layout: Layout,
}

/// Run `systemctl` with `arguments`.
pub(crate) fn systemctl(arguments: &[&str]) -> Result<String, SystemError> {
    run(SYSTEMCTL, "systemctl", arguments)
}

/// The accounts and the groups of `services`: every service but those of the system has the account of its
/// owner.
pub(crate) fn names(services: &[Service]) -> (BTreeSet<String>, BTreeSet<String>) {
    let own = services.iter().filter(|service| !service.role.is_of_the_system());
    let accounts: BTreeSet<String> = own.map(|service| service.owner.service().to_string()).collect();
    let groups = services.iter().flat_map(|service| service.groups.iter().cloned());
    let groups = groups.filter(|group| !accounts.contains(group)).collect();
    (accounts, groups)
}

/// The identifiers of the user and the group `name`, which is an account of a service.
pub fn account(name: &str) -> Result<(u32, u32), SystemError> {
    let users = std::fs::read_to_string("/etc/passwd")?;
    let found = users.lines().find_map(|line| {
        let mut fields = line.split(':');
        (fields.next()? == name).then_some(())?;
        let mut number = |skip: usize| fields.nth(skip)?.parse::<u32>().ok();
        Some((number(1)?, number(0)?))
    });
    found
        .filter(|(user, _)| (1..=LAST_SERVICE_ACCOUNT).contains(user))
        .ok_or_else(|| SystemError::Account(name.to_owned()))
}

/// The identifier of the group `name`.
pub(crate) fn group(name: &str) -> Result<u32, SystemError> {
    let groups = std::fs::read_to_string("/etc/group")?;
    let found = groups.lines().find_map(|line| {
        let mut fields = line.split(':');
        (fields.next()? == name).then(|| fields.nth(1)?.parse().ok()).flatten()
    });
    found.ok_or_else(|| SystemError::Account(name.to_owned()))
}

fn file(name: &ServiceName) -> String {
    format!("{name}.service")
}

/// The folder of what is added to the unit of `ornis`.
fn additions() -> PathBuf {
    Path::new(UNITS).join("ornis.service.d")
}

impl Systemd {
    /// The manager of this computer, for the folders `layout`.
    pub const fn new(layout: Layout) -> Self {
        Self { layout }
    }

    fn make_accounts(services: &[Service]) -> Result<(), SystemError> {
        let (accounts, groups) = names(services);
        let users = accounts.iter().map(|name| format!("u {name} - \"{name}\" / -\n"));
        let groups = groups.iter().map(|name| format!("g {name} - -\n"));
        let text: String = users.chain(groups).collect();
        std::fs::create_dir_all(Path::new(ACCOUNTS).with_file_name(""))?;
        replace_file(Path::new(ACCOUNTS), text.as_bytes(), 0o644)?;
        run(SYSUSERS, "systemd-sysusers", &[ACCOUNTS])?;
        // An account of a person with that name would own the files of the service.
        accounts.iter().try_for_each(|name| account(name).map(drop))
    }

    fn remove_accounts(services: &[Service]) -> Result<(), SystemError> {
        let (accounts, groups) = names(services);
        let known = std::fs::read_to_string("/etc/passwd")?;
        let has = |text: &str, name: &str| text.lines().any(|line| line.split(':').next() == Some(name));
        for name in accounts.iter().filter(|name| has(&known, name)) {
            // Never an account that is not of a service, whatever its name.
            account(name)?;
            run("/usr/sbin/userdel", "userdel", &[name])?;
        }
        let known = std::fs::read_to_string("/etc/group")?;
        for name in groups.iter().chain(&accounts).filter(|name| has(&known, name)) {
            run("/usr/sbin/groupdel", "groupdel", &[name])?;
        }
        remove_file(Path::new(ACCOUNTS))
    }
}

/// Delete a file; one that does not exist is no error.
fn remove_file(path: &Path) -> Result<(), SystemError> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

/// The file that says that the updater has settled, in the folder that systemd makes for it: it goes with
/// the updater, and with the power.
fn settled(layout: &Layout) -> PathBuf {
    layout.call().with_file_name("settled")
}

/// Whether the updater has settled since the computer started.
pub fn updater_has_settled() -> bool {
    settled(&Layout::linux(Path::new("/"))).exists()
}

/// Whether an account or a group of `services` is of a person.
fn refuse_people(services: &[Service]) -> Result<(), SystemError> {
    let (accounts, groups) = names(services);
    for (file, names) in [
        ("/etc/passwd", accounts.iter().collect::<Vec<_>>()),
        ("/etc/group", accounts.iter().chain(&groups).collect()),
    ] {
        let known = std::fs::read_to_string(file)?;
        for line in known.lines() {
            let mut fields = line.split(':');
            let name = fields.next().unwrap_or_default();
            // The identifier is the third field of both files.
            let number = fields.nth(1).and_then(|number| number.parse::<u32>().ok());
            let is_of_a_service = number.is_some_and(|number| (1..=LAST_SERVICE_ACCOUNT).contains(&number));
            if names.iter().any(|known| *known == name) && !is_of_a_service {
                return Err(SystemError::Account(name.to_owned()));
            }
        }
    }
    Ok(())
}

/// The unit that takes the place of that of the updater `name` while its programs are deleted: after a
/// power cut it deletes them and itself with tools of the system, because its own program may be gone.
fn last_unit(name: &str, programs: &str) -> String {
    let unit = Path::new(UNITS).join(name);
    let unit = unit.display();
    format!(
        "[Unit]\nDescription={name}\n\n[Service]\nType=oneshot\nExecStart=/usr/bin/rm -rf -- {programs}\n\
         ExecStart=/usr/bin/systemctl disable {name}\nExecStart=/usr/bin/rm -f -- {unit}\n\n\
         [Install]\nWantedBy=multi-user.target\n"
    )
}

impl ServiceManager for Systemd {
    fn check(&self, services: &[Service]) -> Result<(), SystemError> {
        refuse_people(services)
    }

    fn retire(&self, services: &[Service], programs: &Path) -> Result<(), SystemError> {
        for service in services {
            let unit = Path::new(UNITS).join(file(&service.name));
            // Not there when nothing of the updater was ever installed.
            if unit.exists() {
                let text = last_unit(&file(&service.name), &programs.display().to_string());
                replace_file(&unit, text.as_bytes(), 0o644)?;
            }
        }
        systemctl(&["daemon-reload"]).map(drop)
    }

    fn say_settled(&self, is_settled: bool) -> Result<(), SystemError> {
        let file = settled(&self.layout);
        if is_settled {
            replace_file(&file, b"", 0o644)
        } else {
            remove_file(&file)
        }
    }

    fn install(&self, services: &[Service]) -> Result<(), SystemError> {
        Self::make_accounts(services)?;
        let host = self.layout.program(Owner::Ornis, "ornis-service-host");
        for service in services {
            let text = unit(service, &host, &self.layout);
            replace_file(&Path::new(UNITS).join(file(&service.name)), text.as_bytes(), 0o644)?;
        }
        systemctl(&["daemon-reload"])?;
        let at_boot = services.iter().filter(|service| service.role != Role::Command);
        let at_boot: Vec<String> = at_boot.map(|service| file(&service.name)).collect();
        let mut arguments = vec!["enable"];
        arguments.extend(at_boot.iter().map(String::as_str));
        systemctl(&arguments).map(drop)
    }

    fn remove(&self, services: &[Service]) -> Result<(), SystemError> {
        let is_there = |service: &&Service| Path::new(UNITS).join(file(&service.name)).exists();
        // The opposite order of the start (PRC-2.4).
        for service in services.iter().rev().filter(is_there) {
            let name = file(&service.name);
            // The updater removes itself while it runs: it is not stopped here.
            if service.role != Role::Updater {
                systemctl(&["stop", &name])?;
            }
            systemctl(&["disable", &name])?;
            remove_file(&Path::new(UNITS).join(&name))?;
        }
        match std::fs::remove_dir_all(additions()) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
        systemctl(&["daemon-reload"])?;
        Self::remove_accounts(services)
    }

    fn start(&self, name: &ServiceName) -> Result<(), SystemError> {
        // A person who asks for it starts it again, whatever failed before.
        let _none_failed = systemctl(&["reset-failed", &file(name)]);
        systemctl(&["start", "--no-block", &file(name)]).map(drop)
    }

    fn run(&self, name: &ServiceName) -> Result<(), SystemError> {
        // The unit of a command counts as started once it has ended, and has its limit of time.
        let _none_failed = systemctl(&["reset-failed", &file(name)]);
        systemctl(&["start", &file(name)]).map(drop)
    }

    fn reload(&self, name: &ServiceName) -> Result<(), SystemError> {
        // Only to its host, which passes it on: the default of a program that does not know the signal is to end.
        systemctl(&["kill", "--kill-who=main", "--signal=HUP", &file(name)]).map(drop)
    }

    fn stop(&self, name: &ServiceName) -> Result<(), SystemError> {
        systemctl(&["stop", &file(name)]).map(drop)
    }

    fn status(&self, name: &ServiceName) -> Result<Status, SystemError> {
        let properties = "--property=LoadState,ActiveState,ExecMainCode,ExecMainStatus,Job";
        status_of(&systemctl(&["show", properties, &file(name)])?)
    }

    fn memory(&self, service: &Hosted) -> Option<u64> {
        let shown = systemctl(&["show", "--property=MemoryCurrent", "--value", &file(&service.service)]);
        // `[not set]` for one that does not run.
        shown.ok()?.trim().parse().ok()
    }

    fn allow_folder(&self, usage: &str, folder: &Path) -> Result<(), SystemError> {
        let text = folder
            .to_str()
            .ok_or(std::io::Error::from(std::io::ErrorKind::InvalidInput))?;
        std::fs::create_dir_all(additions())?;
        let file = additions().join(format!("{usage}.conf"));
        let table = std::fs::read_to_string("/proc/self/mountinfo")?;
        let place = mount_of(&table, folder).and_then(|mount| place_of_a_disk(&mount.place));
        replace_file(&file, allowed_folder(text, place.as_deref()).as_bytes(), 0o644)?;
        systemctl(&["daemon-reload"]).map(drop)
    }
}

/// The folders that the unit of `ornis` does not see as they are: a new mount in one of them never comes to it.
const HIDDEN: [&str; 3] = ["/home", "/root", "/run/user"];

/// The place `mounted`, when it is that of a disk of its own that the unit can name.
fn place_of_a_disk(mounted: &Path) -> Option<String> {
    let is_hidden = HIDDEN.iter().any(|hidden| mounted.starts_with(hidden));
    let place = mounted.to_str().filter(|place| *place != "/" && !is_hidden);
    place.map(str::to_owned)
}

/// What lets `ornis` write in the folder that a person chose, beside its unit. On a disk that is mounted at `place`, the
/// unit names that place, and makes no mount of its own there: the one of the system then goes and comes back in the unit
/// too, and the rights of the folder go on being the limit. Any other folder is bound, so that it is seen even where its
/// home is hidden. In a pair of paths, `:` stands between both.
fn allowed_folder(folder: &str, place: Option<&str>) -> String {
    if let Some(place) = place {
        return format!("[Service]\nReadWritePaths={}\n", quoted(place));
    }
    let word = quoted(folder);
    let pair = word.replace(':', "\\:");
    format!("[Service]\nBindPaths={pair}\nReadWritePaths={word}\n")
}

/// `path` as one word of a unit, after the sign that lets it be absent: the quotes, the backslashes
/// and the `%` of a name that a person chose mean nothing.
fn quoted(path: &str) -> String {
    let mut word = String::from("\"-");
    for letter in path.chars() {
        match letter {
            '%' => word.push_str("%%"),
            '"' | '\\' => word.extend(['\\', letter]),
            // A line end would begin another setting.
            '\n' => word.push_str("\\n"),
            other => word.push(other),
        }
    }
    word + "\""
}

/// What the answer of `systemctl show` says.
fn status_of(properties: &str) -> Result<Status, SystemError> {
    let value = |name: &str| {
        let lines = properties.lines();
        let mut values = lines.filter_map(|line| line.split_once('='));
        values.find_map(|(key, value)| (key == name).then_some(value))
    };
    if value("LoadState") != Some("loaded") {
        return Err(SystemError::Unknown);
    }
    // The number of what the manager has still to do with it: a start that was asked and did not begin yet.
    let waits = value("Job").is_some_and(|job| !job.is_empty() && job != "0");
    let phase = match value("ActiveState") {
        Some("inactive" | "failed") if waits => Phase::Starting,
        // One that waits to start again is this one too.
        Some("activating") => Phase::Starting,
        Some("failed") => Phase::Failed,
        Some("inactive") => Phase::Stopped,
        // `active`, `reloading`, `deactivating`, and any other that does not say that it has ended.
        _ => Phase::Running,
    };
    // 1 is `CLD_EXITED`: it ended by itself, not by a signal.
    let ended = value("ExecMainCode") == Some("1");
    let exit = value("ExecMainStatus").filter(|_| ended);
    Ok(Status {
        phase,
        exit: exit.and_then(|status| status.parse().ok()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prc_2_6_and_dlv_6_11_case_15s_what_systemd_says_of_a_service() {
        let status = |active: &str, code: u8, status: u8| {
            status_of(&format!(
                "LoadState=loaded\nExecMainStatus={status}\nExecMainCode={code}\nActiveState={active}\n"
            ))
        };
        for (active, code, number, phase, exit) in [
            ("active", 0, 0, Phase::Running, None),
            // It still closes, and may be writing.
            ("deactivating", 0, 0, Phase::Running, None),
            ("deactivating", 1, 0, Phase::Running, Some(0)),
            ("activating", 1, 2, Phase::Starting, Some(2)),
            ("failed", 1, 2, Phase::Failed, Some(2)),
            // Ended by a signal: 9 is no code of the program.
            ("failed", 2, 9, Phase::Failed, None),
            ("inactive", 1, 0, Phase::Stopped, Some(0)),
        ] {
            assert_eq!(status(active, code, number), Ok(Status { phase, exit }), "{active}");
        }
        // Asked, and not begun: what it says of its last end is of before.
        let asked = status_of("LoadState=loaded\nActiveState=inactive\nExecMainCode=1\nExecMainStatus=0\nJob=812\n");
        assert_eq!(asked.map(|status| status.phase), Ok(Phase::Starting));
        let none = status_of("LoadState=loaded\nActiveState=inactive\nExecMainCode=1\nExecMainStatus=0\nJob=\n");
        assert_eq!(none.map(|status| status.phase), Ok(Phase::Stopped));
        assert_eq!(
            status_of("LoadState=not-found\nActiveState=inactive\n"),
            Err(SystemError::Unknown)
        );
    }

    #[test]
    fn prc_5_2_the_name_of_a_folder_means_nothing_to_the_unit() {
        let folder = "/mnt/a b/%h:\"$x\\\nUser=root";
        let expected = r#"[Service]
BindPaths="-/mnt/a b/%%h\:\"$x\\\nUser=root"
ReadWritePaths="-/mnt/a b/%%h:\"$x\\\nUser=root"
"#;
        assert_eq!(allowed_folder(folder, None), expected);
    }

    #[test]
    fn prc_5_2_on_a_disk_of_its_own_the_unit_names_where_it_is_mounted() {
        let place = |mounted: &str| place_of_a_disk(Path::new(mounted));
        assert_eq!(place("/mnt/a b").as_deref(), Some("/mnt/a b"));
        for other in ["/", "/home", "/home/ana/disk", "/run/user/1000/disk"] {
            assert_eq!(place(other), None, "{other}");
        }
        assert_eq!(
            allowed_folder("/mnt/a b/ornis-backups", place("/mnt/a b").as_deref()),
            "[Service]\nReadWritePaths=\"-/mnt/a b\"\n"
        );
    }

    #[test]
    fn prc_5_4_an_account_of_a_person_or_of_the_system_is_never_that_of_a_service() {
        assert_eq!(account("root"), Err(SystemError::Account("root".into())));
        assert_eq!(account("nobody"), Err(SystemError::Account("nobody".into())));
        assert!(account("daemon").is_ok_and(|(user, group)| user > 0 && group > 0));
        assert_eq!(group("root"), Ok(0));
    }
}
