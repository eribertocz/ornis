//! An own domain and the certificate of a company (NET-3): what the installation has when it does not sign its own
//! certificates. `ornis` brings each one and decides when; the updater makes the keys, checks it again and writes it
//! (PRC-5.7).

mod company;
mod renewed;
mod texts;
mod watch;

pub use company::{COMPANY_TASK, Company};
pub use renewed::Restarts;
pub use texts::invalid_message;
pub use watch::{DomainWatch, company_level};
