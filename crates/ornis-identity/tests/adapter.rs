//! What the adapter of Pocket ID does with a provider that is busy, wrong or hostile, and the settings that it
//! gives to it (IDP-4.4, IDP-4.7, IDP-4.8).
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

use ornis_access::Subject;
use ornis_clock::ManualClock;
use ornis_identity::exchange::{Answer, LocalProvider, NoAnswer, Request};
use ornis_identity::{EventKind, IdentityProvider, PocketId, ProviderError, Secret, Settings, Voided, Way, undecided};
use std::collections::{BTreeMap, BTreeSet};
use std::net::{IpAddr, Ipv4Addr};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

const ISSUER: &str = "https://office-id.local:8443";
const START: u64 = 1_800_000_000;

type Script = dyn Fn(&Request, usize) -> Result<Answer, NoAnswer> + Send + Sync;

/// A provider that answers what a test says: the request and how many came before it.
struct Scripted {
    script: Box<Script>,
    seen: Mutex<Vec<Request>>,
}

impl LocalProvider for Scripted {
    fn exchange(&self, request: &Request) -> Result<Answer, NoAnswer> {
        let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        seen.push(request.clone());
        if request.target == "/api/oidc/token" {
            return said(200, r#"{"access_token":"a-token-of-ornis","expires_in":300}"#);
        }
        let before = seen.iter().filter(|sent| sent.target != "/api/oidc/token").count() - 1;
        (self.script)(request, before)
    }
}

fn said(status: u16, body: &str) -> Result<Answer, NoAnswer> {
    Ok(Answer {
        status,
        headers: Vec::new(),
        body: body.as_bytes().to_vec(),
    })
}

fn door(
    script: impl Fn(&Request, usize) -> Result<Answer, NoAnswer> + Send + Sync + 'static,
) -> (PocketId, Arc<Scripted>, ManualClock) {
    let provider = Arc::new(Scripted {
        script: Box::new(script),
        seen: Mutex::default(),
    });
    let clock = ManualClock::at(SystemTime::UNIX_EPOCH + Duration::from_secs(START));
    let way = Way::new(provider.clone(), ISSUER).waiting(Duration::ZERO);
    let secret = Secret::new("the-secret-of-ornis");
    (PocketId::new(way, secret, Arc::new(clock.clone())), provider, clock)
}

fn targets(provider: &Scripted) -> Vec<String> {
    let seen = provider.seen.lock().unwrap_or_else(PoisonError::into_inner);
    seen.iter().map(|sent| format!("{sent:?}")).collect()
}

fn subject() -> Subject {
    "a/../../clients?x=1#y".to_owned().try_into().expect("a subject")
}

const USER: &str =
    r#"{"id":"one","username":"one","isAdmin":false,"disabled":false,"customClaims": [], "userGroups":[]}"#;

#[test]
fn idp_4_4_a_busy_provider_is_asked_again_and_then_nothing_is_known() {
    for status in [429, 500, 502, 503] {
        let (one, provider, _) = door(move |_, before| said(if before < 3 { status } else { 200 }, "[]"));
        assert_eq!(one.passkeys(&subject()), Ok(Vec::new()), "{status}");
        assert_eq!(targets(&provider).len(), 5, "the token, and four times");
        let (always, _, _) = door(move |_, _| said(status, "[]"));
        assert_eq!(always.passkeys(&subject()), Err(ProviderError::Unreachable), "{status}");
        assert_eq!(always.is_closed(), Err(ProviderError::Unreachable));
    }
    let (silent, provider, _) = door(|_, _| Err(NoAnswer::Silent));
    assert_eq!(
        silent.remove(&subject()),
        Err(ProviderError::Unreachable),
        "silence is not a removal"
    );
    assert_eq!(
        targets(&provider).len(),
        2,
        "one that does not answer is not asked again at once"
    );
}

#[test]
fn idp_4_4_an_answer_that_is_not_what_the_call_gives_is_no_answer() {
    for body in [
        "",
        "<html>",
        "null",
        "[]",
        "{}",
        r#"{"data":[{}],"pagination":{"totalPages":1}}"#,
        "[[[[",
    ] {
        let owned = body.to_owned();
        let (one, _, _) = door(move |_, _| said(200, &owned));
        assert_eq!(one.accounts(), Err(ProviderError::Unintelligible), "{body}");
        assert_eq!(one.account(&subject()), Err(ProviderError::Unintelligible), "{body}");
        assert_eq!(
            one.scopes(&subject(), "ceyx"),
            Err(ProviderError::Unintelligible),
            "{body}"
        );
    }
    let (long, _, _) = door(|_, _| Err(NoAnswer::TooLong));
    assert_eq!(long.accounts(), Err(ProviderError::Unintelligible));
}

#[test]
fn idp_4_4_a_list_without_end_ends() {
    let page = format!(r#"{{"data":[{USER}],"pagination":{{"totalPages":9999999}}}}"#);
    let (one, provider, _) = door(move |_, _| said(200, &page));
    assert_eq!(one.accounts(), Err(ProviderError::Unintelligible));
    assert_eq!(targets(&provider).len(), 1_001);
}

/// A change that the provider does not allow answers 200 and changes nothing: the value is compared.
#[test]
fn idp_4_8_a_change_that_did_not_happen_is_refused_whatever_its_status() {
    let (one, _, _) = door(|_, _| said(200, USER));
    assert_eq!(one.set_active(&subject(), false), Err(ProviderError::Refused(200)));
    assert_eq!(one.set_active(&subject(), true), Ok(()));
    let groups = r#"{"data":[{"id":"g","name":"ornis-reader"}],"pagination":{"totalPages":1}}"#;
    let (two, _, _) = door(move |sent, _| said(200, if sent.method == "GET" { groups } else { USER }));
    assert_eq!(
        two.set_groups(&subject(), &["ornis-reader".to_owned()]),
        Err(ProviderError::Refused(200))
    );
    assert_eq!(
        two.set_groups(&subject(), &["never".to_owned()]),
        Err(ProviderError::Missing)
    );
    assert_eq!(two.set_groups(&subject(), &[]), Ok(()));
}

#[test]
fn idp_4_8_an_identifier_never_leaves_its_place_in_the_address() {
    let (one, provider, _) = door(|_, _| said(204, ""));
    one.remove(&subject()).expect("removed");
    one.remove_passkey(&subject(), "../../x").expect("removed");
    let targets = targets(&provider);
    assert_eq!(targets[1], "DELETE /api/admin/users/a%2F..%2F..%2Fclients%3Fx%3D1%23y");
    assert!(
        targets[2].ends_with("/webauthn-credentials/..%2F..%2Fx"),
        "{}",
        targets[2]
    );
}

#[test]
fn idp_4_8_the_token_is_renewed_before_its_end_and_when_it_is_refused() {
    let (one, provider, clock) = door(|_, before| said(if before == 2 { 401 } else { 200 }, "[]"));
    let tokens = |provider: &Scripted| targets(provider).iter().filter(|sent| sent.ends_with("/token")).count();
    one.passkeys(&subject()).expect("an answer");
    clock.advance(Duration::from_secs(239));
    one.passkeys(&subject()).expect("an answer");
    assert_eq!(tokens(&provider), 1);
    one.passkeys(&subject()).expect("the refused one is asked again");
    assert_eq!(tokens(&provider), 2);
    clock.advance(Duration::from_secs(240));
    one.passkeys(&subject()).expect("an answer");
    assert_eq!(tokens(&provider), 3);
    let seen = provider.seen.lock().unwrap_or_else(PoisonError::into_inner);
    let body = String::from_utf8_lossy(&seen[0].body).into_owned();
    assert!(
        body.contains("scope=users%3Aread%20users%3Awrite%20users%3Alogin-codes%20groups%3Aread%20audit-logs%3Aread")
    );
    assert!(body.contains("resource=https%3A%2F%2Foffice-id.local%3A8443%2Fapi") && !body.contains("groups%3Awrite"));
}

#[test]
fn idp_8_5_a_code_is_voided_by_using_it_and_ending_its_session() {
    let (one, provider, _) = door(|sent, _| {
        let mut answer = said(if sent.target.contains("logout") { 204 } else { 200 }, "{}").expect("an answer");
        for cookie in [
            "__Host-session_token=opened; Path=/; Secure",
            "__Host-known_browser=b; Path=/",
        ] {
            answer.headers.push(("set-cookie".to_owned(), cookie.to_owned()));
        }
        Ok(answer)
    });
    assert_eq!(one.void_code(&Secret::new("abcdef")), Ok(Voided::Done));
    let seen = provider.seen.lock().unwrap_or_else(PoisonError::into_inner);
    let ends = seen.last().expect("the end of the session");
    assert_eq!(ends.target, "/api/webauthn/logout");
    assert!(ends.headers.contains(&(
        "cookie".to_owned(),
        "__Host-session_token=opened; __Host-known_browser=b".to_owned()
    )));
}

#[test]
fn idp_4_11_the_log_is_read_only_as_far_as_it_is_new() {
    let entry =
        |second: u64| format!(r#"{{"id":"e{second}","createdAt":"2027-01-15T08:00:{second:02}Z","userID":"one"}}"#);
    let (one, provider, _) = door(move |sent, _| {
        let page = if sent.target.contains("page]=1&") {
            [entry(40), entry(30)]
        } else {
            [entry(20), entry(10)]
        };
        said(
            200,
            &format!(r#"{{"data":[{}],"pagination":{{"totalPages":50}}}}"#, page.join(",")),
        )
    });
    let since = SystemTime::UNIX_EPOCH + Duration::from_secs(START + 20);
    let events = one.events(EventKind::PasskeyAdded, since).expect("the events");
    let identifiers: Vec<_> = events.iter().map(|event| event.identifier.as_str()).collect();
    assert_eq!(identifiers, ["e40", "e30", "e20"], "that second included");
    assert_eq!(targets(&provider).len(), 3, "the token and two pages");
}

/// ENG-1.15: nothing that is written for a person or a log shows a secret.
#[test]
fn eng_1_15_no_debug_form_shows_a_secret() {
    let secret = Secret::new("the-secret-of-ornis");
    let request = Request {
        method: "POST".to_owned(),
        target: "/lc/x?token=hidden".to_owned(),
        body: b"hidden".to_vec(),
        ..Request::default()
    }
    .header("authorization", "Bearer hidden");
    let answer = Answer {
        status: 200,
        headers: vec![("set-cookie".to_owned(), "hidden".to_owned())],
        body: b"hidden".to_vec(),
    };
    let shown = format!("{secret:?} {request:?} {answer:?}");
    assert_eq!(shown, "Secret(..) POST /lc/x Answer(200)");
}

fn settings(notified: &[&str], key: Option<&Path>) -> BTreeMap<String, String> {
    let settings = Settings {
        address: ISSUER,
        listens_on: IpAddr::V4(Ipv4Addr::LOCALHOST),
        port: 8443,
        own_port: 40_123,
        notified: notified.iter().map(|name| (*name).to_owned()).collect(),
        state: Path::new("state"),
        encryption_key: Path::new("secrets/encryption-key"),
        certificate: Path::new("secrets/certificate"),
        certificate_key: Path::new("secrets/certificate-key"),
        roots: Some(Path::new("secrets/root")),
        preparation_key: key,
        images: Some(Path::new("configuration")),
    };
    settings.environment()
}

/// The table of IDP-4.7, read from the specification: each row is what the service receives.
#[test]
fn idp_4_7_the_settings_are_those_of_the_table() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/behavior/identity-provider.md");
    let text = std::fs::read_to_string(path).expect("the specification");
    let environment = settings(&["office.local"], None);
    let mut fixed = 0;
    for row in text
        .lines()
        .skip_while(|line| !line.starts_with("| Setting | Value |"))
        .skip(2)
    {
        let Some(cells) = row.strip_prefix("| ") else { break };
        let mut cells = cells.split(" | ");
        let (names, values) = (cells.next().expect("the names"), cells.next().expect("the values"));
        let quoted = |cell: &str| -> Vec<String> { cell.split('`').skip(1).step_by(2).map(str::to_owned).collect() };
        // Those of a release and of an installation are in words, not in the form of a value.
        let values = if values.starts_with('`') {
            quoted(values)
        } else {
            Vec::new()
        };
        let names = quoted(names);
        for (number, name) in names.iter().enumerate().filter(|(_, name)| !name.contains('…')) {
            assert!(environment.contains_key(name), "{name}");
            if let Some(value) = values.get(number).or(values.last()) {
                assert_eq!(environment[name], *value, "{name}");
                fixed += 1;
            }
        }
    }
    assert!(fixed >= 20, "{fixed} rows of the table were compared");
    assert_eq!(environment["APP_NAME"], "Ornis");
    for never in [
        "STATIC_API_KEY",
        "STATIC_API_KEY_FILE",
        "MAXMIND_LICENSE_KEY",
        "AUDIT_LOG_STREAM_URL",
    ] {
        assert!(!environment.contains_key(never), "{never}");
    }
}

#[test]
fn idp_4_7_only_the_exact_names_of_the_modules_are_notified_and_nothing_else_is_reached() {
    let outbound = |environment: &BTreeMap<String, String>| -> BTreeSet<String> {
        let hosts = environment
            .iter()
            .filter(|(name, _)| name.starts_with("OUTBOUND_ALLOWED_HOSTS_"));
        hosts.map(|(_, value)| value.clone()).collect()
    };
    let none = settings(&[], None);
    assert_eq!(outbound(&none), BTreeSet::from(["none".to_owned()]));
    let two = settings(&["office.local", "n.office.local"], None);
    assert_eq!(
        two["OUTBOUND_ALLOWED_HOSTS_BACKCHANNEL_LOGOUT"],
        "n.office.local,office.local"
    );
    assert_eq!(outbound(&two).len(), 2);
}

#[test]
fn idp_4_4_the_administration_key_is_given_only_in_a_preparation() {
    let key = settings(&[], Some(Path::new("secrets/preparation-key")));
    assert_eq!(key["STATIC_API_KEY_FILE"], "secrets/preparation-key");
    assert_eq!(key["HOST"], "127.0.0.1");
}

/// The color of the brand is that of the design tokens (IDP-3.2, ENG-1.12).
#[test]
fn idp_3_2_the_brand_is_that_of_ornis() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../console/tokens/ceyx.design_tokens.json");
    let tokens: serde_json::Value = serde_json::from_slice(&std::fs::read(path).expect("the tokens")).expect("JSON");
    let color = tokens["light"]["color"]["action"]["$value"]["hex"]
        .as_str()
        .expect("a color");
    let appearance: serde_json::Value = serde_json::from_str(&settings(&[], None)["APPEARANCE"]).expect("JSON");
    assert_eq!(appearance["primary"], color);
    // The ground is that of the page, in both themes, and the form is a card on it.
    for theme in ["light", "dark"] {
        let token = |name: &str| tokens[theme]["color"][name]["$value"]["hex"].clone();
        let surfaces = &appearance["surfaces"][theme];
        let ground = token("surface-sunken");
        assert_eq!((&surfaces["background"], &surfaces["sidebar"]), (&ground, &ground));
        assert_eq!(surfaces["surface"], token("surface"));
    }
    let environment = settings(&[], None);
    for image in ornis_identity::IMAGES {
        let expected = Path::new("configuration").join(image.file).display().to_string();
        assert_eq!(environment[image.setting], expected);
        let drawn = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../spec/behavior/brand")
            .join(image.file);
        if image.setting == "BACKGROUND_IMAGE_PATH" {
            assert!(!drawn.exists(), "no picture of the brand");
        } else {
            assert_eq!(std::fs::read(drawn).expect("the brand"), image.content);
        }
    }
}

/// Case 5d: a setting or an optional part that nobody decided about is named.
#[test]
fn idp_4_7_case_5d_a_release_with_one_more_setting_is_not_admitted() {
    let release = |more: &str, parts: &str| {
        let text = format!(
            "\0json:\"a\" env:\"APP_URL\" options\0env:\"STATIC_API_KEY\"\0{more}\0\
             Optional features whose pages the admin UI shows, out of ldap, {parts}scim and claimMappings, replacing the\0"
        );
        undecided(text.as_bytes()).into_iter().collect::<Vec<_>>()
    };
    assert_eq!(release("", ""), Vec::<String>::new());
    assert_eq!(release("env:\"PASSWORDS_ENABLED\"", ""), ["PASSWORDS_ENABLED"]);
    assert_eq!(release("", "remoteShell, "), ["remoteShell"]);
}
