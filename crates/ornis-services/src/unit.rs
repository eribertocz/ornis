//! The units of systemd (PRC-2.1, PRC-5.4, PRC-6.1, PRC-6.2, PRC-7.3), as text.

use ornis_findings::Module;
use ornis_module::{Layout, Owner, Role, Service, ServiceName};
use std::path::Path;

/// What every unit has: no right that no service needs (PRC-5.4).
const CLOSED: &str = "\
NoNewPrivileges=yes
PrivateTmp=yes
PrivateDevices=yes
ProtectClock=yes
ProtectControlGroups=yes
ProtectHostname=yes
ProtectKernelLogs=yes
ProtectKernelModules=yes
ProtectKernelTunables=yes
RestrictNamespaces=yes
RestrictRealtime=yes
RestrictSUIDSGID=yes
LockPersonality=yes
RemoveIPC=yes
KeyringMode=private
SystemCallArchitectures=native
SystemCallErrorNumber=EPERM
";

/// What a unit without the rights of the system has too.
const UNPRIVILEGED: &str = "\
ProtectSystem=strict
ProtectProc=invisible
ProcSubset=pid
SystemCallFilter=@system-service
SystemCallFilter=~@privileged @resources
";

/// What the unit of the page of a pause has too. Anybody of the network reaches it, so it sees nothing of the installation but
/// the files that are opened one by one, and writes nothing (NET-4.7). Its memory holds the key of Ceyx: it never reaches
/// the disk.
const PAGE: &str = "\
TemporaryFileSystem=/etc/ornis:ro /var/lib/ornis:ro /var/log/ornis:ro
SocketBindDeny=any
SocketBindAllow=ipv4:tcp:443
MemoryDenyWriteExecute=yes
LimitCORE=0
RestrictAddressFamilies=AF_INET
ProtectHome=yes
";

/// The one capability of a service with a port that Linux keeps for the system.
const LOW_PORT: &str = "CAP_NET_BIND_SERVICE";

/// What the updater has: the rights to make accounts and folders, to give them their owner and to change the
/// firewall, and no connection (ARC-1.2): it sees the network of the computer, whose rules it writes, but
/// can make no socket of the internet. It writes where a person chooses to keep the
/// backups, so only the programs of the system are closed to it: the units and the accounts are in
/// `/etc`, which `full` closes even when it is named as one to write.
const PRIVILEGED: &str = "\
CapabilityBoundingSet=CAP_CHOWN CAP_DAC_OVERRIDE CAP_FOWNER CAP_FSETID CAP_NET_ADMIN
ProtectSystem=yes
ReadWritePaths=-/usr/local/share/ca-certificates
ProtectProc=invisible
RestrictAddressFamilies=AF_UNIX AF_NETLINK
IPAddressDeny=any
MemoryDenyWriteExecute=yes
SystemCallFilter=@system-service
SystemCallFilter=~@resources
RuntimeDirectory=ornis-updater
RuntimeDirectoryMode=0755
";

/// What the backup helper has: the rights to read every folder and to give the copies their owner, and no network
/// (ARC-1.2). Its memory holds keys, so it never reaches the disk; it has nothing to finish, so the signal of a stop
/// ends it. The largest manifest
/// (BKP-2.10) takes less than that memory.
const READER: &str = "\
CapabilityBoundingSet=CAP_CHOWN CAP_DAC_OVERRIDE CAP_DAC_READ_SEARCH CAP_FOWNER CAP_FSETID
ProtectSystem=strict
ProtectHome=yes
ProtectProc=invisible
PrivateNetwork=yes
RestrictAddressFamilies=AF_UNIX
IPAddressDeny=any
MemoryDenyWriteExecute=yes
LimitCORE=0
MemoryMax=512M
MemorySwapMax=0
SuccessExitStatus=143
SystemCallFilter=@system-service
SystemCallFilter=~@resources
RuntimeDirectory=ornis-backup-helper
RuntimeDirectoryMode=0755
";

/// How many files the backup helper may have open: a path of 4 096 bytes has at most 2 048 folders, each held open while
/// what is in it is read.
pub const HELPER_OPEN_FILES: u32 = 4096;

