//! Running the program of a service on Linux (PRC-2.1): the signals and the exit code pass through.

use crate::kept::ServiceLog;
use crate::ready::{remove_mark, until_ready};
use crate::settings::environment;
use ornis_module::Hosted;
use rustix::process::{Pid, Signal, kill_process, test_kill_process};
use std::os::unix::process::ExitStatusExt;
use std::pin::Pin;
use std::process::{ExitStatus, Stdio};
use std::task::Poll;
use std::time::Duration;
use tokio::process::{Child, Command};
use tokio::signal::unix::{SignalKind, signal};

/// The exit code of a service whose program cannot be started, as a shell gives it.
pub const NOT_STARTED: u8 = 127;

/// How long the last lines of a module that has ended may take to arrive.
const LAST_LINES: Duration = Duration::from_secs(2);

/// The signals that reach the module as they come: the stop signal (DLV-7.2), and that of a new
/// certificate (DLV-6.6).
const PASSED: [(fn() -> SignalKind, Signal); 3] = [
    (SignalKind::terminate, Signal::TERM),
    (SignalKind::interrupt, Signal::INT),
    (SignalKind::hangup, Signal::HUP),
];

/// Whether the process `number`, that of the running service as systemd tells it in `MAINPID`, is still
/// there. Without a number nobody knows, and it counts as there.
pub fn is_running(number: Option<&str>) -> bool {
    let process = number.and_then(|number| number.parse().ok()).and_then(Pid::from_raw);
    process.is_none_or(|process| test_kill_process(process).is_ok())
}

/// The exit code of the host for that of its program: the same, or the usual one of a signal.
fn code_of(status: ExitStatus) -> u8 {
    let signal = status.signal().map(|signal| 128 + signal);
    let code = status.code().or(signal).unwrap_or(1);
    u8::try_from(code).unwrap_or(u8::MAX)
}

/// Send `signal` to the module, unless it has already ended: its number may then be of another.
fn pass(child: &Child, signal: Signal) {
    let number = child.id().and_then(|number| i32::try_from(number).ok());
    if let Some(process) = number.and_then(Pid::from_raw) {
        let _it_may_have_ended = kill_process(process, signal);
    }
}

/// The wait of the host until the service is ready, which it does while the module runs.
type Probing<'service> = Pin<Box<dyn Future<Output = ()> + 'service>>;

/// What happens to a running module.
enum Event {
    /// It ended.
    Ended(std::io::Result<ExitStatus>),
    /// The service manager sent this signal.
    Asked(Signal),
}

/// Wait for the end of the module or for a signal, the end first: nothing is sent to a module that
/// has ended.
async fn next_event(
    child: &mut Child,
    signals: &mut [(tokio::signal::unix::Signal, Signal)],
    probing: &mut Option<Probing<'_>>,
) -> Event {
    let mut ended = std::pin::pin!(child.wait());
    std::future::poll_fn(|context| {
        if let Poll::Ready(status) = ended.as_mut().poll(context) {
            return Poll::Ready(Event::Ended(status));
        }
        if probing
            .as_mut()
            .is_some_and(|probing| probing.as_mut().poll(context).is_ready())
        {
            *probing = None;
        }
        for (signal, passed) in signals.iter_mut() {
            if signal.poll_recv(context).is_ready() {
                return Poll::Ready(Event::Asked(*passed));
            }
        }
        Poll::Pending
    })
    .await
}

/// Run the program of `service` until it ends, and keep both its outputs in `log`. When this process
/// dies, systemd ends the module with it, because they share the unit.
pub async fn run(service: &Hosted, log: ServiceLog) -> u8 {
    remove_mark(service);
    let code = run_program(service, &log).await.unwrap_or(NOT_STARTED);
    remove_mark(service);
    log.end();
    code
}

async fn run_program(service: &Hosted, log: &ServiceLog) -> std::io::Result<u8> {
    // Listened to before the module starts, so that no stop request is missed.
    let mut signals = Vec::new();
    for (kind, passed) in PASSED {
        signals.push((signal(kind())?, passed));
    }
    let (output, written) = std::io::pipe()?;
    let (errors, written_errors) = std::io::pipe()?;
    let mut command = Command::new(&service.program);
    command.envs(environment(service)?);
    command.args(&service.arguments).stdin(Stdio::null());
    let mut child = command.stdout(written).stderr(written_errors).spawn()?;
    // The command holds the ends that the module writes: without this, its output would never end.
    drop(command);
    let readers = [log.follow(output), log.follow(errors)];
    let mut probing: Option<Probing<'_>> = Some(Box::pin(until_ready(service)));
    let status = loop {
        match next_event(&mut child, &mut signals, &mut probing).await {
            Event::Ended(status) => break status?,
            Event::Asked(signal) => pass(&child, signal),
        }
    };
    let waited = tokio::task::spawn_blocking(move || readers.map(std::thread::JoinHandle::join));
    // A process that the module left behind may keep its output open: it is not waited for.
    let _read_or_late = tokio::time::timeout(LAST_LINES, waited).await;
    Ok(code_of(status))
}
