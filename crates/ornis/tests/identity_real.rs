//! The door of the bundled provider against the real program (IDP-4, ARC-2.2), on Linux and Windows. It is
//! downloaded once and never started before its SHA-256 is the pinned one.
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

#[path = "../../../tests/identity/conformance.rs"]
mod conformance;
#[path = "support/real_provider.rs"]
mod real_provider;

use ornis_clock::{Clock, SystemClock};
use ornis_identity::{
    IdentityProvider, NewAccount, Preparation, ProviderError, Secret, declared, digest_of_keys, undecided,
};
use ornis_random::SystemRandomness;
use real_provider::{RealProvider, program};
use serde_json::json;
use std::time::Duration;

#[test]
#[ignore = "downloads and starts the real provider: `just system` and the job identity run it"]
fn arc_2_2_idp_4_4_the_real_provider_passes_the_suite_of_the_door() {
    let mut provider = RealProvider::new("identity-suite");
    let secret = Secret::draw(&SystemRandomness).expect("randomness");
    let plan = conformance::plan(secret.clone());
    provider.start(true);
    let setup = |provider: &RealProvider| provider.send("GET", "/api/signup/setup", None).status;
    assert_eq!(
        setup(&provider),
        204,
        "with nobody the first visitor would own it (IDP-4.10)"
    );
    conformance::a_preparation_can_run_again(&provider.preparation(), &plan);
    conformance::a_client_has_two_secrets_until_one_of_them_goes(&provider.preparation(), &plan);
    provider.stop();

    provider.start(false);
    assert_eq!(setup(&provider), 404);
    let refused = provider.preparation().prepare(&plan);
    assert!(
        matches!(refused, Err(ProviderError::Refused(401))),
        "its key ended: {refused:?}"
    );
    let door = provider.door(secret.clone());
    let enters = |code: &Secret| {
        let answer = provider.send(
            "POST",
            "/api/one-time-access-token",
            Some(&json!({ "token": code.expose() })),
        );
        answer.status == 200
    };
    let somebody = conformance::Person {
        enters: &enters,
        // Five tries at once and one more every ten seconds, for each source (IDP-8.5).
        rests: &|| std::thread::sleep(Duration::from_secs(31)),
    };
    conformance::passes(&door, &plan, &somebody, SystemClock.now());

    // Another secret opens nothing, and says so instead of giving nobody.
    let stranger = provider.door(Secret::new("not-the-secret-of-ornis"));
    assert!(matches!(stranger.accounts(), Err(ProviderError::Refused(401))));
    let log = provider.log();
    assert!(!log.is_empty() && !log.contains(secret.expose()) && !log.contains(provider.preparation_key.expose()));
}

/// The command that changes the signing key works only while the provider is stopped, and the keys that it publishes say
/// whether it did.
#[test]
#[ignore = "downloads and starts the real provider: `just system` and the job identity run it"]
fn sec_5_3_the_real_provider_publishes_another_key_after_its_command_and_only_then() {
    let mut provider = RealProvider::new("identity-key");
    let published = |provider: &RealProvider| {
        let answer = provider.send("GET", "/.well-known/jwks.json", None);
        digest_of_keys(&answer.body).expect("its keys")
    };
    let command = ["key-rotate", "--yes", "--discard-old-keys"];
    provider.start(true);
    let before = published(&provider);
    assert!(!provider.run(&command).status.success(), "it runs");
    provider.stop();
    provider.start(true);
    assert_eq!(published(&provider), before, "nothing changed");
    provider.stop();
    let changed = provider.run_stopped(&command);
    assert!(changed.status.success(), "{changed:?}");
    provider.start(true);
    assert_ne!(published(&provider), before);
}

/// Case 5m: the client of `ornis` cannot write what the preparation wrote, nor raise anybody.
#[test]
#[ignore = "downloads and starts the real provider: `just system` and the job identity run it"]
fn idp_4_8_a_door_that_stops_answering_is_never_an_answer() {
    let mut provider = RealProvider::new("identity-silent");
    let secret = Secret::draw(&SystemRandomness).expect("randomness");
    provider.start(true);
    provider
        .preparation()
        .prepare(&conformance::plan(secret.clone()))
        .expect("prepared");
    provider.stop();
    let door = provider.door(secret);
    let one = NewAccount {
        subject: "00000000-0000-4000-8000-000000000001"
            .to_owned()
            .try_into()
            .expect("a subject"),
        user_name: "invented".to_owned(),
        name: "Invented".to_owned(),
        mail: None,
    };
    assert_eq!(door.accounts(), Err(ProviderError::Unreachable));
    assert_eq!(door.account(&one.subject), Err(ProviderError::Unreachable));
    assert_eq!(door.create(&one), Err(ProviderError::Unreachable));
    assert_eq!(door.remove(&one.subject), Err(ProviderError::Unreachable));
    assert_eq!(door.is_closed(), Err(ProviderError::Unreachable));
    assert_eq!(
        door.login_code(&one.subject, Duration::from_secs(300)),
        Err(ProviderError::Unreachable)
    );
}

/// Case 5d, on the pinned program: every setting and optional part of it was decided.
#[test]
#[ignore = "downloads the real provider: `just system` and the job identity run it"]
fn idp_4_7_case_5d_every_setting_of_the_pinned_release_is_known() {
    let program = std::fs::read(program()).expect("the program");
    assert!(declared(&program) > 100, "its settings are found in it");
    assert_eq!(
        undecided(&program).into_iter().collect::<Vec<_>>(),
        Vec::<String>::new()
    );
}

/// The images are those of the brand, of the program itself (IDP-3.2, EXP-7.7).
#[test]
#[ignore = "downloads and starts the real provider: `just system` and the job identity run it"]
fn idp_3_2_exp_7_7_the_real_provider_shows_the_logo_of_ornis() {
    let mut provider = RealProvider::new("identity-brand");
    provider.start(false);
    for (setting, address) in [
        ("LOGO_LIGHT_PATH", "logo?light=true"),
        ("LOGO_DARK_PATH", "logo?light=false"),
        ("FAVICON_PATH", "favicon"),
        ("BACKGROUND_IMAGE_PATH", "background"),
    ] {
        let answer = provider.send("GET", &format!("/api/application-assets/{address}"), None);
        let image = ornis_identity::IMAGES
            .into_iter()
            .find(|image| image.setting == setting);
        assert_eq!(
            (answer.status, answer.body.as_slice()),
            (200, image.expect("an image").content),
            "{address}"
        );
    }
}
