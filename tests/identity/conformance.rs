//! The suite that every implementation of the door of the identity provider passes (ARC-2.2): the one in
//! memory, and Pocket ID, started by `crates/ornis/tests/identity.rs`.

use ornis_access::{Assignment, ObservedScopes, Scope, Subject};
use ornis_identity::{
    ADMINISTRATION_CLIENT, CONSOLE_CLIENT, Client, EventKind, IdentityProvider, Interface, NewAccount, Plan,
    Preparation, ProviderError, SETUP_PERSON, Secret, Voided, WhichSecret, console_client,
};
use std::time::{Duration, SystemTime};

/// The invented installation of the suite.
pub fn plan(administration_secret: Secret) -> Plan {
    let accipiter = "https://accipiter.office.example".to_owned();
    let ceyx = Client {
        identifier: "ceyx".to_owned(),
        returns: vec!["https://office.example/signin/return".to_owned()],
        sign_out_returns: vec!["https://office.example/".to_owned()],
        sign_out_notice: Some("https://office.example/backchannel-logout".to_owned()),
        secret: None,
        interface: Some(accipiter.clone()),
        scopes: vec![Scope::Discover, Scope::Query],
        offline_access: true,
    };
    let nucifraga = Client {
        identifier: "nucifraga".to_owned(),
        returns: vec!["https://n.office.example/return".to_owned()],
        secret: Some(Secret::new("an-invented-secret-of-a-client")),
        sign_out_notice: None,
        interface: None,
        scopes: Vec::new(),
        offline_access: false,
        ..ceyx.clone()
    };
    Plan {
        administration_secret,
        token_minutes: 4,
        interfaces: vec![Interface {
            name: "Accipiter".to_owned(),
            resource: accipiter,
            scopes: Scope::ALL.to_vec(),
        }],
        clients: vec![ceyx, nucifraga, console_client("https://ornis.office.example")],
    }
}

/// A subject whose number is `number`, of the form that the provider gives.
fn subject(number: u32) -> Subject {
    Subject::try_from(format!("00000000-0000-4000-8000-{number:012}")).expect("a subject")
}

fn person(number: u32) -> NewAccount {
    NewAccount {
        subject: subject(number),
        user_name: format!("invented.{number}"),
        name: format!("Persona Número {number}"),
        mail: None,
    }
}

/// Everything that a preparation leaves (IDP-4.4, IDP-4.10), twice.
pub fn a_preparation_can_run_again(preparation: &dyn Preparation, plan: &Plan) {
    for run in 1..=2 {
        assert_eq!(preparation.close(), Ok(()), "run {run}");
        assert_eq!(preparation.prepare(plan), Ok(()), "run {run}");
    }
}

/// A rotation of the secrets of the clients of `plan` (SEC-5.3): the new one beside the earlier one, and then one alone.
pub fn a_client_has_two_secrets_until_one_of_them_goes(preparation: &dyn Preparation, plan: &Plan) {
    let of_modules = plan.clients.iter().filter_map(|client| {
        let secret = client.secret.clone()?;
        Some((client.identifier.as_str(), secret))
    });
    let clients = of_modules.chain([(ADMINISTRATION_CLIENT, plan.administration_secret.clone())]);
    for (client, earlier) in clients {
        let takes = |secret: &Secret| preparation.takes_secret(client, secret);
        let new = Secret::new(format!("another-invented-secret-of-{client}"));
        assert_eq!((takes(&earlier), takes(&new)), (Ok(true), Ok(false)), "{client}");
        for kept in [WhichSecret::Earliest, WhichSecret::Latest] {
            assert_eq!(preparation.add_secret(client, &new), Ok(()));
            assert_eq!((takes(&earlier), takes(&new)), (Ok(true), Ok(true)), "{client}");
            for _ in 0..2 {
                assert_eq!(preparation.keep_secret(client, kept), Ok(()));
            }
            let is_earliest = kept == WhichSecret::Earliest;
            assert_eq!(
                (takes(&earlier), takes(&new)),
                (Ok(is_earliest), Ok(!is_earliest)),
                "{client}"
            );
        }
        // As the plan says again, for the rest of the suite.
        assert_eq!(preparation.add_secret(client, &earlier), Ok(()));
        assert_eq!(preparation.keep_secret(client, WhichSecret::Latest), Ok(()));
    }
}

/// What a person does, outside the door.
pub struct Person<'a> {
    /// Use a login code as a browser does; whether a session was opened.
    pub enters: &'a dyn Fn(&Secret) -> bool,
    /// Wait until the provider lets one source try three codes more.
    pub rests: &'a dyn Fn(),
}

/// The whole suite on a provider that was prepared with `plan`.
pub fn passes(provider: &dyn IdentityProvider, plan: &Plan, somebody: &Person<'_>, now: SystemTime) {
    prepared(provider, plan);
    persons(provider);
    groups_and_scopes(provider, plan);
    codes(provider, somebody);
    passkeys_and_log(provider, now);
    more_than_a_page(provider);
}

fn prepared(provider: &dyn IdentityProvider, plan: &Plan) {
    assert_eq!(provider.is_closed(), Ok(true));
    assert_eq!(provider.accounts(), Ok(Vec::new()), "{SETUP_PERSON} is never shown");
    let groups = provider.groups().expect("the groups");
    assert_eq!(ornis_access::differing_groups(&groups, &plan.asked()), [], "{groups:?}");
    assert_eq!(
        groups.len(),
        Assignment::ALL.len(),
        "a second run makes no second group"
    );
    assert!(!plan.asked().identifiers().contains(ADMINISTRATION_CLIENT));
}

