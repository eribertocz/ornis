//! The backup helper (PRC-5.6): the one program that reads the state and the secrets of every service. It gives them to
//! `ornis` only inside a backup, encrypted to the two keys of BKP-2.2 and signed with a key that nobody else has, and
//! it opens one again only for the weekly test and for a restore.
//!
//! Its second call has one operation, and only for an administrator of the computer: to allow a new recovery key (BKP-2.11).
//!
//! It trusts neither who calls nor what it reads. `ornis` asks for an operation, and the helper sees by itself which row
//! is installed, which places its sheets declare and which keys count. A module that was taken over writes in its places:
//! everything there is opened from a folder held open, no link is followed, and what is not a plain file of an account of
//! that folder makes the backup fail, naming it. It runs no command and opens no connection.
#![forbid(unsafe_code)]

mod authority;
mod checking;
mod helper;
mod kept;
mod making;
mod message;
mod places;
mod placing;
mod recording;
mod refusal;
mod restore_ended;
mod restore_kept;
mod restoring;
mod rotation;
mod row;
#[cfg(any(target_os = "linux", windows))]
mod serving;
#[cfg(target_os = "linux")]
mod serving_linux;
#[cfg(windows)]
mod serving_windows;
#[cfg(any(target_os = "linux", windows))]
mod system_places;
#[cfg(any(target_os = "linux", windows))]
mod walk;

pub use authority::Authority;
pub use helper::{AskAuthority, Helper, Parts, RecordKey};
pub use kept::{AllowedBy, KEYS_FILE, Kept, Keys};
pub use message::{Answer, Ask, Outcome, Request, Told, Typed, parse};
pub use places::{Filling, Found, LeftOut, Places, SmallFiles, Visit, aside, small_files};
pub use recording::record_key;
pub use refusal::Refusal;
pub use restore_kept::{BEFORE_FILE, BEFORE_FOLDER, BeforeFolder, RESTORE_FILE};
#[cfg(target_os = "linux")]
pub use serving_linux::serve_here;
#[cfg(windows)]
pub use serving_windows::serve_here;
#[cfg(target_os = "linux")]
pub use system_places::Accounts;
#[cfg(any(target_os = "linux", windows))]
pub use system_places::SystemPlaces;
