//! The roots that this computer trusts, as its system keeps them, read again at each use.

use ornis_seals::TrustedRoots;
use std::io;

/// Where each family of Linux keeps every root that it trusts, in one file that only the system writes.
#[cfg(not(any(target_os = "macos", windows)))]
const BUNDLES: [&str; 4] = [
    "/etc/ssl/certs/ca-certificates.crt",
    "/etc/pki/ca-trust/extracted/pem/tls-ca-bundle.pem",
    "/var/lib/ca-certificates/ca-bundle.pem",
    "/etc/ca-certificates/extracted/tls-ca-bundle.pem",
];

/// Those of the system.
#[derive(Clone, Copy, Debug)]
pub struct StoredRoots;

#[cfg(not(any(target_os = "macos", windows)))]
impl TrustedRoots for StoredRoots {
    fn roots(&self, _: &[Vec<u8>]) -> io::Result<Vec<Vec<u8>>> {
        use rustls::pki_types::CertificateDer;
        use rustls::pki_types::pem::PemObject;
        let found = BUNDLES.iter().find_map(|bundle| match std::fs::read(bundle) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            read => Some(read),
        });
        let text = found.unwrap_or(Err(io::ErrorKind::NotFound.into()))?;
        let roots = CertificateDer::pem_slice_iter(&text).filter_map(|root| Some(root.ok()?.to_vec()));
        Ok(roots.collect())
    }
}

#[cfg(windows)]
impl TrustedRoots for StoredRoots {
    /// Windows brings a public root into its store the first time that a chain needs it.
    fn roots(&self, certificates: &[Vec<u8>]) -> io::Result<Vec<Vec<u8>>> {
        if let Some((leaf, others)) = certificates.split_first() {
            ornis_windows::bring_root_of(leaf, others)?;
        }
        ornis_windows::root_certificates()
    }
}

/// macOS has no services of `ornis` (INS-1.7).
#[cfg(target_os = "macos")]
impl TrustedRoots for StoredRoots {
    fn roots(&self, _: &[Vec<u8>]) -> io::Result<Vec<Vec<u8>>> {
        Err(io::ErrorKind::Unsupported.into())
    }
}
