//! The outside proof of the record (BKP-4.2, BKP-4.7): a time-stamping service of RFC 3161 signs that a digest existed at an
//! instant. Here are the question that it is asked, the check of what it answers, and the door to it.
//!
//! Only a digest and a nonce leave the computer. What comes back is of a stranger until every part of it is checked: that it
//! was granted, that it is of this digest and of this question, that a certificate for time stamps alone signed it, and that
//! this computer trusts who issued that. Nothing here opens a connection.
#![forbid(unsafe_code)]

mod answer;
mod chain;
mod question;
mod service;
mod signed;

pub use answer::{LONGEST_ANSWER, Proved, Stamp, answered, proved};
pub use chain::{Refused, TrustedRoots};
pub use question::{Digest, Question};
pub use service::{NoAnswer, SimulatedTimeStamping, TimeStamping};
