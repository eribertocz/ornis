//! The updater as a service of Windows: its pipe, its log and the tries of every minute.

use crate::computer::layout_here;
use crate::serving::{Settling, serve_calls};
use crate::staged::Leftovers;
use crate::updater::Updater;
use ornis_clock::Deadline;
use ornis_durable::{KeptLogs, Log, LogLine, SystemDisk};
use ornis_local_call::PipeReceiver;
use ornis_windows::{Running, sid_of_account};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// How often it tries again to settle its operation (PRC-5.5).
const AGAIN: Duration = Duration::from_secs(60);
/// The time between two looks at what the manager asks.
const LOOK: Duration = Duration::from_millis(200);
/// The exit code of a service that cannot receive.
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

/// Serve the calls of `ornis` until the updater has removed itself or has to stop. `own` makes the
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
    let call = layout.call().display().to_string();
    let updater = Arc::new(Settling::new(updater));
    // The other services wait while this one is starting: the first try comes before them.
    let mut has_started = updater.try_to_start(&copies, true);
    let receiver = sid_of_account(r"NT SERVICE\ornis").map(|ornis| PipeReceiver::listen(&call, &ornis));
    let Ok(Ok(mut receiver)) = receiver else {
        return FAILED;
    };
    running.is_running();
    let serving = updater.clone();
    let calls = std::thread::spawn(move || serve_calls(&mut receiver, &serving));
    let mut next = Deadline::after(AGAIN);
    while !running.must_stop() && !calls.is_finished() {
        if !has_started && next.remaining().is_none() {
            has_started = updater.try_to_start(&copies, true);
            next = Deadline::after(AGAIN);
        }
        std::thread::sleep(LOOK);
    }
    // An operation in progress ends first: the process ends with this function.
    let _still = updater.hold_still();
    0
}
