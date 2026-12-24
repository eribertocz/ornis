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

/// What `ss` says of the listeners on `port`.
fn asked(port: u16) -> Option<String> {
    let tool = SS.into_iter().find(|tool| Path::new(tool).exists())?;
    let mut command = Command::new(tool);
    command
        .args(["-H", "-l", "-t", "-n", "--cgroup", &format!("sport = :{port}")])
        .env_clear()
        .env("LC_ALL", "C");
    let output = command.stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    output.status.success().then_some(text)
}

/// The names of what has one of the sockets `numbers`, which listen on `port`: the service first.
fn names_of(port: u16, numbers: &[u64]) -> (Option<String>, Option<String>) {
    if let Some(process) = numbers.iter().find_map(|number| process_of(*number)) {
        let groups = std::fs::read_to_string(process.join("cgroup")).unwrap_or_default();
        let service = groups.lines().find_map(|line| service_of(line.rsplit(':').next()?));
        let program = std::fs::read_link(process.join("exe")).ok();
        let program = program.and_then(|path| Some(path.file_name()?.to_string_lossy().into_owned()));
        return (service.map(str::to_owned), program);
    }
    let groups = asked(port).unwrap_or_default();
    let group = groups.lines().find_map(group_of);
    (group.as_deref().and_then(service_of).map(str::to_owned), None)
}

impl Ports for LinuxPorts {
    fn holder(&self, port: u16) -> Result<Option<Holder>, PortsError> {
        // Under `self`, because the unit of `ornis` sees nothing else of `/proc`.
        let mut numbers = listeners(&std::fs::read_to_string("/proc/self/net/tcp")?, port);
        // Without IPv6 there is no second table.
        let second = std::fs::read_to_string("/proc/self/net/tcp6").unwrap_or_default();
        numbers.extend(listeners(&second, port));
        if numbers.is_empty() {
            return Ok(None);
        }
        let (service, program) = names_of(port, &numbers);
        // A session of a person is no service that says which program it is.
        let service = service.filter(|name| !name.starts_with("user@"));
        Ok(Some(Holder {
            is_own: service.as_ref().is_some_and(|name| self.own.contains(name)),
            name: service.or(program).as_deref().and_then(shown),
        }))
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
}