/// What the issuing helper has too: the folder of its calls, and no way for the memory that holds a key to reach the
/// disk (NET-2.9). Its one connection is to the DNS server of the customer (ARC-1.2), which nobody knows when the unit
/// is written, so the list of its own door closes every other (CFG-3.4). It accepts none, and has nothing to finish, so
/// the signal of a stop ends it.
const ISSUING: &str = "\
RestrictAddressFamilies=AF_UNIX AF_INET AF_INET6 AF_NETLINK
SocketBindDeny=any
ProtectHome=yes
MemoryDenyWriteExecute=yes
LimitCORE=0
MemorySwapMax=0
SuccessExitStatus=143
RuntimeDirectory=ornis-issuing-helper
RuntimeDirectoryMode=0750
";

/// What gives the sockets of the issuing helper its own group, after [`UNPRIVILEGED`] took the call away. Without the
/// capability, that is all that the call can do.
const OWN_SOCKETS: &str = "SystemCallFilter=@chown\n";

/// How a unit that starts with the computer is started again after a failure (PRC-2.1).
const AGAIN: &str = "\
Restart=on-failure
RestartSec=2
";

/// How many seconds after the clean stop of a service the system ends it.
const STOP_MARGIN: u16 = 5;

/// How many seconds a start may take: more than the longest wait of `ready`, which ends by itself after
/// 2 minutes (PRC-2.4).
const START_SECONDS: u16 = 180;

/// The unit of `service`, which `host` runs.
pub fn unit(service: &Service, host: &Path, layout: &Layout) -> String {
    let name = &service.name;
    let after = [Some(ServiceName::updater()), service.hosted.after.clone()];
    let after: Vec<String> = after
        .iter()
        .flatten()
        .filter(|before| *before != name)
        .map(|before| format!("{before}.service"))
        .collect();
    let mut unit = format!("[Unit]\nDescription={name}\n");
    if !after.is_empty() && !service.role.is_on_demand() {
        unit += &format!("Wants={}.service\nAfter={}\n", ServiceName::updater(), after.join(" "));
    }
    if service.role == Role::Updater {
        // What these load at the start would take the place of its rules (NET-5.9).
        unit += "After=nftables.service ufw.service firewalld.service\n";
    }
    if service.owner == Owner::Module(Module::Ceyx) && service.role == Role::Module {
        // Both have the same port: whoever starts Ceyx, the page ends first (NET-4.7).
        let page = ServiceName::pause_page();
        unit += &format!("Conflicts={page}.service\nAfter={page}.service\n");
    }
    if service.role != Role::Command {
        unit += "StartLimitIntervalSec=120\nStartLimitBurst=5\n";
    }
    unit += "\n[Service]\n";
    unit += &match service.role {
        Role::Updater => updater(service, layout),
        Role::BackupHelper => backup_helper(service),
        Role::Ornis | Role::IssuingHelper | Role::Module | Role::Command | Role::PausePage => {
            hosted(service, host, layout)
        }
    };
    unit += CLOSED;
    for folder in writable(service) {
        unit += &format!("ReadWritePaths={folder}\n");
    }
    for file in &service.only_reads {
        unit += &format!("BindReadOnlyPaths=-{}\n", file.display());
    }
    if !service.role.is_on_demand() {
        unit += "\n[Install]\nWantedBy=multi-user.target\n";
    }
    unit
}

/// The folders that the unit writes: one that does not exist yet does not stop it.
fn writable(service: &Service) -> impl Iterator<Item = String> {
    service.writes.iter().map(|folder| format!("-{}", folder.display()))
}

/// The updater: it tries to settle its own operation before any other unit starts (PRC-5.5). When it
/// cannot, it goes on trying while it serves, and `ornis` starts to say so.
fn updater(service: &Service, layout: &Layout) -> String {
    let program = layout.program(Owner::Ornis, "ornis-updater");
    let program = program.display();
    let stop = service.hosted.stop_seconds + STOP_MARGIN;
    format!(
        "Type=exec\nExecStartPre=-{program} settle\nExecStart={program} serve\nTimeoutStartSec=900\nTimeoutStopSec={stop}\n\
         UMask=0077\n{AGAIN}{PRIVILEGED}"
    )
}

