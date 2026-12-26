//! What a preparation writes in the bundled provider (IDP-4.4, IDP-4.8, IDP-7).

use crate::secret::Secret;
use ornis_access::{Clients, Scope};

/// The client of `ornis` itself (IDP-4.8).
pub const ADMINISTRATION_CLIENT: &str = "ornis-administration";
/// The client of the console (IDP-7.1).
pub const CONSOLE_CLIENT: &str = "ornis-console";
/// The person that closes the page of the first administrator (IDP-4.10).
pub const SETUP_PERSON: &str = "ornis-setup";
/// The only permissions of [`ADMINISTRATION_CLIENT`].
pub const ADMINISTRATION_PERMISSIONS: [&str; 5] = [
    "users:read",
    "users:write",
    "users:login-codes",
    "groups:read",
    "audit-logs:read",
];
/// The most minutes that an access token lives (ACS-4.1).
pub const TOKEN_MINUTES: u64 = 5;

/// The minutes that an access token lives, for a lifetime of so many seconds (`access.token_lifetime_seconds`):
/// the provider counts whole minutes, and one never lives longer than was asked.
pub fn token_minutes(seconds: u32) -> u64 {
    (u64::from(seconds) / 60).clamp(1, TOKEN_MINUTES)
}

/// A module that receives tokens of the persons (IDP-7.5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Interface {
    /// Its name.
    pub name: String,
    /// Its address, which the authorization request names with `resource`, without a final `/` (IDP-7.4).
    pub resource: String,
    /// The scopes that it has.
    pub scopes: Vec<Scope>,
}

/// A client of the installation (IDP-7.1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Client {
    /// Its identifier.
    pub identifier: String,
    /// The addresses where the provider sends the person back, compared byte for byte.
    pub returns: Vec<String>,
    /// The addresses where the person goes after it signs out.
    pub sign_out_returns: Vec<String>,
    /// Where the module takes the notice that a session ended (IDP-7.8).
    pub sign_out_notice: Option<String>,
    /// Its secret, for a module that takes one.
    pub secret: Option<Secret>,
    /// The interface whose tokens it may ask for, by its address.
    pub interface: Option<String>,
    /// The scopes that it asks for there: no token of it carries another (ACS-1.11).
    pub scopes: Vec<Scope>,
    /// Whether it renews its tokens while nobody looks (M10).
    pub offline_access: bool,
}

/// Everything that a preparation writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// The secret of [`ADMINISTRATION_CLIENT`], already kept: a cut never leaves a client whose secret
    /// nobody has.
    pub administration_secret: Secret,
    /// The minutes that an access token lives.
    pub token_minutes: u64,
    /// The interfaces.
    pub interfaces: Vec<Interface>,
    /// The clients, that of the console among them.
    pub clients: Vec<Client>,
}

impl Plan {
    /// The clients that the groups of `ornis` may use, and no other group, with what each asks for.
    pub fn asked(&self) -> Clients {
        let clients = self.clients.iter();
        Clients::new(clients.map(|client| (client.identifier.clone(), client.scopes.clone())))
    }
}

/// The client of the console, whose name is `console`, an address without a final `/` (NET-4.1).
pub fn console_client(console: &str) -> Client {
    Client {
        identifier: CONSOLE_CLIENT.to_owned(),
        returns: vec![format!("{console}/signed-in")],
        sign_out_returns: vec![format!("{console}/")],
        sign_out_notice: None,
        secret: None,
        interface: None,
        scopes: Vec::new(),
        offline_access: false,
    }
}
