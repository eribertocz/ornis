//! When scheduled work runs (PRC-4.1, PRC-4.2, PRC-4.5 to PRC-4.7) and whether the clock of the computer moved
//! (PRC-4.4): pure decisions over the time, the zone and what is remembered of the last runs.
//!
//! What is remembered is `schedule.json`, a contract (ARC-2.5) with its schema and an example in
//! `contract/`.
#![forbid(unsafe_code)]

mod clock_watch;
mod memory;
mod work;

pub use clock_watch::{ClockCheck, ClockWatch, GREATEST_MOVE};
pub use memory::{LastRun, Memory, Remembered, SCHEDULE_FILE};
pub use work::{ASK_AGAIN, Decision, LATEST_START, QuietTime, Work, decide};
