//! The helper as a service of Windows: its pipe, which only `ornis` opens, the one of an administrator, and its log.

use crate::helper::Helper;
use crate::serving::serve_calls;
use ornis_durable::{KeptLogs, Log, LogLine, SystemDisk};
use ornis_local_call::{CallerKind, PipeReceiver};
use ornis_module::{Layout, Owner};
use ornis_windows::{Running, sid_of_account};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// The account of the system: the elevated administrators open the same pipe.
const SYSTEM: &str = "S-1-5-18";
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
    let name = layout.backup_administrator_call().display().to_string();
    let administrators = PipeReceiver::listen_also_to_administrators(&name, SYSTEM);
    let (Some(helper), Some(mut receiver), Ok(mut administrators)) =
        (own(layout, Arc::new(log)), receiver, administrators)
    else {
        return FAILED;
    };
    // The log says what could not be emptied, which is of its module alone.
    let _said = helper.start();
    // The process ends with this function: what it was doing is begun again, and its folders are emptied at the start.
    let helper = Arc::new(helper);
    let of_administrators = helper.clone();
    let _serving = std::thread::spawn(move || serve_calls(&mut receiver, CallerKind::Account, &helper));
    // A backup takes long, and an administrator does not wait for it.
    let _allowing = std::thread::spawn(move || {
        serve_calls(&mut administrators, CallerKind::Administrator, &of_administrators);
    });
    running.is_running();
    while !running.must_stop() {
        std::thread::sleep(LOOK);
    }
    0
}
