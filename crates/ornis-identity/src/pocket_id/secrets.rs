//! The secrets of the clients of Pocket ID (IDP-4.8, SEC-5.1). A client may have several, which it lists from the earliest
//! to the latest, and each of them works: so a rotation adds the new one before it takes the earlier one away.

use super::preparation::{CLIENTS, PocketIdPreparation};
use super::way::read;
use crate::door::{Answered, ProviderError, WhichSecret};
use crate::encoding::{form, percent_encode};
use crate::exchange::Request;
use crate::secret::Secret;
use serde::Deserialize;
use serde_json::json;

/// A code that never was: with the right secret, only the code is refused.
const NO_CODE: &str = "ornis-test-of-the-secret-of-this-client";

/// A secret of a client, without its value.
#[derive(Deserialize)]
struct KeptSecret {
    id: String,
}

/// Why a request of a token was refused (RFC 6749, 5.2).
#[derive(Deserialize)]
struct Refused {
    error: String,
}

fn secrets_of(client: &str) -> String {
    format!("{CLIENTS}/{}/secrets", percent_encode(client))
}

impl PocketIdPreparation {
    fn secrets(&self, client: &str) -> Answered<Vec<KeptSecret>> {
        read(&self.call("GET", &secrets_of(client), None)?)
    }

    fn remove_secret(&self, client: &str, kept: &KeptSecret) -> Answered<()> {
        let target = format!("{}/{}", secrets_of(client), percent_encode(&kept.id));
        match self.call("DELETE", &target, None) {
            Ok(_) | Err(ProviderError::Missing) => Ok(()),
            Err(error) => Err(error),
        }
    }

    /// Give `client` exactly the secret `secret`. The new one is there before the others go.
    pub(super) fn secret(&self, client: &str, secret: &Secret) -> Answered<()> {
        self.add_one(client, secret)?;
        self.keep_one(client, WhichSecret::Latest)
    }

    /// Give `client` the secret `secret` beside its latest one. What cuts left goes first, because a client may have only a
    /// few.
    pub(super) fn add_one(&self, client: &str, secret: &Secret) -> Answered<()> {
        self.keep_one(client, WhichSecret::Latest)?;
        let body = json!({ "secret": secret.expose() });
        self.call("POST", &secrets_of(client), Some(&body)).map(drop)
    }

    /// Take every secret of `client` away but one.
    pub(super) fn keep_one(&self, client: &str, kept: WhichSecret) -> Answered<()> {
        let known = self.secrets(client)?;
        let others = match kept {
            WhichSecret::Earliest => known.split_first().map(|(_, others)| others),
            WhichSecret::Latest => known.split_last().map(|(_, others)| others),
        };
        let mut others = others.unwrap_or_default().iter();
        others.try_for_each(|other| self.remove_secret(client, other))
    }

    /// Whether the provider takes `secret` as that of `client`.
    pub(super) fn takes(&self, client: &str, secret: &Secret) -> Answered<bool> {
        let fields = form(&[
            ("grant_type", "authorization_code"),
            ("code", NO_CODE),
            ("code_verifier", NO_CODE),
            ("client_id", client),
            ("client_secret", secret.expose()),
        ]);
        let mut request = Request {
            method: "POST".to_owned(),
            target: "/api/oidc/token".to_owned(),
            ..Request::default()
        }
        .header("content-type", "application/x-www-form-urlencoded");
        request.body = fields.into_bytes();
        let answer = self.way.send(&request)?;
        let refused: Refused = read(&answer)?;
        match refused.error.as_str() {
            "invalid_client" => Ok(false),
            // The client was taken, and its code was not.
            "invalid_grant" | "unauthorized_client" => Ok(true),
            _ => Err(ProviderError::Unintelligible),
        }
    }
}
