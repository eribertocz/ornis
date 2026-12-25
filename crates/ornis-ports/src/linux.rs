//! The ports of Linux. The table of the kernel says who listens to every account; which program it is, only
//! the system may see in the files of the process, and any account in the control group of the socket.

use crate::holder::{Holder, Ports, PortsError, shown};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The state of a socket that listens, in the table of the kernel.
const LISTENS: &str = "0A";
/// The tool that shows the control group of a socket.
const SS: [&str; 3] = ["/usr/bin/ss", "/usr/sbin/ss", "/bin/ss"];
/// Where the control groups are.
const GROUPS: &str = "/sys/fs/cgroup";

/// The ports of this computer.
#[derive(Clone, Debug)]
pub struct LinuxPorts {
    /// The names of the services of the installation.
    own: Vec<String>,
}

impl LinuxPorts {
    /// The ports of this computer, where `own` are the services of the installation.
    pub const fn new(own: Vec<String>) -> Self {
        Self { own }
    }
}

/// The numbers of the sockets of `table`, the text of `/proc/self/net/tcp`, that listen on `port`.
fn listeners(table: &str, port: u16) -> Vec<u64> {
    let of_line = |line: &str| {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let (_, listens_on) = fields.get(1)?.rsplit_once(':')?;
        let is_it = u16::from_str_radix(listens_on, 16).ok()? == port && *fields.get(3)? == LISTENS;
        is_it.then(|| fields.get(9)?.parse().ok()).flatten()
    };
    table.lines().skip(1).filter_map(of_line).collect()
}

/// The numbers of the sockets of this computer that listen on `port` now.
fn sockets(port: u16) -> std::io::Result<Vec<u64>> {
    // Under `self`, because the unit of `ornis` sees nothing else of `/proc`.
    let mut numbers = listeners(&std::fs::read_to_string("/proc/self/net/tcp")?, port);
    // Without IPv6 there is no second table.
    let second = std::fs::read_to_string("/proc/self/net/tcp6").unwrap_or_default();
    numbers.extend(listeners(&second, port));
    Ok(numbers)
}

/// The process that has the socket `number`, among those whose files this account may see.
fn process_of(number: u64) -> Option<PathBuf> {
    let wanted = PathBuf::from(format!("socket:[{number}]"));
    let processes = std::fs::read_dir("/proc").ok()?.flatten().map(|entry| entry.path());
    let is_number = |path: &PathBuf| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        name.bytes().all(|byte| byte.is_ascii_digit())
    };
    let has_it = |process: &PathBuf| {
        let files = std::fs::read_dir(process.join("fd")).into_iter().flatten().flatten();
        files
            .filter_map(|file| std::fs::read_link(file.path()).ok())
            .any(|file| file == wanted)
    };
    processes.filter(is_number).find(has_it)
}

/// The service of the control group `path`, such as `/system.slice/nginx.service`.
fn service_of(path: &str) -> Option<&str> {
    let parts = path.trim().rsplit('/');
    parts.filter_map(|part| part.strip_suffix(".service")).next()
}

/// The control group that `written`, a line of `ss --cgroup`, names: its path, or its number when the tool
/// may not know the path.
fn group_of(written: &str) -> Option<String> {
    let group = written
        .split_whitespace()
        .find_map(|word| word.strip_prefix("cgroup:"))?;
    let Some(number) = group.strip_prefix("unreachable:") else {
        return Some(group.to_owned());
    };
    let number = u64::from_str_radix(number.trim_start_matches("0x"), 16).ok()?;
    // The number of a control group is that of its folder, which everybody may see.
    find_group(Path::new(GROUPS), number, 8).map(|path| path.display().to_string())
}

/// The folder with the number `number` at most `depth` folders below `folder`.
fn find_group(folder: &Path, number: u64, depth: u8) -> Option<PathBuf> {
    if folder.metadata().ok()?.ino() == number {
        return Some(folder.to_owned());
    }
    let inside = std::fs::read_dir(folder).ok()?.flatten();
    let folders = inside.filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()));
    let next = depth.checked_sub(1)?;
    folders
        .map(|entry| entry.path())
        .find_map(|path| find_group(&path, number, next))
}

/// What `ss` says of the listeners on `port`, one line for each.
fn asked(port: u16) -> Option<String> {
    let tool = SS.into_iter().find(|tool| Path::new(tool).exists())?;
    let mut command = Command::new(tool);
    command
        .args(["-H", "-l", "-t", "-n", "-e", "--cgroup", &format!("sport = :{port}")])
        .env_clear()
        .env("LC_ALL", "C");
    let output = command.stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    output.status.success().then_some(text)
}

/// The line of `asked` about the socket `number`.
fn line_of(asked: &str, number: u64) -> Option<&str> {
    let socket = format!("ino:{number}");
    asked
        .lines()
        .find(|line| line.split_whitespace().any(|word| word == socket))
}

/// The control groups of the socket `number`, which listens on `port`, and its program when this account sees it.
fn found(port: u16, number: u64) -> (Vec<String>, Option<String>) {
    if let Some(process) = process_of(number) {
        let groups = std::fs::read_to_string(process.join("cgroup")).unwrap_or_default();
        let paths = groups.lines().filter_map(|line| line.splitn(3, ':').nth(2));
        let program = std::fs::read_link(process.join("exe")).ok();
        let program = program.and_then(|path| Some(path.file_name()?.to_string_lossy().into_owned()));
        return (paths.map(str::to_owned).collect(), program);
    }
    let asked = asked(port).unwrap_or_default();
    let group = line_of(&asked, number).and_then(group_of);
    (group.into_iter().collect(), None)
}

