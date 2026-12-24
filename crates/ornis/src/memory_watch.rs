//! The memory of the services against their limits (PRC-6.1).

use crate::service_watch::{Services, known_name};
use ornis_clock::{Clock, Monotonic};
use ornis_notices::{Board, Cause};
use std::collections::BTreeMap;
use std::time::Duration;

/// How long a service is over the mark before there is a notice.
const LONG: Duration = Duration::from_secs(300);

/// Since when each service is near its limit, on the monotonic clock.
#[derive(Default)]
pub struct MemoryWatch {
    near: BTreeMap<String, Duration>,
}

/// Whether `used` is over 90 % of `limit`.
fn is_near(used: u64, limit: u64) -> bool {
    u128::from(used) * 10 > u128::from(limit) * 9
}

impl MemoryWatch {
    /// Look once: a service over 90 % of its limit for 5 minutes has a notice, solved when it no longer
    /// is.
    pub fn look(&mut self, services: &Services, board: &mut Board, clock: &dyn Clock, monotonic: &dyn Monotonic) {
        for (module, hosted) in services.modules() {
            let Some(limit) = hosted.memory_bytes else {
                continue;
            };
            let cause = Cause::MemoryNearLimit {
                service: known_name(&module),
            };
            // One that does not run, or whose use cannot be read, uses nothing that is known.
            let used = services.manager.memory(&hosted).unwrap_or(0);
            if !is_near(used, limit) {
                self.near.remove(&module);
                board.solved(&cause);
                continue;
            }
            let since = *self.near.entry(module).or_insert_with(|| monotonic.elapsed());
            if monotonic.elapsed().saturating_sub(since) >= LONG {
                board.found(cause, clock.now());
            }
        }
    }
}
