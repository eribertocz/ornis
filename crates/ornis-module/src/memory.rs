//! The limits of each service: its memory (PRC-6.1) and its processes (PRC-6.2).

use crate::layout::System;

/// The bytes of a mebibyte.
const MEBIBYTE: u128 = 1 << 20;

/// The limit in bytes of each service, given the `resources.memory_mib` of all of them and the
/// memory of the computer: the greater of twice its own, and its share of 75 % of the computer.
pub fn memory_limits(needs_mib: &[u64], computer_bytes: u64) -> Vec<u64> {
    let together: u128 = needs_mib.iter().map(|need| u128::from(*need)).sum();
    let shared = u128::from(computer_bytes) * 3 / 4;
    let limit = |need: &u64| {
        let need = u128::from(*need);
        let share = (shared * need).checked_div(together).unwrap_or(0);
        u64::try_from(share.max(2 * need * MEBIBYTE)).unwrap_or(u64::MAX)
    };
    needs_mib.iter().map(limit).collect()
}

/// The most processes of one service of a module, so that one that fails or is hostile does not leave the computer without
/// them (PRC-6.2): on Linux with their threads, and on Windows without them [Default].
pub(crate) const fn most_processes(system: System) -> u32 {
    match system {
        System::Linux => 1024,
        System::Windows => 128,
    }
}
