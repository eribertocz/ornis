//! The trust of Windows: the store of the roots of the computer, which the browsers read there.

use crate::store::{Fingerprint, Kept, Root, TrustError, TrustStore};

/// The trust of this computer.
#[derive(Clone, Copy, Debug, Default)]
pub struct WindowsTrust;

/// Whether the store has the certificate with this fingerprint.
fn has(fingerprint: &Fingerprint) -> Result<bool, TrustError> {
    let roots = ornis_windows::root_certificates()?;
    Ok(roots.iter().any(|der| Fingerprint::of(der) == *fingerprint))
}

impl TrustStore for WindowsTrust {
    fn plan(&self, root: Root<'_>) -> Result<Vec<Kept>, TrustError> {
        let fingerprint = root.fingerprint();
        // One that somebody else trusts already is left to them.
        Ok(if has(&fingerprint)? {
            Vec::new()
        } else {
            vec![Kept::Store { fingerprint }]
        })
    }

    fn trust(&self, root: Root<'_>, _plan: &[Kept]) -> Result<(), TrustError> {
        if !has(&root.fingerprint())? {
            ornis_windows::trust_root(root.der)?;
        }
        Ok(())
    }

    fn is_trusted(&self, recorded: &[Kept]) -> Result<bool, TrustError> {
        for kept in recorded {
            if let Kept::Store { fingerprint } = kept
                && !has(fingerprint)?
            {
                return Ok(false);
            }
        }
        Ok(!recorded.is_empty())
    }

    fn forget(&self, recorded: &[Kept]) -> Result<(), TrustError> {
        for kept in recorded {
            if let Kept::Store { fingerprint } = kept {
                ornis_windows::distrust_roots(&|der| Fingerprint::of(der) == *fingerprint)?;
            }
        }
        Ok(())
    }
}
