//! The only crate that names Sigstore: it runs the verifier `ornis-sigstore` on one bundle,
//! after checking that the program is the one built with it, and decides from the extensions
//! it returns the conditions of DLV-14.12 that the verifier leaves to `ornis-delivery`
//! (TEC-5.2 to TEC-5.4).
#![forbid(unsafe_code)]

mod digest;
mod interpret;
mod policy;
mod program;
mod verdict;
mod verifier;

pub use digest::Sha256;
pub use interpret::interpret;
pub use policy::SignerPolicy;
pub use program::{Program, Request};
pub use verdict::Verdict;
pub use verifier::Verifier;
