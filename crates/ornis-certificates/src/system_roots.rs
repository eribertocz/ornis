//! The roots of the store of the system, read again at each use: a person may add one at any time.

use crate::roots::{TrustedPath, TrustedRoots};
use rustls_pki_types::CertificateDer;
use std::io;
use std::time::SystemTime;

/// The roots that are in the store of the system already: nothing is asked outside of this computer, whatever the
/// certificate says. The updater decides only with them, because it opens no connection (ARC-1.2) and the certificate may
/// come from an `ornis` that was taken over. macOS has no updater (INS-1.7), and gives its roots only through its verifier,
/// which asks outside: there it is [`io::ErrorKind::Unsupported`].
#[derive(Clone, Copy, Debug, Default)]
pub struct StoredRoots;

/// The roots that the system trusts, also those that it brings when a certificate needs them, as Windows does with the
/// public ones. The verifier of the system may open the addresses that a certificate has inside: it is only for `ornis`,
/// which has no rights.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemRoots;

/// Where each family of Linux keeps every root that it trusts, in one file that only the system writes. No variable
/// of the environment changes it: the updater, which has more rights than whoever starts it, reads it too.
#[cfg(not(any(target_os = "macos", windows)))]
const BUNDLES: [&str; 4] = [
    "/etc/ssl/certs/ca-certificates.crt",
    "/etc/pki/ca-trust/extracted/pem/tls-ca-bundle.pem",
    "/var/lib/ca-certificates/ca-bundle.pem",
    "/etc/ca-certificates/extracted/tls-ca-bundle.pem",
];

/// The roots that are in the store of the system now, each in DER: what [`StoredRoots`] trusts, for a certificate that is not of a
/// server. On macOS it is [`io::ErrorKind::Unsupported`].
#[cfg(not(any(target_os = "macos", windows)))]
pub fn stored_roots() -> io::Result<Vec<Vec<u8>>> {
    use rustls_pki_types::pem::PemObject;
    let found = BUNDLES.iter().find_map(|bundle| match std::fs::read(bundle) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        read => Some(read),
    });
    let text = found.unwrap_or(Err(io::ErrorKind::NotFound.into()))?;
    let roots = CertificateDer::pem_slice_iter(&text).filter_map(|root| Some(root.ok()?.to_vec()));
    Ok(roots.collect())
}

/// The roots that are in the store of the system now, each in DER: what [`StoredRoots`] trusts, for a certificate that is not of a
/// server.
#[cfg(windows)]
pub fn stored_roots() -> io::Result<Vec<Vec<u8>>> {
    ornis_windows::root_certificates()
}

/// The roots of the store of the system, which macOS gives only through its verifier: [`io::ErrorKind::Unsupported`].
#[cfg(target_os = "macos")]
pub fn stored_roots() -> io::Result<Vec<Vec<u8>>> {
    Err(io::ErrorKind::Unsupported.into())
}

impl TrustedRoots for StoredRoots {
    fn path(
        &self,
        leaf: &CertificateDer<'_>,
        others: &[CertificateDer<'_>],
        now: SystemTime,
    ) -> io::Result<Option<TrustedPath>> {
        Ok(crate::KnownRoots::new(stored_roots()?).way(leaf, others, now))
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
impl TrustedRoots for SystemRoots {
    /// Linux brings none: they are all in its file.
    fn path(
        &self,
        leaf: &CertificateDer<'_>,
        others: &[CertificateDer<'_>],
        now: SystemTime,
    ) -> io::Result<Option<TrustedPath>> {
        StoredRoots.path(leaf, others, now)
    }
}

/// Whether the verifier of the system accepts `leaf`, for its own first name.
#[cfg(any(target_os = "macos", windows))]
fn is_accepted(leaf: &CertificateDer<'_>, others: &[CertificateDer<'_>], now: SystemTime) -> Option<bool> {
    use rustls::client::danger::ServerCertVerifier;
    use rustls_pki_types::{ServerName, UnixTime};
    let name = crate::check::first_name(leaf)?;
    let name = ServerName::try_from(name.replacen('*', "a", 1)).ok()?;
    let provider = std::sync::Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let verifier = rustls_platform_verifier::Verifier::new(provider).ok()?;
    let time = UnixTime::since_unix_epoch(now.duration_since(SystemTime::UNIX_EPOCH).ok()?);
    Some(verifier.verify_server_cert(leaf, others, &name, &[], time).is_ok())
}

#[cfg(windows)]
impl TrustedRoots for SystemRoots {
    fn path(
        &self,
        leaf: &CertificateDer<'_>,
        others: &[CertificateDer<'_>],
        now: SystemTime,
    ) -> io::Result<Option<TrustedPath>> {
        // Windows brings a public root into its store the first time that it checks a chain that needs it. What it
        // answers is not enough: it also uses the intermediates that only this computer has.
        let _brought = is_accepted(leaf, others, now);
        StoredRoots.path(leaf, others, now)
    }
}

#[cfg(target_os = "macos")]
impl TrustedRoots for SystemRoots {
    /// macOS gives no list of its roots without its own libraries: its verifier says whether the chain is trusted, and
    /// the last certificate of the file stands for the root.
    fn path(
        &self,
        leaf: &CertificateDer<'_>,
        others: &[CertificateDer<'_>],
        now: SystemTime,
    ) -> io::Result<Option<TrustedPath>> {
        if is_accepted(leaf, others, now) != Some(true) {
            return Ok(None);
        }
        let owned = |der: &CertificateDer<'_>| der.clone().into_owned();
        let last = others.last().unwrap_or(leaf);
        Ok(Some(TrustedPath {
            intermediates: others.iter().map(owned).collect(),
            root: owned(last),
        }))
    }
}
