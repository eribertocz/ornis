//! The one-time links of `ornis` (IDP-8): the first administrator, an invitation, a new registration and the
//! rescue.
//!
//! A link is 128 random bits that are shown once and kept nowhere. `links.json`, a contract (ARC-2.5) with its schema and
//! an example in `contract/`, has only its digest. It ends by the system clock or by a monotonic one, whichever comes
//! first, so neither a restart nor a sleep makes it longer; and when the system clock goes back, every link ends.
#![forbid(unsafe_code)]

mod attempts;
mod document;
mod link;
mod links;
mod page;

pub use attempts::{MOST_ATTEMPTS, WINDOW};
pub use document::{Kept, LINKS_FILE, Phase, Purpose};
pub use link::{Cookie, Digest, LINK_PAGE, Link, Token};
pub use links::{CLOCK_MARGIN, LinkError, Links, Used};
pub use page::{HEADERS, posted};