/// The path of the control group `group` without the folder where the kernel shows them.
fn path_of(group: &str) -> &str {
    group.strip_prefix(GROUPS).unwrap_or(group).trim()
}

/// Whether `groups` are those of one of the services `own` of the system. A person may give a service of their own
/// session the same name, and that one is in another place.
fn is_own(groups: &[String], own: &[String]) -> bool {
    let of_system = |name: &String| format!("/system.slice/{name}.service");
    let is_it = |group: &String| own.iter().any(|name| path_of(group) == of_system(name));
    groups.iter().any(is_it) && !groups.iter().any(|group| path_of(group).starts_with("/user.slice"))
}

impl Ports for LinuxPorts {
    /// Of several listeners on one port, each on another address, one that is not of the installation is told
    /// (INS-5.6).
    fn holder(&self, port: u16) -> Result<Option<Holder>, PortsError> {
        let numbers = sockets(port)?;
        let holder = |number: u64| {
            let (groups, program) = found(port, number);
            // A session of a person is no service that says which program it is.
            let service = groups.iter().find_map(|group| service_of(group));
            let service = service.filter(|name| !name.starts_with("user@")).map(str::to_owned);
            Holder {
                is_own: is_own(&groups, &self.own),
                name: service.or(program).as_deref().and_then(shown),
            }
        };
        let mut holders: Vec<(u64, Holder)> = numbers.into_iter().map(|number| (number, holder(number))).collect();
        if holders.iter().any(|(_, holder)| holder.name.is_none()) {
            // A socket that was closed meanwhile has no program any more, and holds nothing.
            let still = sockets(port)?;
            holders.retain(|(number, _)| still.contains(number));
        }
        let mut holders: Vec<Holder> = holders.into_iter().map(|(_, holder)| holder).collect();
        holders.sort_by_key(|holder| holder.is_own);
        Ok(holders.into_iter().next())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str =
        "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode
   0: 00000000:01BB 00000000:0000 0A 00000000:00000000 00:00000000 00000000     0        0 4711 1 0 100 0 0 10 0
   1: 0100007F:01BB 0100007F:9C40 01 00000000:00000000 00:00000000 00000000     0        0 4712 1 0 100 0 0 10 0
   2: 0200007F:1F90 00000000:0000 0A 00000000:00000000 00:00000000 00000000     0        0 4713 1 0 100 0 0 10 0
   3: damaged
";

    #[test]
    fn ins_5_1_only_what_listens_on_the_port_holds_it() {
        assert_eq!(listeners(TABLE, 443), [4711]);
        assert_eq!(listeners(TABLE, 8080), [4713]);
        assert!(listeners(TABLE, 80).is_empty() && listeners("", 443).is_empty());
    }

    #[test]
    fn ins_5_6_the_service_of_a_control_group() {
        let line = "LISTEN 0 511 0.0.0.0:443 0.0.0.0:* cgroup:/system.slice/nginx.service";
        assert_eq!(group_of(line).as_deref().and_then(service_of), Some("nginx"));
        assert_eq!(service_of("/user.slice/user-1000.slice/session-1.scope"), None);
        assert_eq!(service_of("/a.slice/one.service/two.service"), Some("two"));
        assert_eq!(group_of("LISTEN 0 1 *:1 *:* cgroup:unreachable:zz"), None);
        assert_eq!(group_of("LISTEN 0 1 *:1 *:*"), None);
        let own = Path::new(GROUPS).metadata().map(|found| found.ino());
        let found = own
            .ok()
            .and_then(|number| group_of(&format!("cgroup:unreachable:{number:x}")));
        assert!(found.is_none_or(|path| path == GROUPS));
    }

    #[test]
    fn ins_5_6_a_service_of_a_person_with_the_name_of_one_of_ornis_is_not_own() {
        let own = ["ornis".to_owned(), "ornis-accipiter".to_owned()];
        let is = |group: &str| is_own(&[group.to_owned()], &own);
        assert!(is("/system.slice/ornis-accipiter.service"));
        assert!(is("/sys/fs/cgroup/system.slice/ornis.service"));
        for other in [
            "/user.slice/user-1000.slice/user@1000.service/app.slice/ornis-accipiter.service",
            "/user.slice/user-1000.slice/user@1000.service/system.slice/ornis.service",
            "/system.slice/ornis-accipiter.service/system.slice/x.service",
            "/system.slice/ornis-other.service",
            "/system.slice/x-ornis.service",
            "/ornis.service",
            "",
        ] {
            assert!(!is(other), "{other}");
        }
    }

    #[test]
    fn ins_5_6_each_listener_has_its_own_line() {
        let asked = "LISTEN 0 128 127.0.0.2:443 0.0.0.0:* ino:47 sk:1 cgroup:/system.slice/a.service <->\n\
                     LISTEN 0 128 0.0.0.0:443 0.0.0.0:* ino:471 sk:2 cgroup:/system.slice/b.service <->\n";
        let group = |number| line_of(asked, number).and_then(group_of);
        assert_eq!(group(471).as_deref(), Some("/system.slice/b.service"));
        assert_eq!(group(47).as_deref(), Some("/system.slice/a.service"));
        assert_eq!(group(4), None);
    }
}
