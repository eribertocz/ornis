//! Waiting until a service is ready (PRC-2.4): its own probe ends with 0 (DLV-8.4).

use ornis_module::Hosted;
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;

/// The time between two probes.
const AGAIN: Duration = Duration::from_millis(500);
/// How long one probe may take: twice what DLV-8.4 gives it.
const PROBE_TIME: Duration = Duration::from_secs(10);

/// Whether one run of the probe ends with 0 in its time. What it writes is for nobody.
pub async fn is_ready(service: &Hosted) -> bool {
    let Some(probe) = &service.probe else {
        return true;
    };
    let mut command = Command::new(&service.program);
    command.args(probe).kill_on_drop(true);
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let ended = tokio::time::timeout(PROBE_TIME, command.status()).await;
    matches!(ended, Ok(Ok(status)) if status.success())
}

/// Wait, for as long as it takes, until the service is ready; `false` once `runs` says that it has
/// ended. systemd does not end this wait by itself then, and the services after it would never start.
pub async fn until_ready(service: &Hosted, runs: impl Fn() -> bool) -> bool {
    while !is_ready(service).await {
        if !runs() {
            return false;
        }
        tokio::time::sleep(AGAIN).await;
    }
    true
}
