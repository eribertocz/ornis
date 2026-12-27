//! The helper as a service of Windows: its pipe, which only `ornis` opens, and its log.

use crate::helper::Helper;
use ornis_durable::{KeptLogs, Log, LogLine, SystemDisk};
use ornis_local_call::{CallError, PipeReceiver, Receiver};
use ornis_module::{Layout, Owner};
use ornis_windows::{Running, sid_of_account};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// How long it rests after a failure of the system, which would come again at once.
const REST: Duration = Duration::from_secs(1);
/// The time between two looks at what the manager asks.
const LOOK: Duration = Duration::from_millis(200);
/// The exit code of a service that could not begin.
const FAILED: u32 = 1;
/// The most bytes of its log.
const LOG_BYTES: u64 = 20_000_000;

/// The lines of the helper in its own folder, which no other account opens.
struct OwnLog {
    disk: SystemDisk,
    lock: Mutex<()>,
}

impl Log for OwnLog {
    fn write(&self, line: &LogLine) {
        let _one_at_a_time = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
        // A log never stops an operation: a line that cannot be written is lost.
        let _kept = KeptLogs::open(&self.disk, "ornis-backup-helper", LOG_BYTES)
            .and_then(|mut log| log.keep(line.written().as_bytes()));
    }
}

/// Serve its calls until the manager asks for the end. `own` makes the helper of this computer, given its log.
pub fn serve_here(running: &Running, layout: &Layout, own: fn(&Layout, Arc<dyn Log>) -> Option<Helper>) -> u32 {
    // They are used only where a file is opened (PRC-5.4), also when the system starts a service with them in use.
    if ornis_windows::put_file_privileges_out_of_use().is_err() {
        return FAILED;
    }
    let log = OwnLog {
        disk: SystemDisk::new(layout.logs(Owner::BackupHelper)),
        lock: Mutex::new(()),
    };
    let ornis = sid_of_account(r"NT SERVICE\ornis").ok();
    let name = layout.backup_call().display().to_string();
    let receiver = ornis.and_then(|ornis| PipeReceiver::listen(&name, &ornis).ok());
    let (Some(helper), Some(mut receiver)) = (own(layout, Arc::new(log)), receiver) else {
        return FAILED;
    };
    // The log says what could not be emptied, which is of its module alone.
    let _said = helper.start();
    // The process ends with this function: what it was doing is begun again, and its folders are emptied at the start.
    let _serving = std::thread::spawn(move || {
        loop {
            let served = receiver.serve_next_with(&mut |_, message, stream| helper.answer(message, stream));
            if let Err(CallError::Failed(_)) = served {
                std::thread::sleep(REST);
            }
        }
    });
    running.is_running();
    while !running.must_stop() {
        std::thread::sleep(LOOK);
    }
    0
}
