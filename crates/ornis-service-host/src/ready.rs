//! When a service is ready (PRC-2.4): its own probe ends with 0 (DLV-8.4). The host that runs the
//! service asks, and leaves a mark beside its logs; whoever waits looks at the mark.

use crate::settings::environment;
use ornis_clock::Deadline;
use ornis_module::Hosted;
use ornis_services::read_mark;
use std::fs::OpenOptions;
use std::io::{ErrorKind, Write};
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;

/// The time between two probes.
pub(crate) const AGAIN: Duration = Duration::from_millis(500);
/// How long one probe may take: twice what DLV-8.4 gives it.
pub(crate) const PROBE_TIME: Duration = Duration::from_secs(10);

/// How long the services after one wait for it: then it is down (PRC-2.6), and they start.
pub const LONGEST_WAIT: Duration = Duration::from_secs(120);

/// Whether one run of the probe ends with 0 in its time. What it writes is for nobody.
async fn is_ready(service: &Hosted) -> bool {
    let Some(probe) = &service.probe else {
        return true;
    };
    let Ok(settings) = environment(service) else {
        return false;
    };
    let mut command = Command::new(&service.program);
    command.envs(settings).args(probe).kill_on_drop(true);
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let ended = tokio::time::timeout(PROBE_TIME, command.status()).await;
    matches!(ended, Ok(Ok(status)) if status.success())
}

/// Wait, for as long as it takes, until the service is ready, and then leave its mark.
pub async fn until_ready(service: &Hosted) {
    while !is_ready(service).await {
        tokio::time::sleep(AGAIN).await;
    }
    mark(service);
}

/// Leave the mark of this process.
pub(crate) fn mark(service: &Hosted) {
    // Without the mark, on a full disk, the service counts as one that does not answer.
    let _marked = write_mark(&service.ready_mark(), std::process::id().into());
}

/// Write `number` in the new file `path`, in the place of what has that name: nothing is written through
/// a link that the module put there.
pub(crate) fn write_mark(path: &Path, number: u64) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(number.to_string().as_bytes())
}

/// Take away the mark of an earlier run, or that of this one at its end.
pub fn remove_mark(service: &Hosted) {
    let _none = std::fs::remove_file(service.ready_mark());
    let _none = std::fs::remove_file(service.memory_mark());
}

/// Whether the mark is that of the process `host`; without a number, that of any.
fn is_marked(service: &Hosted, host: Option<&str>) -> bool {
    let host = host.map(str::parse::<u64>);
    read_mark(&service.ready_mark()).is_some_and(|mark| host.is_none_or(|host| host == Ok(mark)))
}

/// Wait at most `longest` until the service that the process `host` runs is ready. `false` when
/// `runs` says that it has ended: systemd does not end this wait by itself then, and the services
/// after it would never start. A service that is late counts as started, because it still runs.
pub async fn until_started(service: &Hosted, host: Option<&str>, runs: impl Fn() -> bool, longest: Duration) -> bool {
    let end = Deadline::after(longest);
    while service.probe.is_some() && !is_marked(service, host) {
        if !runs() {
            return false;
        }
        if end.remaining().is_none() {
            return true;
        }
        tokio::time::sleep(AGAIN).await;
    }
    true
}
