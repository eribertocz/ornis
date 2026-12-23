//! When the disk of a folder asks for an action (PRC-8.2).

use ornis_durable::Room;
use serde::{Deserialize, Serialize};

/// Under these bytes free, 2 GB, the notice is severe.
pub const ALMOST_FULL: u64 = 2_000_000_000;
/// Under these bytes free, 5 GB, or under a tenth of the disk, there is a notice.
pub const LOW: u64 = 5_000_000_000;

/// How little room a disk has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DiskLevel {
    /// Less than 10 % or less than 5 GB: `notice.disk-low`.
    Low,
    /// Less than 2 GB: `notice.disk-almost-full`.
    AlmostFull,
}

/// The level of a disk with this `room`, or `None` when it asks for nothing.
pub fn disk_level(room: Room) -> Option<DiskLevel> {
    if room.free < ALMOST_FULL {
        return Some(DiskLevel::AlmostFull);
    }
    let under_a_tenth = u128::from(room.free) * 10 < u128::from(room.total);
    (room.free < LOW || under_a_tenth).then_some(DiskLevel::Low)
}
