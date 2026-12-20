//! The interface through which the delivery check verifies a bundle, so that its tests give a
//! test implementation; the real verifier is the program of TEC-5 ([`crate::Program`]).

use crate::{Request, SignerPolicy, Verdict};

/// Verifies one bundle of a release file against the signer `ornis` expects.
pub trait Verifier {
    /// The verdict on the bundle of the request for this policy.
    fn verify(&self, request: &Request, policy: &SignerPolicy) -> Verdict;
}
