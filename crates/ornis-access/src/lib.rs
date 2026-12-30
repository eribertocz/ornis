//! The rules of people, roles and administrators (ACS), as pure functions over typed values.
//!
//! Nothing here asks the provider nor the disk: [`People`] is what `ornis` remembers of the bundled provider, each
//! change is decided on it whole, and what the provider has to be told of a change stays in it until it is
//! done, in the order of ACS-4.1.
#![forbid(unsafe_code)]

mod clients;
mod company;
mod confirmation;
mod difference;
mod passkeys;
mod people;
mod person;
mod restored;
mod review;
mod role;
mod user_name;

pub use clients::{Clients, claim_for, is_of_scopes};
pub use company::{LastAdministrator, Mapping, NOBODY_AFTER, NotInGroup, bound_in_minutes};
pub use confirmation::{ConfirmationRequired, ConfirmedAction, FRESH, FreshSignIn, Provider, confirms};
pub use difference::{
    Difference, ObservedGroup, ObservedPerson, ObservedScopes, agrees, differing_groups, differing_people, may_enter,
};
pub use passkeys::{ObservedPasskey, Seen};
pub use people::{Invited, PEOPLE_FILE, People, Refused};
pub use person::{Admission, KnownPasskey, LONGEST_NAME, NotASubject, Pending, Person, Standing, Subject};
pub use restored::Taken;
pub use review::{ABSENT_AFTER, Asked, MANY, REVIEW_EVERY};
pub use role::{
    Assignment, GROUPS_CLAIM, ProductRole, SCOPES_CLAIM, Scope, UnknownRole, company_ceiling, role_mapping,
    scope_ceiling, written,
};
pub use user_name::user_name;