/// The backup helper: it reads what every account keeps, and writes only the folders of its unit (PRC-5.6).
fn backup_helper(service: &Service) -> String {
    let program = service.hosted.program.display();
    let stop = service.hosted.stop_seconds + STOP_MARGIN;
    format!(
        "Type=exec\nExecStart={program} serve\nTimeoutStopSec={stop}\nUMask=0077\n{AGAIN}{READER}LimitNOFILE={HELPER_OPEN_FILES}\n"
    )
}

/// What the service host runs, with the account of its owner.
fn hosted(service: &Service, host: &Path, layout: &Layout) -> String {
    let (host, file) = (host.display(), layout.hosted(&service.name));
    let (file, account) = (file.display(), service.owner.service());
    let mut text = match service.role {
        Role::Command => format!("Type=oneshot\nExecStart={host} run {file}\n"),
        _ => format!("Type=exec\nExecStart={host} run {file}\n"),
    };
    if service.hosted.held_as.is_some() {
        // With the rights of the system: the account of a module opens neither folder (PRC-7.3).
        text += &format!("ExecCondition=+{host} may-start {file}\n");
    }
    if service.hosted.probe.is_some() {
        // The unit counts as started once its service is ready, or late: those after it wait (PRC-2.4).
        // It waits with the account of the system, so that the module cannot make it wait longer.
        text += &format!("ExecStartPost=+{host} ready {file}\n");
    }
    if service.role != Role::Command {
        text += AGAIN;
    }
    let mask = if service.is_read { "0027" } else { "0077" };
    let stop = service.hosted.stop_seconds + STOP_MARGIN;
    // A command has no limit but its own: what the unit starts is all that it does.
    let start = match service.role {
        Role::Command => service
            .longest_seconds
            .map_or("infinity".to_owned(), |seconds| seconds.to_string()),
        _ => START_SECONDS.to_string(),
    };
    text += &format!("TimeoutStartSec={start}\nTimeoutStopSec={stop}\nKillMode=mixed\n");
    text += &format!("User={account}\nGroup={account}\nUMask={mask}\n");
    if !service.groups.is_empty() {
        text += &format!("SupplementaryGroups={}\n", service.groups.join(" "));
    }
    text += &limits(service);
    text += match service.role {
        // It uses only the configuration and the places of its module (DLV-10.8).
        Role::Command => "PrivateNetwork=yes\nRestrictAddressFamilies=AF_UNIX\nProtectHome=yes\n",
        // A folder that a person chooses for the backups may be in a home (PRC-5.2, operation 8).
        Role::Ornis => "RestrictAddressFamilies=AF_UNIX AF_INET AF_INET6 AF_NETLINK\nProtectHome=tmpfs\n",
        Role::IssuingHelper => ISSUING,
        Role::PausePage => PAGE,
        _ => "RestrictAddressFamilies=AF_UNIX AF_INET AF_INET6\nProtectHome=yes\n",
    };
    let capability = if service.has_low_port { LOW_PORT } else { "" };
    text += &format!("CapabilityBoundingSet={capability}\nAmbientCapabilities={capability}\n");
    text + UNPRIVILEGED + sockets(service.role)
}

/// The memory and the processes that the service may have (PRC-6.1, PRC-6.2).
fn limits(service: &Service) -> String {
    let memory = service.hosted.memory_bytes;
    let memory = memory.map(|memory| format!("MemoryMax={memory}\nMemorySwapMax=0\n"));
    let processes = service.hosted.most_processes;
    let processes = processes.map(|processes| format!("TasksMax={processes}\n"));
    [memory, processes].into_iter().flatten().collect()
}

/// [`OWN_SOCKETS`] for the one role that needs it.
fn sockets(role: Role) -> &'static str {
    match role {
        Role::IssuingHelper => OWN_SOCKETS,
        _ => "",
    }
}
