//! The program that runs one service (PRC-2.1): it says whether the service may start (PRC-7.3,
//! PRC-7.8), runs its program, passes the stop request and the exit code through unchanged, waits
//! until the service is ready (PRC-2.4) and keeps its log (PRC-8.6).
//!
//! It runs with the account of the service, except `may-start` on Linux, which systemd runs with the
//! rights of the system and which only reads.
#![forbid(unsafe_code)]

pub mod arguments;
pub mod kept;
pub mod lines;
pub mod queue;
pub mod ready;
#[cfg(unix)]
pub mod run;
#[cfg(windows)]
pub mod run_windows;
pub mod settings;
pub mod starting;