fn persons(provider: &dyn IdentityProvider) {
    let one = person(1);
    assert_eq!(provider.account(&one.subject), Ok(None));
    assert_eq!(provider.create(&one), Ok(()));
    // The same call again, as after a cut, makes nobody else.
    assert_eq!(provider.create(&one), Ok(()));
    let same_name = NewAccount {
        subject: subject(2),
        ..one.clone()
    };
    assert_eq!(provider.create(&same_name), Err(ProviderError::Refused(409)));
    let account = provider.account(&one.subject).expect("an answer").expect("the person");
    assert_eq!(
        (account.subject, account.user_name.as_str()),
        (one.subject.clone(), "invented.1")
    );
    assert!(!account.is_deactivated && !account.is_provider_administrator && account.groups.is_empty());
    assert_eq!(provider.accounts().map(|accounts| accounts.len()), Ok(1));

    assert_eq!(provider.set_active(&one.subject, false), Ok(()));
    let is_deactivated = || {
        provider
            .account(&one.subject)
            .map(|one| one.map(|one| one.is_deactivated))
    };
    assert_eq!(is_deactivated(), Ok(Some(true)));
    assert_eq!(provider.set_active(&one.subject, false), Ok(()), "again");
    assert_eq!(provider.set_active(&one.subject, true), Ok(()));
    assert_eq!(is_deactivated(), Ok(Some(false)));

    let nobody = subject(99);
    assert_eq!(provider.set_active(&nobody, false), Err(ProviderError::Missing));
    assert_eq!(provider.set_groups(&nobody, &[]), Err(ProviderError::Missing));
    assert_eq!(provider.end_sessions(&nobody), Ok(()));
    for _ in 0..2 {
        assert_eq!(provider.remove(&one.subject), Ok(()));
    }
    assert_eq!(provider.account(&one.subject), Ok(None));
}

/// Each token has the scopes of the role that its client asks for, and that of the console none (ACS-1.11).
fn groups_and_scopes(provider: &dyn IdentityProvider, plan: &Plan) {
    let clients = plan.asked();
    let one = person(3);
    provider.create(&one).expect("a person");
    let scopes = |client: &str| provider.scopes(&one.subject, client);
    assert_eq!(scopes("ceyx"), Ok(None), "in no group no client gives it a token");
    for assignment in Assignment::ALL {
        assert_eq!(provider.set_groups(&one.subject, &[assignment.group()]), Ok(()));
        for client in ["ceyx", "nucifraga", CONSOLE_CLIENT] {
            let expected = clients.scopes(client, assignment);
            assert_eq!(expected.is_some(), client == "ceyx");
            let expected = expected.map_or(ObservedScopes::Absent, ObservedScopes::Text);
            assert_eq!(scopes(client), Ok(Some(expected)), "{assignment} {client}");
        }
        let account = provider.account(&one.subject).expect("an answer").expect("the person");
        assert_eq!(account.groups, [assignment.group()]);
    }
    let two = [Assignment::Reader.group(), Assignment::Auditor.group()];
    provider.set_groups(&one.subject, &two).expect("two groups");
    assert_eq!(scopes("ceyx"), Ok(Some(ObservedScopes::Other)), "two values are a list");
    let unknown = provider.set_groups(&one.subject, &["never-made".to_owned()]);
    assert_eq!(unknown, Err(ProviderError::Missing));
    assert_eq!(provider.set_groups(&one.subject, &[]), Ok(()));
    assert_eq!(scopes("ceyx"), Ok(None));
}

fn codes(provider: &dyn IdentityProvider, somebody: &Person<'_>) {
    let enters = somebody.enters;
    let one = person(4);
    provider.create(&one).expect("a person");
    let code = || {
        let code = provider.login_code(&one.subject, Duration::from_secs(300));
        code.expect("a code")
    };
    let (used, second) = (code(), code());
    assert_ne!(used, second);
    assert!(enters(&used) && !enters(&used), "a code opens one session");
    assert_eq!(provider.void_code(&used), Ok(Voided::NotTaken));
    assert_eq!(provider.end_sessions(&one.subject), Ok(()));
    assert_eq!(
        provider.void_code(&second),
        Ok(Voided::Done),
        "a new code does not void the one before"
    );
    assert!(!enters(&second), "nobody uses it after");
    (somebody.rests)();
    let third = code();
    provider.set_active(&one.subject, false).expect("deactivated");
    assert_eq!(provider.void_code(&third), Ok(Voided::Deactivated));
    provider.set_active(&one.subject, true).expect("activated");
    assert_eq!(
        provider.void_code(&third),
        Ok(Voided::Done),
        "it works again once activated"
    );
    assert_eq!(provider.void_code(&third), Ok(Voided::NotTaken));
    assert_eq!(provider.end_session(&one.subject, "never-opened"), Ok(()));
}

fn passkeys_and_log(provider: &dyn IdentityProvider, now: SystemTime) {
    let one = person(4);
    assert_eq!(provider.passkeys(&one.subject), Ok(Vec::new()));
    let none = "00000000-0000-4000-8000-00000000abcd";
    assert_eq!(provider.remove_passkey(&one.subject, none), Ok(()));
    for kind in [EventKind::PasskeyAdded, EventKind::SignedIn] {
        assert_eq!(provider.events(kind, now - Duration::from_secs(3_600)), Ok(Vec::new()));
    }
}

fn more_than_a_page(provider: &dyn IdentityProvider) {
    let before = provider.accounts().expect("the persons").len();
    for number in 1_000..1_105 {
        assert_eq!(provider.create(&person(number)), Ok(()), "{number}");
    }
    let accounts = provider.accounts().expect("the persons");
    assert_eq!(accounts.len(), before + 105);
    let mut subjects: Vec<_> = accounts.into_iter().map(|account| account.subject).collect();
    subjects.sort();
    subjects.dedup();
    assert_eq!(subjects.len(), before + 105, "each one once");
}
