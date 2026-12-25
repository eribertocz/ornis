//! The people of the installation and their provider: what joins the rules of `ornis-access`, the door of
//! `ornis-identity` and the network.

mod assistant;
mod changes;
mod codes;
mod company_way;
mod connection;
mod people_file;
mod provider_way;
mod registration;
mod service;
mod telling;
mod watch;

pub use changes::{Asker, Confirmed, Invitation, PeopleAssistants};
pub use codes::{CODE_LENGTH, CODES_FILE, Codes, OpenCode, VOIDED_BEFORE};
pub use company_way::{MakeDoor, ProviderElsewhere};
pub use connection::{ClientPaths, ProviderInUse, Reached, issuer_of, notified_hosts, plan_of, roles_of};
pub use people_file::PeopleFile;
pub use provider_way::ProviderOfThisComputer;
pub use registration::{Progress, ProviderPage, Registering};
pub use service::{PeopleError, PeopleService, Shared};
pub use telling::{NotTold, Telling, observe};
pub use watch::PeopleWatch;
