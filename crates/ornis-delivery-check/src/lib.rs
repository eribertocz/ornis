//! The delivery check of C6 on the release files of one module release (`spec/delivery/check.md`,
//! DLV-14). Each rule group is a module of its own; signatures are verified through the
//! [`ornis_sigstore::Verifier`] the caller gives, with the identity CMP-6 records for the module.
#![forbid(unsafe_code)]

mod signatures;

pub use signatures::{SignedFiles, signature_findings, signer_policy};
