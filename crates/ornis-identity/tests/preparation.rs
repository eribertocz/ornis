//! What a preparation writes in the bundled provider, call by call (IDP-4.4, IDP-4.8, IDP-4.10, IDP-7).
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

#[path = "../../../tests/identity/conformance.rs"]
#[allow(dead_code, reason = "only its plan is used here")]
mod conformance;

use ornis_identity::exchange::{Answer, LocalProvider, NoAnswer, Request};
use ornis_identity::{PocketIdPreparation, Preparation, Secret, Way};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

const ISSUER: &str = "https://office-id.local:8443";

/// One call: its method, its path and its body.
type Call = (String, String, Value);

/// A provider that has nothing yet and takes everything.
#[derive(Default)]
struct Empty {
    seen: Mutex<Vec<Call>>,
}

impl LocalProvider for Empty {
    fn exchange(&self, request: &Request) -> Result<Answer, NoAnswer> {
        assert!(
            request
                .headers
                .contains(&("x-api-key".to_owned(), "the-key".to_owned()))
        );
        let path = request.target.split('?').next().unwrap_or_default().to_owned();
        let body: Value = serde_json::from_slice(&request.body).unwrap_or(Value::Null);
        let (status, answer) = match (request.method.as_str(), path.as_str()) {
            ("GET", "/api/admin/apis") => {
                let own = permissions_of_ornis();
                let own = json!({ "id": "own", "resource": format!("{ISSUER}/api"), "permissions": own });
                (200, json!({ "data": [own], "pagination": { "totalPages": 1 } }))
            }
            ("GET", path) if path.ends_with("/secrets") => (200, json!([])),
            ("GET", _) => (200, json!({ "data": [], "pagination": { "totalPages": 0 } })),
            ("PATCH", _) => (404, json!({ "error": "not found" })),
            ("PUT", path) if path.ends_with("/permissions") => {
                let given = body["permissions"].as_array().expect("a list");
                let given: Vec<Value> = given
                    .iter()
                    .map(|one| json!({ "id": one["key"], "key": one["key"] }))
                    .collect();
                (
                    200,
                    json!({ "id": "made", "resource": "https://accipiter.office.example", "permissions": given }),
                )
            }
            _ => (
                201,
                json!({ "id": body["name"], "name": body["name"], "resource": body["resource"] }),
            ),
        };
        let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        seen.push((request.method.clone(), path, body));
        Ok(Answer {
            status,
            headers: Vec::new(),
            body: answer.to_string().into_bytes(),
        })
    }
}

/// The permissions of the interface of the provider itself, some that `ornis` asks for and some that it must not.
fn permissions_of_ornis() -> Vec<Value> {
    let known = [
        "admin-access:write",
        "audit-logs:read",
        "clients:write",
        "config:read",
        "groups:read",
        "groups:write",
    ];
    let asked = ["users:read", "users:write", "users:login-codes"];
    // In the order in which `ornis` asks for them, so that a test compares lists.
    let keys = asked.into_iter().chain(["groups:read", "audit-logs:read"]).chain(known);
    let mut seen = std::collections::BTreeSet::new();
    let keys = keys.filter(|key| seen.insert(*key));
    keys.map(|key| json!({ "id": key, "key": key })).collect()
}

fn written() -> Vec<Call> {
    let provider = Arc::new(Empty::default());
    let way = Way::new(provider.clone(), ISSUER).waiting(Duration::ZERO);
    let preparation = PocketIdPreparation::new(way, Secret::new("the-key"));
    let plan = conformance::plan(Secret::new("the-secret-of-ornis"));
    preparation.prepare(&plan).expect("prepared");
    let seen = provider.seen.lock().unwrap_or_else(PoisonError::into_inner);
    seen.iter().filter(|(method, ..)| method != "GET").cloned().collect()
}

/// The body with which `path` was made or written, by the `name` that it gives.
fn body<'a>(calls: &'a [Call], method: &str, path: &str, name: &str) -> &'a Value {
    let found = calls.iter().find(|(m, p, body)| {
        m == method && p == path && (name.is_empty() || body["id"] == name || body["name"] == name)
    });
    assert!(found.is_some(), "{method} {path} {name}");
    &found.expect("just seen").2
}

