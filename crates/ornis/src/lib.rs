//! The program `ornis` (PRC-1.2, PRC-7.5): it reads its configuration and its state folder,
//! settles the task that was interrupted, watches the disk and the clock, and stops cleanly.
//!
//! It joins the parts and decides nothing by itself; everything it touches comes from outside, so
//! that the tests run the same code as `main`.
#![forbid(unsafe_code)]

pub mod arguments;
pub mod backup;
mod between;
pub mod console;
pub mod disks;
pub mod domain;
pub mod identity;
pub mod language;
pub mod mail_way;
pub mod memory_watch;
pub mod network;
pub mod new_recovery_key;
pub mod not_wanted;
pub mod office;
pub mod opening;
pub mod output;
mod own_assistants;
pub mod pause;
pub mod restore;
pub mod rotation;
pub mod run;
pub mod seals;
pub mod service_watch;
pub mod settings;
mod settling;
pub mod state;
pub mod stop;
pub mod updater_call;
mod waiting;
pub mod watch;
