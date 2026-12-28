//! The certificates that `ornis` does not sign itself: those of a company (NET-3.6) and those of a public
//! authority (NET-3.9). Here are the names that they are for, and the one check that both `ornis` and the
//! updater make before a certificate takes the place of the one in use.
//!
//! Whether a chain is complete depends on the roots that this computer trusts, which are behind one interface,
//! [`TrustedRoots`]. No key is ever printed, and nothing here opens a connection but the verifier of the system behind
//! [`SystemRoots`], which the updater does not use.
#![forbid(unsafe_code)]

mod address;
mod check;
mod pem;
mod place;
mod roots;
mod system_roots;

pub use address::{Address, Challenge, NAMES};
pub use check::{Accepted, Expected, Invalid, bring_root, check, fingerprint, installed};
pub use place::{Files, InPlace, NotPlaced, Place, SecretFolder};
pub use roots::{KnownRoots, TrustedPath, TrustedRoots};
pub use system_roots::{StoredRoots, SystemRoots, stored_roots};
