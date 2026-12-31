//! The page of a pause (NET-4.4, NET-4.7): while Ceyx is stopped, this small program answers in its name, with its account
//! and its certificate, one page for every path.
//!
//! Anybody of the network reaches it, and it has the key of Ceyx in its memory. So it reads the least that HTTP lets it: the
//! end of the head of a request, within a limit of bytes and of time, for a fixed number of connections. Nothing of a request
//! is kept, looked at or answered back, but whether it asks for the head alone.
#![forbid(unsafe_code)]

mod page;
mod request;
mod server;
mod settings;

pub use page::{Page, answer};
pub use request::{Asked, LONGEST_HEAD, Reading};
pub use server::{EACH, LIMIT, PLACES, ServeError, serve, tls_of};
pub use settings::{Settings, SettingsError, Shown, name};
