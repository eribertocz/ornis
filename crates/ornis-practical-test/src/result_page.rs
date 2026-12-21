//! The page of the test client after a sign-in (PRT-3.4): `sub`, `auth_time`, `groups`, `scope`,
//! `expires_in` and `introspection`, under these names and with no other text.

use crate::oidc::id_token_claims;
use serde_json::Value;

/// What the page shows of one sign-in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SignIn {
    /// The subject of the ID token.
    pub sub: String,
    /// The time of the authentication in the ID token.
    pub auth_time: String,
    /// The groups of the ID token, in its order, separated by one space.
    pub groups: String,
    /// The scope of the access token.
    pub scope: String,
    /// The lifetime of the access token, in seconds.
    pub expires_in: String,
    /// `yes` when the introspection answered `active`, `no` otherwise (M13).
    pub introspection: String,
}

/// The text of a claim: a string as it is, a number in decimal, anything else empty.
fn claim_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        _ => String::new(),
    }
}

/// The lifetime of the access token in seconds: `exp` minus `iat` of the access token when it is
/// a JWT with both claims, the `expires_in` of the token answer `tokens` otherwise, which is the
/// time left.
fn lifetime(tokens: &Value) -> String {
    let claims = tokens["access_token"].as_str().and_then(id_token_claims);
    let from_claims = claims.and_then(|claims| {
        let issued = claims["iat"].as_i64()?;
        claims["exp"].as_i64()?.checked_sub(issued)
    });
    from_claims.map_or_else(|| claim_text(&tokens["expires_in"]), |seconds| seconds.to_string())
}

impl SignIn {
    /// What the token answer `tokens` gives, with the answer of the introspection.
    pub fn from_tokens(tokens: &Value, active: bool) -> Option<Self> {
        let claims = id_token_claims(tokens["id_token"].as_str()?)?;
        let groups = claims["groups"]
            .as_array()
            .map(|groups| groups.iter().map(claim_text).collect::<Vec<_>>().join(" "))
            .unwrap_or_default();
        Some(Self {
            sub: claim_text(&claims["sub"]),
            auth_time: claim_text(&claims["auth_time"]),
            groups,
            scope: claim_text(&tokens["scope"]),
            expires_in: lifetime(tokens),
            introspection: if active { "yes" } else { "no" }.to_owned(),
        })
    }

    /// The page: a list of the six names and their values.
    pub fn page(&self) -> String {
        let rows = [
            ("sub", &self.sub),
            ("auth_time", &self.auth_time),
            ("groups", &self.groups),
            ("scope", &self.scope),
            ("expires_in", &self.expires_in),
            ("introspection", &self.introspection),
        ];
        let mut page = String::from("<!doctype html><html><head><meta charset=\"utf-8\"></head><body><dl>");
        for (name, value) in rows {
            page.push_str(&format!("<dt>{name}</dt><dd id=\"{name}\">{}</dd>", escape(value)));
        }
        page.push_str("</dl></body></html>");
        page
    }
}

/// `text` safe inside HTML.
pub fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            other => escaped.push(other),
        }
    }
    escaped
}
