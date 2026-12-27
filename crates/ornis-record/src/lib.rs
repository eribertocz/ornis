//! The record of `ornis` (ADM-6): an append-only file that says who changed what and when. Each
//! entry holds the SHA-256 of the previous one, so that a change, a removal or another order of
//! the entries is found, and `record-head.json` protects the last one (ADM-6.4).
//!
//! The files are contracts (ARC-2.5): their schemas and examples are in `contract/`.
#![forbid(unsafe_code)]

mod digest;
mod entry;
mod examination;
mod head;
mod later;
mod outside;
mod record;

pub use digest::EntryDigest;
pub use entry::{Action, Actor, Entry, NewEntry, Outcome, ProgramActor, Target, TargetMember};
pub use examination::Examination;
pub use later::{EntryAction, EntryTarget, LaterKey};
pub use outside::Outside;
pub use record::{HEAD_FILE, RECORD_FILE, Record, RecordError};
