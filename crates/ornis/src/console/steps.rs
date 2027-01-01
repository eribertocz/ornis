//! What a person sees of the steps of a task: the engine has more of them, and each is in one of those that have a text.

use serde_json::{Value, json};

/// The kinds of the document whose name is not that of their assistant or of their action in the record.
const KINDS: [(&str, &str); 6] = [
    ("open-to-devices", "devices"),
    ("exposure.changed", "devices"),
    ("rotate-keys", "keys"),
    ("rotate-recovery-key", "recovery_key"),
    ("paused", "pause"),
    ("resumed", "resume"),
];
/// The kinds whose name is the same in both.
const SAME: [&str; 8] = [
    "backup",
    "restore",
    "restore_undo",
    "person",
    "pause",
    "resume",
    "uninstall",
    "service_start",
];

/// The steps of a kind: the name that has a text, and the steps of the engine that are in it.
type Steps = &'static [(&'static str, &'static [&'static str])];

/// The steps of a backup (BKP-1): the engine measures the room before its first one.
const BACKUP: Steps = &[
    ("room", &[]),
    ("identity", &["remember", "pause"]),
    ("dashboards", &["copy", "resume"]),
    ("seal", &["verify", "write"]),
    ("check", &["clear", "keep"]),
];
/// The one step of a service that starts.
const START: Steps = &[("start", &[])];
/// Those of a last backup before uninstalling (ADM-8.1): one, for who reads them.
const LAST_BACKUP: Steps = &[(
    "backup",
    &[
        "remember", "pause", "copy", "resume", "verify", "write", "clear", "keep",
    ],
)];
/// Those of the opening to other devices (NET-1.6). The network is looked at before the first one.
const DEVICES: Steps = &[
    ("network", &[]),
    ("firewall", &["open-firewall", "stop"]),
    ("names", &["listen", "expect-device"]),
    ("sleep", &[]),
];
/// Those of a rotation (SEC-5.3).
const ROTATION: Steps = &[
    ("stop", &["remember", "pause"]),
    ("change", &["domain-permission", "certificates", "client-secrets"]),
    ("sessions", &["provider-key", "end-sessions"]),
    ("backups", &["backup-keys"]),
    ("open", &["forget-earlier", "resume"]),
];
/// Those of a restore and of its undo (BKP-5.7).
const RESTORE: Steps = &[
    ("request", &["request"]),
    ("row", &["row"]),
    ("archive", &["archive"]),
    ("state", &["state"]),
    ("address", &["address"]),
    ("access", &["access"]),
    ("try", &["try"]),
    ("open", &["open"]),
];
/// The kinds that are a backup, whatever its person calls it.
const BACKUPS: [&str; 2] = ["backup", "uninstall"];
/// The steps of a backup during which the services are stopped.
const STOPPED: [&str; 3] = ["pause", "copy", "resume"];

/// How far a task is.
pub(crate) enum Along<'a> {
    /// Its preconditions are looked at.
    Before,
    /// It does this step of the engine.
    At(&'a str),
    /// It undoes this one.
    Back(&'a str),
    /// Everything is done.
    Done,
    /// It failed, and nothing says at which step.
    Failed,
}

impl Along<'_> {
    /// The step of the engine that touches the services now.
    fn step(&self) -> Option<&str> {
        match self {
            Self::At(step) | Self::Back(step) => Some(step),
            Self::Before | Self::Done | Self::Failed => None,
        }
    }

    /// Whether the services are stopped for the others meanwhile.
    pub fn pauses(&self, kind: &str) -> bool {
        match kind {
            _ if BACKUPS.contains(&kind) => self.step().is_some_and(|step| STOPPED.contains(&step)),
            "service_start" | "person" => false,
            _ => self.step().is_some(),
        }
    }

    /// Whether it may start, for `ornis` only, a service that it holds (PRC-7.8).
    pub fn waits(&self, kind: &str) -> bool {
        match kind {
            _ if BACKUPS.contains(&kind) => self.step() == Some("copy"),
            "restore" | "restore_undo" => self.step() == Some("try"),
            "keys" | "recovery_key" => self.step() == Some("resume"),
            _ => false,
        }
    }
}

/// The kind of the document of an assistant or of an action.
pub(crate) fn kind_of(name: &str) -> &'static str {
    let other = KINDS.iter().find(|(known, _)| *known == name).map(|(_, kind)| *kind);
    let same = || SAME.iter().find(|known| **known == name).copied();
    other.or_else(same).unwrap_or("other")
}

fn known(kind: &str) -> Steps {
    match kind {
        "backup" => BACKUP,
        "service_start" => START,
        "uninstall" => LAST_BACKUP,
        "devices" => DEVICES,
        "keys" => ROTATION,
        "restore" | "restore_undo" => RESTORE,
        _ => &[],
    }
}

/// The steps of a task of `kind`, each with its state; none for a kind whose steps have no text here.
pub(crate) fn steps_of(kind: &str, along: &Along<'_>) -> Vec<Value> {
    let steps = known(kind);
    let holds = |step: &str| steps.iter().position(|(_, inside)| inside.contains(&step));
    let now = along.step().map_or(0, |step| holds(step).unwrap_or(0));
    let state = |place: usize| match along {
        Along::Done => "done",
        Along::Failed => "waiting",
        Along::Back(_) if place == now => "failed",
        _ if place < now => "done",
        _ if place == now => "running",
        _ => "waiting",
    };
    let step =
        |(place, (name, _)): (usize, &(&str, _))| json!({ "step": name, "state": state(place), "parameters": {} });
    steps.iter().enumerate().map(step).collect()
}
