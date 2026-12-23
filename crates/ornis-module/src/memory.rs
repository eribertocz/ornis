//! The memory limit of each service (PRC-6.1).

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
