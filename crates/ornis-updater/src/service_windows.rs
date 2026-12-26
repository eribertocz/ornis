//! The updater as a service of Windows: its pipe, its log and the tries of every minute.

use crate::serving::{Settling, serve_calls};
use crate::staged::Leftovers;
use crate::updater::Updater;
use ornis_clock::Deadline;
use ornis_durable::{KeptLogs, Log, LogLine, SystemDisk};
use ornis_local_call::PipeReceiver;
use ornis_module::Layout;
use ornis_services::layout_here;
use ornis_windows::{Running, sid_of_account};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

/// How often it tries again what it could not do (PRC-5.5).
const AGAIN: Duration = Duration::from_secs(60);
/// The time between two looks at what the manager asks.
const LOOK: Duration = Duration::from_millis(200);
/// How long the answer to the uninstallation may take to leave.
const LAST_ANSWER: Duration = Duration::from_secs(10);
/// The exit code of a service that has no updater.
const FAILED: u32 = 1;
/// The most bytes of its log.
const LOG_BYTES: u64 = 20_000_000;

/// What makes the updater of this computer, given its log.
type Own = fn(Arc<dyn Log>) -> Option<(Updater, Leftovers)>;

/// The lines of the updater in its own folder, which no other account opens.
struct OwnLog {
    disk: SystemDisk,
    lock: Mutex<()>,
}

impl Log for OwnLog {
    fn write(&self, line: &LogLine) {
        let _one_at_a_time = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        // A log never stops an operation: a line that cannot be written is lost.
        let _kept = KeptLogs::open(&self.disk, "ornis-updater", LOG_BYTES)
            .and_then(|mut log| log.keep(line.written().as_bytes()));
    }
}

/// Serve its calls until the updater has removed itself or has to stop. `own` makes the
/// updater of this computer.
pub fn serve_here(running: &Running, own: Own) -> u32 {
    let Ok(layout) = layout_here() else {
        return FAILED;
    };
    let log = OwnLog {
        disk: SystemDisk::new(layout.updater()),
        lock: Mutex::new(()),
    };
    let Some((updater, copies)) = own(Arc::new(log)) else {
        return FAILED;
    };
    let updater = Arc::new(Settling::new(updater));
    // The pipe comes first: until the updater has settled it answers so, and nobody else takes its name.
    let mut calls = serve_calls_of(&layout, &updater);
    // The other services wait while this one is starting: the first try comes before them.
    updater.try_to_start(&copies, true);
    running.is_running();
    let mut next = Deadline::after(AGAIN);
    while !running.must_stop() && !updater.is_uninstalled() {
        if next.remaining().is_none() {
            calls = calls.or_else(|| serve_calls_of(&layout, &updater));
            updater.try_to_start(&copies, true);
            next = Deadline::after(AGAIN);
        }
        std::thread::sleep(LOOK);
    }
    // The answer to the uninstallation leaves, or an operation in progress ends: the process ends with
    // this function. The manager is told meanwhile that it is still stopping.
    let end = Deadline::after(LAST_ANSWER);
    let is_answering = || calls.as_ref().is_some_and(|calls| !calls.is_finished());
    while updater.is_uninstalled() && is_answering() && end.remaining().is_some() {
        running.is_stopping();
        std::thread::sleep(LOOK);
    }
    let _still = loop {
        if let Some(still) = updater.hold_still() {
            break still;
        }
        running.is_stopping();
        std::thread::sleep(LOOK);
    };
    0
}

/// Its pipe and the thread that answers there, unless somebody has the name or there is no account of
/// `ornis`, which an uninstallation that is not finished yet may have removed.
fn serve_calls_of(layout: &Layout, updater: &Arc<Settling>) -> Option<JoinHandle<()>> {
    let ornis = sid_of_account(r"NT SERVICE\ornis").ok()?;
    let mut receiver =
        PipeReceiver::listen_also_to_administrators(&layout.call().display().to_string(), &ornis).ok()?;
    let serving = updater.clone();
    Some(std::thread::spawn(move || serve_calls(&mut receiver, &serving)))
}
