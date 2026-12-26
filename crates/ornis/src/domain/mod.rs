//! An own domain and the certificate of a company (NET-3): what the installation has when it does not sign its own
//! certificates. `ornis` brings each one and decides when; the updater makes the keys, checks it again and writes it
//! (PRC-5.7).

mod account;
mod company;
mod in_use;
mod installed;
mod optional_instant;
mod order;
mod orders;
mod permission;
mod public;
mod renewal;
mod renewed;
mod shown;
mod terms;
mod texts;
mod told;
mod transport;
mod trouble;
mod watch;

pub use account::{Acceptance, KeptAccount};
pub use company::{COMPANY_TASK, Company};
pub use installed::OwnDomain;
pub use order::Parties;
pub use orders::{Entry, KeptWindow, ORDERS_FILE, Orders, Renewal};
pub use permission::{DomainPermission, PERMISSION_TASK, delegations};
pub use public::{PublicCertificates, PublicDoors};
pub use renewal::renewal_of;
pub use renewed::Restarts;
pub use shown::Shown;
pub use terms::{TERMS_TASK, Terms};
pub use texts::invalid_message;
pub use told::ToldOfCompany;
pub use transport::AuthorityWay;
pub use trouble::Trouble;
pub use watch::{DomainWatch, certificate_level};
