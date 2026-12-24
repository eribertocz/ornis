//! The ports of the installation: whether this computer can listen on one (INS-5.1).
#![forbid(unsafe_code)]

mod free;

pub use free::is_free;
