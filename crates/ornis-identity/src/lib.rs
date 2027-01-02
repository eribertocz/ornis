//! The door to the identity provider of an installation (IDP).
//!
//! The bundled provider is reached only through two interfaces: [`IdentityProvider`], what `ornis` asks while
//! the installation works, and [`Preparation`], what it writes at the first start, a rotation and a restore
//! (IDP-4.4). Pocket ID implements both, and so does one in memory for the tests; one suite passes on both
//! (ARC-2.2). No module and no rule knows which provider it is (PRI-4).
#![forbid(unsafe_code)]

mod brand;
mod clients;
mod discovery;
mod door;
pub mod encoding;
pub mod exchange;
mod keys;
mod plan;
mod pocket_id;
mod secret;
mod settings;
mod sign_in;
mod simulated;

pub use brand::{IMAGES, Image};
pub use clients::{ClientFailed, Required, checklist, test_client};
pub use discovery::{Discovered, Document, NotRecognized, OtherWay, bundled, is_allowed, recognize};
pub use door::{
    Account, Answered, Event, EventKind, IdentityProvider, NewAccount, Preparation, ProviderError, Voided, WhichSecret,
};
pub use keys::{Expected, Identity, Keys, TokenRefused, digest_of_keys};
pub use plan::{
    ADMINISTRATION_CLIENT, ADMINISTRATION_PERMISSIONS, CONSOLE_CLIENT, Client, Interface, Plan, SETUP_PERSON,
    TOKEN_MINUTES, console_client, token_minutes,
};
pub use pocket_id::{PocketId, PocketIdPreparation, SecretSource, Way};
pub use secret::Secret;
pub use settings::{RELEASE, Settings, declared, undecided};
pub use sign_in::{Attempt, Granted, RelyingParty, Renewal, Send, SignInError};
pub use simulated::{ProviderCopy, ProviderFault, SimulatedProvider};