/// Case 5g: until it is there, the first visitor owns the provider.
#[test]
fn idp_4_10_case_5g_the_first_write_closes_the_page_of_the_first_administrator() {
    let calls = written();
    let expected = json!({ "username": "ornis-setup", "firstName": "ornis-setup", "isAdmin": false, "disabled": true });
    assert_eq!(calls[0], ("POST".to_owned(), "/api/admin/users".to_owned(), expected));
}

/// Case 5h, as it is written; the real program refuses both in `tests/identity/`.
#[test]
fn idp_7_4_case_5h_every_client_asks_for_pkce_and_only_the_groups_of_ornis_use_it() {
    let calls = written();
    for name in ["ceyx", "nucifraga", "ornis-console"] {
        let client = body(&calls, "POST", "/api/admin/clients", name);
        let settings = [
            ("pkceEnabled", true),
            ("skipConsent", true),
            ("isGroupRestricted", true),
            ("deviceCodeEnabled", false),
        ];
        for (setting, value) in settings {
            assert_eq!(client[setting], value, "{name} {setting}");
        }
        assert_eq!(client["accessTokenDurationMinutes"], 4);
        let path = format!("/api/admin/clients/{name}/allowed-user-groups");
        let groups = body(&calls, "PUT", &path, "");
        assert_eq!(groups["userGroupIds"].as_array().map(Vec::len), Some(7), "{name}");
    }
    let ceyx = body(&calls, "POST", "/api/admin/clients", "ceyx");
    assert_eq!(
        ceyx["backchannelLogoutURL"],
        "https://office.example/backchannel-logout"
    );
    assert_eq!(
        (
            &ceyx["isPublic"],
            &body(&calls, "POST", "/api/admin/clients", "nucifraga")["isPublic"]
        ),
        (&json!(true), &json!(false))
    );
}

#[test]
fn idp_7_7_case_5k_acs_1_8_the_claims_travel_with_openid_each_in_its_token() {
    let calls = written();
    let policy = body(&calls, "POST", "/api/admin/claim-mapping-policies", "ornis");
    let mappings = policy["claimMappings"].as_array().expect("a list");
    let found: Vec<_> = mappings
        .iter()
        .map(|one| {
            (
                one["claimName"].as_str(),
                one["scope"].clone(),
                one["idToken"] == true,
                one["accessToken"] == true,
            )
        })
        .collect();
    let openid = json!(["openid"]);
    assert_eq!(
        found,
        [
            (Some("groups"), openid.clone(), true, false),
            (Some("ornis_scopes"), openid, false, true)
        ]
    );
    for name in ["ceyx", "nucifraga", "ornis-console"] {
        let client = body(&calls, "POST", "/api/admin/clients", name);
        assert_eq!(client["claimMappingPolicyId"], "ornis", "{name}");
    }
}

#[test]
fn idp_4_8_idp_7_5_ornis_and_a_module_have_only_their_permissions() {
    let calls = written();
    let own = body(&calls, "PUT", "/api/admin/apis/own/clients/ornis-administration", "");
    let expected = [
        "users:read",
        "users:write",
        "users:login-codes",
        "groups:read",
        "audit-logs:read",
    ];
    assert_eq!(own["clientPermissionIds"], json!(expected));
    assert_eq!(
        (&own["clientAccess"], &own["userDelegatedAccess"]),
        (&json!(true), &json!(false))
    );
    let ceyx = body(&calls, "PUT", "/api/admin/apis/made/clients/ceyx", "");
    assert_eq!(
        (&ceyx["clientAccess"], &ceyx["userDelegatedAccess"]),
        (&json!(false), &json!(true))
    );
    // Nobody else has access to an interface, and no client is one of an administrator.
    let accesses = calls
        .iter()
        .filter(|(_, path, _)| path.contains("/apis/") && path.contains("/clients/"));
    assert_eq!(accesses.count(), 2);
    assert!(!format!("{calls:?}").contains("admin-access"));
}
