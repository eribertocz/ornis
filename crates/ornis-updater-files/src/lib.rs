//! The files that the updater keeps (PRC-5.8), in a folder that only the system writes: which row is installed, the
//! journal of its own operation and what it did to the network of the computer.
//!
//! Their forms are contracts (ARC-2.5), with their schemas and examples in `contract/`. They need no right: whoever
//! opens the folder has it. The updater writes them, and another program of the system may read which row there is.
#![forbid(unsafe_code)]

mod address;
mod kept;

pub use address::{AddressRecord, Asked, Rule};
pub use kept::{
    ADDRESS_FILE, INSTALLED_FILE, Installed, JOURNAL_FILE, Journal, Kept, PERMISSION_FILE, RENEWAL_FILE, Renewal,
    SIGNING_KEYS_FILE, SigningKeys, Step, TABLE_FILE, Task, Trust,
};
