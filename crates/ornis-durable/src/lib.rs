//! The durable files of `ornis`: the door to a folder of the disk, the atomic replacement of a
//! file, the free room of a disk and the logs that are kept.
//!
//! Every crate that keeps something names the interface [`Disk`] only. [`SystemDisk`] is a folder
//! of the computer; [`SimulatedDisk`] fails, waits, fills up or loses its power at a chosen call
//! (ARC-4.4). Both pass one suite (ARC-2.2).
#![forbid(unsafe_code)]

mod disk;
mod document;
mod kept_logs;
mod log;
mod room;
mod simulated;
mod system;
mod version;

pub use disk::{Disk, DiskError, FileName, Lock, Sync};
pub use document::{DocumentError, Wiped, read_document, replace, replace_document};
pub use kept_logs::{KeptLogs, SERVICE_LOG_LIMIT};
pub use log::{Level, Log, LogLine, MemoryLog, StreamLog};
pub use room::{Room, RoomSource, SimulatedRoom, SystemRoom};
pub use simulated::{Fault, SimulatedDisk};
pub use system::SystemDisk;
pub use version::Version;
