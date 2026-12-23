//! The units of systemd (PRC-2.1, PRC-5.4, PRC-6.1, PRC-7.3), as text.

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
CapabilityBoundingSet=
AmbientCapabilities=
ProtectProc=invisible
ProcSubset=pid
SystemCallFilter=@system-service
SystemCallFilter=~@privileged @resources
";

/// What the updater has: the rights to make accounts and folders and to give them their owner, and no
/// connection but those inside the computer (ARC-1.2). It writes where a person chooses to keep the
/// backups, so only the folders of the system are closed to it.
const PRIVILEGED: &str = "\
CapabilityBoundingSet=CAP_CHOWN CAP_DAC_OVERRIDE CAP_FOWNER CAP_FSETID
ProtectSystem=full
ReadWritePaths=/etc
ProtectProc=invisible
RestrictAddressFamilies=AF_UNIX
IPAddressDeny=any
PrivateNetwork=yes
MemoryDenyWriteExecute=yes
SystemCallFilter=@system-service
SystemCallFilter=~@resources
RuntimeDirectory=ornis-updater
RuntimeDirectoryMode=0755
";

/// How a unit that starts with the computer is started again after a failure (PRC-2.1).
const AGAIN: &str = "\
Restart=on-failure
RestartSec=5
";

/// How many seconds after the clean stop of a service the system ends it.
const STOP_MARGIN: u16 = 5;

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
    if !after.is_empty() && service.role != Role::Command {
        unit += &format!("Wants={}.service\nAfter={}\n", ServiceName::updater(), after.join(" "));
    }
    if service.role != Role::Command {
        unit += "StartLimitIntervalSec=120\nStartLimitBurst=5\n";
    }
    unit += "\n[Service]\n";
    unit += &match service.role {
        Role::Updater => updater(service, layout),
        Role::Ornis | Role::Module | Role::Command => hosted(service, host, layout),
    };
    unit += CLOSED;
    for folder in writable(service) {
        unit += &format!("ReadWritePaths={folder}\n");
    }
    if service.role != Role::Command {
        unit += "\n[Install]\nWantedBy=multi-user.target\n";
    }
    unit
}

/// The folders that the unit writes: one that does not exist yet does not stop it.
fn writable(service: &Service) -> impl Iterator<Item = String> {
    service.writes.iter().map(|folder| format!("-{}", folder.display()))
}

/// The updater: it settles its own operation before any other unit starts (PRC-5.5).
fn updater(service: &Service, layout: &Layout) -> String {
    let program = layout.program(Owner::Ornis, "ornis-updater");
    let program = program.display();
    let stop = service.hosted.stop_seconds + STOP_MARGIN;
    format!(
        "Type=exec\nExecStartPre={program} settle\nExecStart={program} serve\nTimeoutStartSec=900\nTimeoutStopSec={stop}\n\
         UMask=0077\n{AGAIN}{PRIVILEGED}"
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
        // The unit is started once its service is ready, and those after it wait (PRC-2.4).
        text += &format!("ExecStartPost={host} ready {file}\n");
    }
    if service.role != Role::Command {
        text += AGAIN;
    }
    let mask = if service.is_read { "0027" } else { "0077" };
    let stop = service.hosted.stop_seconds + STOP_MARGIN;
    text += &format!("TimeoutStartSec=infinity\nTimeoutStopSec={stop}\nKillMode=mixed\n");
    text += &format!("User={account}\nGroup={account}\nUMask={mask}\n");
    if !service.groups.is_empty() {
        text += &format!("SupplementaryGroups={}\n", service.groups.join(" "));
    }
    if let Some(memory) = service.hosted.memory_bytes {
        text += &format!("MemoryMax={memory}\nMemorySwapMax=0\n");
    }
    text += match service.role {
        // It uses only the configuration and the places of its module (DLV-10.8).
        Role::Command => "PrivateNetwork=yes\nRestrictAddressFamilies=AF_UNIX\nProtectHome=yes\n",
        // A folder that a person chooses for the backups may be in a home (PRC-5.2, operation 8).
        Role::Ornis => "RestrictAddressFamilies=AF_UNIX AF_INET AF_INET6 AF_NETLINK\nProtectHome=tmpfs\n",
        _ => "RestrictAddressFamilies=AF_UNIX AF_INET AF_INET6\nProtectHome=yes\n",
    };
    text + UNPRIVILEGED
}

/// What lets `ornis` write in the folders that a person chose, beside its unit. Each is seen even
/// where its home is hidden.
pub fn allowed_folders(folders: &[String]) -> String {
    let lines = folders.iter().map(|folder| format!("BindPaths=-{}\n", quoted(folder)));
    format!("[Service]\n{}", lines.collect::<String>())
}

/// `path` as one word of a unit: the quotes, the backslashes and the `%` and `:` of a name that a
/// person chose mean nothing.
fn quoted(path: &str) -> String {
    let mut word = String::from("\"");
    for letter in path.chars() {
        match letter {
            '%' => word.push_str("%%"),
            ':' => word.push_str("\\\\:"),
            '"' | '\\' => word.extend(['\\', letter]),
            other => word.push(other),
        }
    }
    word + "\""
}
