//! The local certificate authority of an installation (NET-2.3, NET-2.4, NET-2.7): a root and
//! one intermediate limited to the names of NET-4.1, the leaves of those names, their renewal,
//! the fingerprint of the root, and an intermediate read back from its files (PRT-3.5).
//!
//! The time comes only from the [`ornis_clock::Clock`] given; no key is ever printed or logged.
#![forbid(unsafe_code)]

mod authority;
mod constraints;
mod error;
mod leaf;
mod renewal;
mod restore;
mod root_share;
mod secret;
mod time;

pub use authority::{AuthorityLifetimes, Certificate, Intermediate, NewAuthority, create_authority};
pub use error::AuthorityError;
pub use leaf::{LEAF_LIFE, Leaf, renewal_due};
pub use renewal::{RENEWAL_FAILED, RENEWAL_RETRY, RenewalFailure, SEVERE_REMAINING};
pub use root_share::{
    CERTIFICATE_TYPE, ROOT_PATH, fingerprint_text, root_address, root_qr_code_svg, sha256_fingerprint,
};
pub use secret::SecretKey;
pub use time::{START_IN_THE_PAST, Validity};
