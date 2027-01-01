//! The lasting notices of `ornis` (NTC): what asks for an action, for whom, how severe it is and
//! how often it happened. A notice disappears when its cause is solved.
//!
//! Only a [`Cause`] can be a notice (NTC-1.1); its texts and places are those of
//! `spec/reference/texts.md` (NTC-2.3). The notices are kept in `notices.json`, a contract
//! (ARC-2.5) with its schema and an example in `contract/`.
#![forbid(unsafe_code)]

mod action_text;
mod board;
mod cause;
mod disk;
mod item;
mod mail;
mod person;
mod rows;

pub use board::{Board, CannotClose, NOTICES_FILE, Notice};
pub use cause::{Cause, CertificateLevel, Place, Severity};
pub use disk::{ALMOST_FULL, DiskLevel, LOW, disk_level};
pub use item::{action_on, words_of};
pub use mail::{Letter, Mail, MailError, MemoryMail};
pub use person::{Addressee, Person, Role, Viewer};
