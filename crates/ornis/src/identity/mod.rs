//! The people of the installation and their provider: what joins the rules of `ornis-access`, the door of
//! `ornis-identity` and the network.

mod assistant;
mod changes;
mod codes;
mod company_way;
mod connection;
mod errors;
mod installed;
mod outbox;
mod own_secrets;
mod people_file;
mod preparation;
mod provider_host;
mod provider_run;
mod provider_way;
mod registration;
mod sensitive;
mod service;
mod telling;
mod watch;

pub use changes::{Asker, Confirmed, Invitation, PeopleAssistants};
pub use codes::{CODE_LENGTH, CODES_FILE, Codes, OpenCode, VOIDED_BEFORE};
pub use company_way::{MakeDoor, ProviderElsewhere};
pub use connection::{
    ProviderInUse, Reached, client_identifiers, issuer_of, notified_hosts, plan_of, roles_of, without_client,
};
pub use errors::{client_failed, not_in_group, not_recognized};
pub use installed::{Following, IdentityError, Installed, Opened, Places};
pub use outbox::Outbox;
pub use own_secrets::OwnSecrets;
pub use people_file::PeopleFile;
pub use preparation::{MakePlan, MakePreparation, Preparing, client_secret};
pub use provider_host::{OfficeProvider, ProviderHost, ProviderPhase};
pub use provider_run::{LONGEST_START, ProviderAddress, ProviderRun, RunError};
pub use provider_way::ProviderOfThisComputer;
pub use registration::{Progress, ProviderPage, Registering};
pub use sensitive::{Sensitive, letters, tell as tell_sensitive, text_of};
pub use service::{PeopleError, PeopleService, Shared};
pub use telling::{NotTold, Telling, observe};
pub use watch::PeopleWatch;
