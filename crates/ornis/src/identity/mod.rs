//! The people of the installation and their provider: what joins the rules of `ornis-access`, the door of
//! `ornis-identity` and the network.

mod assistant;
mod changes;
mod codes;
mod company_administrators;
mod company_way;
mod confirming;
mod connection;
mod errors;
mod installed;
mod news;
mod outbox;
mod own_secrets;
mod people_file;
mod preparation;
mod provider_host;
mod provider_run;
mod provider_way;
mod registration;
mod service;
mod telling;
mod waiting;
mod watch;

pub use changes::{Invitation, PeopleAssistants};
pub use codes::{CODE_LENGTH, CODES_FILE, Codes, OpenCode, VOIDED_BEFORE};
pub use company_administrators::{CompanyAdministrators, LAST_ADMINISTRATOR_FILE};
pub use company_way::{MakeDoor, ProviderElsewhere};
pub use confirming::{Asker, Authorized, Confirmed};
pub use connection::{
    ProviderInUse, Reached, clients_of, issuer_of, notified_hosts, plan_of, roles_of, without_client,
};
pub use errors::{client_failed, not_in_group, not_recognized, role_unknown};
pub use installed::{Following, IdentityError, Installed, Opened, Places};
pub use news::{News, RECOVERY_KEY, Sensitive, letters, tell, text_of};
pub use outbox::Outbox;
pub use own_secrets::OwnSecrets;
pub use people_file::PeopleFile;
pub use preparation::{MakePlan, MakePreparation, Preparing, client_secret};
pub use provider_host::{OfficeProvider, ProviderHost, ProviderPhase};
pub use provider_run::{LONGEST_START, ProviderAddress, ProviderRun, RunError};
pub use provider_way::ProviderOfThisComputer;
pub use registration::{Progress, ProviderPage, Registering};
pub use service::{PeopleError, PeopleService, Shared};
pub use telling::{NotTold, Telling, observe};
pub use watch::PeopleWatch;
