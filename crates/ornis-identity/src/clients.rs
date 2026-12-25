//! The clients of a company provider (IDP-7.2): the values that its administrator has to create, and the test
//! of each client before the assistant goes on.

use crate::discovery::{Discovered, path_of};
use crate::encoding::{code_challenge, form, percent_encode, query_value};
use crate::exchange::{Answer, AnyProvider, NoAnswer, Request};
use crate::plan::Client;
use crate::secret::Secret;
use crate::sign_in::posted;
use ornis_configuration::HttpsAddress;
use ornis_findings::Code;
use std::fmt;
use std::net::IpAddr;

/// A value that the administrator of the company creates in its provider for one client.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Required {
    /// The kind of application: a public one, or one with a secret.
    Kind {
        /// Whether it has a secret.
        has_secret: bool,
    },
    /// The authorization code flow with PKCE, method S256.
    CodeWithPkce,
    /// This redirect address, byte for byte.
    Return(String),
    /// This address after the sign-out.
    SignOutReturn(String),
    /// This address for the notice that a session ended (IDP-7.8).
    SignOutNotice(String),
    /// The scope that gives refresh tokens (M10).
    OfflineAccess,
    /// The claim with the groups of the person, in the ID token (ACS-2.3).
    GroupsClaim(String),
}

/// Every value of `client`, in the order in which it is asked. `refreshes` says that the module works while
/// nobody looks.
pub fn checklist(client: &Client, refreshes: bool, groups_claim: &str) -> Vec<Required> {
    let mut required = vec![
        Required::Kind {
            has_secret: client.secret.is_some(),
        },
        Required::CodeWithPkce,
    ];
    required.extend(client.returns.iter().cloned().map(Required::Return));
    required.extend(client.sign_out_returns.iter().cloned().map(Required::SignOutReturn));
    required.extend(client.sign_out_notice.iter().cloned().map(Required::SignOutNotice));
    if refreshes {
        required.push(Required::OfflineAccess);
    }
    required.push(Required::GroupsClaim(groups_claim.to_owned()));
    required
}

/// The test sign-in of a client failed: the checklist is shown again (IDP-7.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClientFailed {
    /// The provider does not know the client with that redirect address.
    Unknown,
    /// It does not take its secret.
    Secret,
    /// It did not answer: nothing is known of the client.
    Unreachable,
}

impl ClientFailed {
    /// Its code.
    pub const fn code(self) -> Code {
        Code::ClientFailed
    }
}

impl fmt::Display for ClientFailed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Unknown => "the provider does not know the client with that address",
            Self::Secret => "the provider does not take the secret of the client",
            Self::Unreachable => "the provider does not answer",
        })
    }
}

impl std::error::Error for ClientFailed {}

/// The errors with which a provider answers a request without a page (OpenID Connect Core, 3.1.2.6): the
/// client and its address are right, and only a person is missing.
const NEEDS_A_PERSON: [&str; 4] = [
    "login_required",
    "interaction_required",
    "consent_required",
    "account_selection_required",
];
/// The texts of the test: nobody receives a code with them.
const TEST: &str = "ornis-test-of-the-client-of-this-installation";

/// Sends a request to the host of an address.
type Ask<'a> = &'a dyn Fn(&HttpsAddress, &Request) -> Result<Answer, ClientFailed>;

/// Try the sign-in of the client whose identifier in `provider` is `identifier`, without a person: the provider
/// sends a browser back only to an address that it knows, and says there that a person is missing. Then its
/// secret is tried with a code that never was.
pub fn test_client(
    network: &dyn AnyProvider,
    provider: &Discovered,
    (identifier, secret): (&str, Option<&Secret>),
    returns: &str,
    condition: &(dyn Fn(IpAddr) -> bool + Sync),
) -> Result<(), ClientFailed> {
    let ask = |address: &HttpsAddress, request: &Request| {
        let answer = network.exchange(address, condition, request);
        answer.map_err(|_: NoAnswer| ClientFailed::Unreachable)
    };
    test_address(&ask, provider, identifier, returns)?;
    secret.map_or(Ok(()), |secret| {
        test_secret(&ask, provider, (identifier, secret), returns)
    })
}

/// Whether `provider` knows the client `identifier` with the address `returns`.
fn test_address(ask: Ask<'_>, provider: &Discovered, identifier: &str, returns: &str) -> Result<(), ClientFailed> {
    let (page, own_query) = provider
        .authorization
        .split_once('?')
        .unwrap_or((&provider.authorization, ""));
    let page = HttpsAddress::parse(page).ok_or(ClientFailed::Unreachable)?;
    let query = form(&[
        ("response_type", "code"),
        ("client_id", identifier),
        ("redirect_uri", returns),
        ("scope", "openid"),
        ("state", TEST),
        ("nonce", TEST),
        ("prompt", "none"),
        ("code_challenge", &code_challenge(TEST)),
        ("code_challenge_method", "S256"),
    ]);
    let separator = if own_query.is_empty() { "" } else { "&" };
    let request = Request {
        method: "GET".to_owned(),
        target: format!("{}?{own_query}{separator}{query}", path_of(&page)),
        ..Request::default()
    };
    let answer = ask(&page, &request)?;
    comes_back(&answer, returns).then_some(()).ok_or(ClientFailed::Unknown)
}

/// Whether `provider` takes the secret of the client.
fn test_secret(
    ask: Ask<'_>,
    provider: &Discovered,
    (identifier, secret): (&str, &Secret),
    returns: &str,
) -> Result<(), ClientFailed> {
    let fields = [
        ("grant_type", "authorization_code"),
        ("code", TEST),
        ("redirect_uri", returns),
        ("code_verifier", TEST),
    ];
    // The form that every provider takes (RFC 6749, 2.3.1).
    let pair = format!("{}:{}", percent_encode(identifier), percent_encode(secret.expose()));
    let request = posted(&provider.token, &fields).header(
        "authorization",
        &format!("Basic {}", crate::encoding::base64(pair.as_bytes())),
    );
    let answer = ask(&provider.token, &request)?;
    let error = serde_json::from_slice::<serde_json::Value>(&answer.body).ok();
    let error = error.and_then(|body| body.get("error")?.as_str().map(str::to_owned));
    match (answer.status, error.as_deref()) {
        // The client was taken, and its code was not.
        (400, Some("invalid_grant")) => Ok(()),
        (500..=599, _) => Err(ClientFailed::Unreachable),
        _ => Err(ClientFailed::Secret),
    }
}

/// Whether `answer` sends the browser to exactly `returns`, saying that only a person is missing.
fn comes_back(answer: &Answer, returns: &str) -> bool {
    let Some(location) = answer
        .header("location")
        .filter(|_| (300..400).contains(&answer.status))
    else {
        return false;
    };
    let Some((address, query)) = location.split_once('?') else {
        return false;
    };
    let error = query_value(query, "error");
    let is_missing = error.is_some_and(|error| NEEDS_A_PERSON.contains(&error.as_str()));
    address == returns && is_missing && query_value(query, "state").as_deref() == Some(TEST)
}
