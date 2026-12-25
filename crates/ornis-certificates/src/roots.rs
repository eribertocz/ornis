//! Whether a chain reaches a root that this computer trusts, behind one interface.

use rustls_pki_types::{CertificateDer, TrustAnchor, UnixTime};
use std::io;
use std::time::{Duration, SystemTime};
use webpki::{ALL_VERIFICATION_ALGS, EndEntityCert, KeyUsage, anchor_from_trusted_cert};

/// The way from a leaf to a root that is trusted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrustedPath {
    /// The intermediates of the way in the order in which a server sends them, without the leaf nor the root.
    pub intermediates: Vec<CertificateDer<'static>>,
    /// The root.
    pub root: CertificateDer<'static>,
}

/// The roots that this computer trusts for the servers that it reaches.
pub trait TrustedRoots: Send + Sync {
    /// The way from `leaf` to a root that is trusted, only through `others`, the rest of its file, at the moment `now`:
    /// `None` when there is none. A certificate that only this computer has is no part of a way, because another device
    /// does not have it (NET-3.6).
    fn path(
        &self,
        leaf: &CertificateDer<'_>,
        others: &[CertificateDer<'_>],
        now: SystemTime,
    ) -> io::Result<Option<TrustedPath>>;
}

/// A list of roots.
#[derive(Clone, Debug, Default)]
pub struct KnownRoots(Vec<CertificateDer<'static>>);

impl KnownRoots {
    /// These roots, each in DER.
    pub fn new(roots: impl IntoIterator<Item = Vec<u8>>) -> Self {
        Self(roots.into_iter().map(CertificateDer::from).collect())
    }

    /// The way of [`TrustedRoots::path`] to one of them.
    pub(crate) fn way(
        &self,
        leaf: &CertificateDer<'_>,
        others: &[CertificateDer<'_>],
        now: SystemTime,
    ) -> Option<TrustedPath> {
        // One that cannot be read trusts nothing.
        let anchors: Vec<(TrustAnchor<'_>, &CertificateDer<'static>)> = self
            .0
            .iter()
            .filter_map(|root| Some((anchor_from_trusted_cert(root).ok()?, root)))
            .collect();
        let only: Vec<TrustAnchor<'_>> = anchors.iter().map(|(anchor, _)| anchor.clone()).collect();
        let time = UnixTime::since_unix_epoch(now.duration_since(SystemTime::UNIX_EPOCH).unwrap_or(Duration::ZERO));
        let end = EndEntityCert::try_from(leaf).ok()?;
        let usage = KeyUsage::server_auth();
        let path = end
            .verify_for_usage(ALL_VERIFICATION_ALGS, &only, others, time, usage, None, None)
            .ok()?;
        let root = anchors.iter().find(|(anchor, _)| anchor == path.anchor())?.1;
        let intermediates = path.intermediate_certificates().map(|one| one.der().into_owned());
        Some(TrustedPath {
            intermediates: intermediates.collect(),
            root: root.clone(),
        })
    }
}

impl TrustedRoots for KnownRoots {
    fn path(
        &self,
        leaf: &CertificateDer<'_>,
        others: &[CertificateDer<'_>],
        now: SystemTime,
    ) -> io::Result<Option<TrustedPath>> {
        Ok(self.way(leaf, others, now))
    }
}
