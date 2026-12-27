//! The roots that this computer trusts, as its system keeps them, read again at each use.

use ornis_certificates::stored_roots;
use ornis_seals::TrustedRoots;
use std::io;

/// Those of the system.
#[derive(Clone, Copy, Debug)]
pub struct StoredRoots;

#[cfg(not(windows))]
impl TrustedRoots for StoredRoots {
    fn roots(&self, _: &[Vec<u8>]) -> io::Result<Vec<Vec<u8>>> {
        stored_roots()
    }
}

#[cfg(windows)]
impl TrustedRoots for StoredRoots {
    /// Windows brings a public root into its store the first time that a chain needs it.
    fn roots(&self, certificates: &[Vec<u8>]) -> io::Result<Vec<Vec<u8>>> {
        if let Some((leaf, others)) = certificates.split_first() {
            ornis_windows::bring_root_of(leaf, others)?;
        }
        stored_roots()
    }
}
