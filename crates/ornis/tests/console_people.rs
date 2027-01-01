//! "People and roles" in the console (ACS-3, ACS-6): each order reaches the people, confirmed when it is of an administrator.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/console.rs"]
mod support;

use ornis_access::{Assignment, ProductRole};
use ornis_identity::IdentityProvider;
use serde_json::{Value, json};
use support::restores::{World, subject};
use support::{Bench, Browser, body};

/// The installation of `test`, for other devices, with Eva, Leo who is an administrator too, and Lucia who reads.
fn office(test: &str) -> Bench {
    let world = World::new(&format!("people-{test}"));
    world.add("leo", Assignment::Administrator);
    world.add("lucia", Assignment::Reader);
    support::configured::open_to_others(&world);
    Bench::of(world)
}

fn person(bench: &Bench, browser: &Browser, name: &str) -> Value {
    let people = bench.read(browser, "/api/1/people");
    let people = people["people"].as_array().expect("people").clone();
    people.into_iter().find(|one| one["person"] == name).unwrap_or_default()
}

fn role(role: &str) -> Option<Value> {
    Some(json!({ "role": role, "auditor": false }))
}

#[test]
fn acs_6_1_the_people_are_shown_with_their_role_and_their_state() {
    let bench = office("shown");
    let eva = bench.enter("eva");
    let people = bench.read(&eva, "/api/1/people");
    assert_eq!(
        (&people["devices"], &people["mail"], &people["invitations"]),
        (&json!("others"), &json!(false), &json!([]))
    );
    let lucia = person(&bench, &eva, "lucia");
    assert_eq!(
        (&lucia["role"], &lucia["state"], &lucia["you"]),
        (&json!("reader"), &json!("active"), &json!(false))
    );
    assert_eq!(lucia["passkeys"].as_array().map(Vec::len), Some(1));
    assert_eq!(person(&bench, &eva, "eva")["you"], true);
}

#[test]
fn acs_6_2_a_link_is_in_one_answer_and_an_order_sent_again_gives_none() {
    let bench = office("invited");
    let eva = bench.enter("eva");
    let mut asked = eva.asks("POST", "/api/1/people");
    support::set(&mut asked, "content-type", "application/json");
    asked.body = json!({ "name": "Elena Paz", "mail": null, "role": "author", "auditor": true })
        .to_string()
        .into_bytes();
    let given = bench.console.answer(&asked);
    let invitation = body(&given);
    assert_eq!(given.status, 201, "{invitation}");
    let link = invitation["link"].as_str().expect("a link").to_owned();
    assert!(link.starts_with("https://tejidos-admin.local:7443/link#"), "{link}");
    assert_eq!(
        (&invitation["role"], &invitation["kind"]),
        (&json!("author"), &json!("invitation"))
    );
    let rows = invitation["code"].as_array().expect("rows");
    assert!(
        rows.iter()
            .all(|row| row.as_str().is_some_and(|row| row.len() == rows.len()))
    );
    assert!(
        invitation["guide"]["address"]
            .as_str()
            .is_some_and(|guide| guide.ends_with("/guide"))
    );
    // The same order again, and its outcome, say that it was given.
    assert_eq!(bench.console.answer(&asked).status, 404);
    let order = format!("/api/1/orders/{}", asked.header("ornis-order").expect("an order"));
    let outcome = bench.read(&eva, &order);
    assert_eq!(outcome["state"], "accepted");
    // Nobody reads the secret of the link again: not the list, the record, the state folder nor the log.
    let secret = link.split_once('#').expect("a secret").1;
    let who = invitation["person"].as_str().expect("a person");
    let seen = [
        outcome.to_string(),
        bench.read(&eva, "/api/1/people").to_string(),
        bench.read(&eva, "/api/1/record").to_string(),
        bench.read(&eva, "/api/1/diagnostic-report").to_string(),
        bench.read(&eva, &format!("/api/1/people/{who}/invitation")).to_string(),
    ];
    assert!(seen.iter().all(|text| !text.contains(secret)));
    assert!(
        bench
            .log
            .lines()
            .iter()
            .all(|line| !format!("{line:?}").contains(secret))
    );
    for name in ["links.json", "people.json", "record.jsonl", "notices.json"] {
        let content = bench.world.state(name).unwrap_or_default();
        assert!(!String::from_utf8_lossy(&content).contains(secret), "{name}");
    }
}

#[test]
fn acs_6_2_an_invitation_waits_is_made_again_and_is_cancelled() {
    let bench = office("again");
    let eva = bench.enter("eva");
    let new = json!({ "name": "Elena", "mail": null, "role": "reader", "auditor": false });
    let first = body(&bench.give(&eva, ("POST", "/api/1/people"), Some(new)));
    let path = format!(
        "/api/1/people/{}/invitation",
        first["person"].as_str().expect("a person")
    );
    let waiting = bench.read(&eva, "/api/1/people")["invitations"][0].clone();
    assert_eq!(
        (&waiting["name"], &waiting["expired"], &waiting["expires"]),
        (&json!("Elena"), &json!(false), &first["expires"])
    );
    assert_eq!(bench.read(&eva, &path)["state"], "waiting");
    let second = bench.give(&eva, ("POST", &path), None);
    assert_eq!(second.status, 201, "one of a Reader is not confirmed");
    assert_ne!(body(&second)["link"], first["link"]);
    assert_eq!(bench.give(&eva, ("DELETE", &path), None).status, 204);
    assert_eq!(bench.read(&eva, "/api/1/people")["invitations"], json!([]));
    assert_eq!(bench.read(&eva, &path)["state"], "expired");
    assert_eq!(bench.give(&eva, ("POST", &path), None).status, 404);
}

#[test]
fn acs_6_2_and_acs_2_2_nobody_is_invited_as_an_administrator_nor_while_only_this_computer_opens_it() {
    let bench = office("refused");
    let eva = bench.enter("eva");
    let invite = |bench: &Bench, role: &str, name: &str, mail: Value| {
        let new = json!({ "name": name, "mail": mail, "role": role, "auditor": false });
        bench.give(&eva, ("POST", "/api/1/people"), Some(new)).status
    };
    for (role, name, mail) in [
        ("administrator", "a", Value::Null),
        ("auditor", "a", Value::Null),
        ("reader", "  ", Value::Null),
        ("reader", "a", json!("a@example.com")),
    ] {
        assert_eq!(invite(&bench, role, name, mail), 400, "{role} {name}");
    }
    let alone = Bench::new("people-alone");
    let eva = alone.enter("eva");
    let new = json!({ "name": "a", "mail": null, "role": "reader", "auditor": false });
    assert_eq!(alone.give(&eva, ("POST", "/api/1/people"), Some(new)).status, 404);
    assert_eq!(alone.read(&eva, "/api/1/people")["devices"], "only_this_computer");
}

#[test]
fn acs_3_5_only_what_is_of_an_administrator_is_confirmed_and_then_done_once() {
    let bench = office("roles");
    let mut eva = bench.enter("eva");
    let of = |name: &str| format!("/api/1/people/{name}/role");
    assert_eq!(bench.give(&eva, ("PUT", &of("lucia")), role("author")).status, 204);
    assert_eq!(person(&bench, &eva, "lucia")["role"], "author");
    let since = bench.last_entry();
    let named = bench.give_confirmed((&mut eva, "eva"), ("PUT", &of("lucia")), role("administrator"));
    let named = named.expect("no task");
    assert_eq!(
        (&named["state"], &named["operation"]),
        (&json!("done"), &json!("changeRole")),
        "{named}"
    );
    assert_eq!(named["parameters"], json!({ "name": "lucia", "role": "administrator" }));
    assert_eq!(bench.actions(since), ["role.changed"]);
    assert_eq!(person(&bench, &eva, "lucia")["role"], "administrator");
    // Opened again it does nothing more.
    assert_eq!(
        bench
            .console
            .answer(&eva.asks("GET", "/confirmation"))
            .header("location"),
        Some("/")
    );
    let lowered = bench.give_confirmed((&mut eva, "eva"), ("PUT", &of("leo")), role("reader"));
    assert_eq!(lowered.expect("no task")["state"], "done");
}

#[test]
fn adm_1_8_case_18_another_person_confirms_nothing_for_each_order_of_the_people() {
    let bench = office("other-person");
    let mut eva = bench.enter("eva");
    let since = bench.last_entry();
    for (method, path, content) in [
        ("PUT", "/api/1/people/lucia/role", role("administrator")),
        ("PUT", "/api/1/people/leo/deactivation", None),
        ("DELETE", "/api/1/people/leo", None),
        ("POST", "/api/1/people/lucia/registration", None),
    ] {
        let refused = bench
            .give_confirmed((&mut eva, "leo"), (method, path), content)
            .expect("no task");
        assert_eq!(
            (&refused["state"], &refused["problem"]["code"]),
            (&json!("refused"), &json!("ORN_ACS_CONFIRMATION_REQUIRED")),
            "{path}"
        );
        assert_eq!(refused["link"], Value::Null);
    }
    assert_eq!(bench.actions(since), Vec::<String>::new());
}

#[test]
fn acs_3_1_the_last_administrator_is_told_before_anybody_signs_in_again() {
    let bench = Bench::new("last-administrator");
    let eva = bench.enter("eva");
    for (method, path, content) in [
        ("PUT", "/api/1/people/eva/role", role("reader")),
        ("PUT", "/api/1/people/eva/deactivation", None),
        ("DELETE", "/api/1/people/eva", None),
    ] {
        let refused = bench.give(&eva, (method, path), content);
        let problem = body(&refused);
        assert_eq!(
            (refused.status, &problem["code"], &problem["text"]),
            (
                409,
                &json!("ORN_ACS_LAST_ADMINISTRATOR"),
                &json!("error.last-administrator")
            )
        );
        assert_eq!(problem["parameters"]["name"], "eva");
    }
}

#[test]
fn acs_6_3_and_acs_6_4_a_person_is_deactivated_activated_and_removed_and_a_passkey_too() {
    let bench = office("closed");
    let mut eva = bench.enter("eva");
    let path = "/api/1/people/lucia";
    assert_eq!(
        bench.give(&eva, ("PUT", &format!("{path}/deactivation")), None).status,
        204
    );
    assert_eq!(person(&bench, &eva, "lucia")["state"], "deactivated");
    assert_eq!(
        bench
            .give(&eva, ("DELETE", &format!("{path}/deactivation")), None)
            .status,
        204
    );
    let passkey = person(&bench, &eva, "lucia")["passkeys"][0]["passkey"]
        .as_str()
        .expect("one")
        .to_owned();
    assert_eq!(
        bench
            .give(&eva, ("DELETE", &format!("{path}/passkeys/{passkey}")), None)
            .status,
        204
    );
    assert_eq!(person(&bench, &eva, "lucia")["passkeys"], json!([]));
    assert_eq!(
        bench
            .give(&eva, ("DELETE", &format!("{path}/passkeys/{passkey}")), None)
            .status,
        404
    );
    assert_eq!(bench.give(&eva, ("DELETE", path), None).status, 204);
    assert_eq!(person(&bench, &eva, "lucia"), Value::Null);
    assert_eq!(bench.give(&eva, ("DELETE", path), None).status, 404);
    for (method, path) in [
        ("PUT", "/api/1/people/leo/deactivation"),
        ("DELETE", "/api/1/people/leo/deactivation"),
        ("DELETE", "/api/1/people/leo"),
    ] {
        let done = bench
            .give_confirmed((&mut eva, "eva"), (method, path), None)
            .expect("no task");
        assert_eq!(
            (&done["state"], &done["parameters"]["name"]),
            (&json!("done"), &json!("leo")),
            "{path}: {done}"
        );
    }
}

#[test]
fn acs_6_5_and_adm_1_8_case_18b_a_link_to_register_again_is_taken_once() {
    let bench = office("registration");
    let mut eva = bench.enter("eva");
    let order = ("POST", "/api/1/people/lucia/registration");
    let mut asked = eva.asks(order.0, order.1);
    support::set(&mut asked, "content-type", "application/json");
    assert_eq!(bench.console.answer(&asked).status, 403);
    let taken = bench.confirm(&mut eva, "eva").expect("no task");
    let link = taken["link"]["link"].as_str().expect("a link").to_owned();
    assert_eq!(
        (&taken["link"]["kind"], &taken["link"]["person"]),
        (&json!("registration"), &json!("lucia"))
    );
    assert_eq!(
        bench.give(&eva, ("POST", "/api/1/confirmed"), None).status,
        404,
        "it is given once"
    );
    let outcome = bench.read(
        &eva,
        &format!("/api/1/orders/{}", asked.header("ornis-order").expect("an order")),
    );
    assert!(outcome["state"] == "accepted" && !outcome.to_string().contains(&link));
    // Another session of the same person never has it.
    bench.give_confirmed((&mut eva, "eva"), order, None).expect("no task");
    let other = bench.enter("eva");
    assert_eq!(bench.give(&other, ("POST", "/api/1/confirmed"), None).status, 404);
}

#[test]
fn acs_3_8_the_administrators_are_kept_as_they_are() {
    let bench = office("review");
    let eva = bench.enter("eva");
    let since = bench.last_entry();
    assert_eq!(bench.give(&eva, ("POST", "/api/1/people/review"), None).status, 204);
    assert_eq!(bench.actions(since), ["administrators.reviewed"]);
}

#[test]
fn adm_5_1_and_idp_4_11_whoever_signed_in_makes_its_own_second_passkey_after_a_fresh_sign_in() {
    let bench = office("second-passkey");
    let mut lucia = bench.enter("lucia");
    assert_eq!(
        bench.read(&lucia, "/api/1/account/passkeys")["passkeys"]
            .as_array()
            .map(Vec::len),
        Some(1)
    );
    bench.clock.advance(std::time::Duration::from_secs(2));
    let page = bench.sign_in(&mut lucia, "/account/passkey/new", "lucia");
    assert!(
        page.starts_with(support::restores::ISSUER) && page.ends_with("/signup/add-passkey"),
        "{page}"
    );
    assert_eq!(bench.read(&lucia, "/api/1/account/passkeys")["registering"], true);
    bench
        .world
        .rotating
        .provider
        .add_passkey(&subject("lucia"))
        .expect("a passkey");
    let own = bench.read(&lucia, "/api/1/account/passkeys");
    assert_eq!(
        (own["passkeys"].as_array().map(Vec::len), &own["registering"]),
        (Some(2), &json!(false))
    );
    assert!(
        bench
            .behind
            .entrance
            .people()
            .expect("people")
            .people()
            .person(&subject("lucia"))
            .expect("there")
            .role
            .holds(ProductRole::Reader)
    );
}

#[test]
fn adm_5_1_another_person_opens_no_page_and_a_link_of_another_page_neither() {
    let bench = office("other-passkey");
    let lucia = bench.enter("lucia");
    bench.clock.advance(std::time::Duration::from_secs(2));
    let begun = bench.console.answer(&lucia.asks("GET", "/account/passkey/new"));
    let mut browser = lucia.clone();
    browser.take(&begun);
    let back = bench
        .provider
        .sign_in(begun.header("location").expect("the provider"), "leo");
    let target = back.strip_prefix(support::ORIGIN).expect("the console");
    assert_eq!(bench.console.answer(&browser.asks("GET", target)).status, 400);
    assert_eq!(bench.read(&lucia, "/api/1/account/passkeys")["registering"], false);
    let mut asked = lucia.asks("GET", "/account/passkey/new");
    support::set(&mut asked, "sec-fetch-site", "same-site");
    assert_eq!(bench.console.answer(&asked).header("location"), Some("/"));
}

/// A console that sends mail, where Elena is invited with her address: what was answered.
fn mailed(bench: &Bench, browser: &Browser) -> Value {
    let new = json!({ "name": "Elena", "mail": "elena@example.com", "role": "reader", "auditor": false });
    let given = bench.give(browser, ("POST", "/api/1/people"), Some(new));
    assert_eq!(given.status, 201, "{}", body(&given));
    body(&given)
}

#[test]
fn acs_6_2_and_acs_6_5_case_17h_a_link_goes_by_mail_to_its_person_and_is_on_the_screen_all_the_same() {
    let world = World::new("console-mailed");
    support::configured::open_to_others(&world);
    support::configured::send_mail(&world);
    let bench = Bench::of(world);
    let mut eva = bench.enter("eva");
    assert_eq!(bench.read(&eva, "/api/1/people")["mail"], true);
    let first = mailed(&bench, &eva);
    let link = |answer: &Value| answer["link"].as_str().expect("a link").to_owned();
    let who = first["person"].as_str().expect("a person").to_owned();
    assert_eq!(first["mail"], "elena@example.com");
    let sent = bench.mail.sent();
    let [(receiver, letter)] = &sent[..] else {
        panic!("one mail, to nobody else: {}", sent.len())
    };
    assert_eq!(
        (receiver.subject.as_str(), letter.subject.as_str()),
        (who.as_str(), "Su invitación a Ornis")
    );
    let guide = first["guide"].clone();
    let word = |name: &str| guide[name].as_str().expect(name).to_owned();
    let paragraphs: Vec<&str> = letter.text.split("\n\n").collect();
    let [prepares, invites] = paragraphs[..] else {
        panic!("the guide, and then the link: {}", paragraphs.len())
    };
    assert!(prepares.contains(&word("address")) && prepares.contains(&word("fingerprint")));
    assert!(!prepares.contains(&link(&first)) && invites.contains(&link(&first)) && invites.starts_with("eva "));
    // The mail server refuses it: the link is there, and nothing says that it was sent.
    bench.mail.fail(true);
    let again = body(&bench.give(&eva, ("POST", &format!("/api/1/people/{who}/invitation")), None));
    assert_eq!((again["mail"].clone(), link(&again).is_empty()), (Value::Null, false));
    assert_ne!(link(&again), link(&first));
    bench.mail.fail(false);
    // A registration has its own words.
    let noted = bench.last_entry();
    let accounts = &bench.world.rotating.provider;
    bench.arrive(&link(&again), &who);
    assert_eq!(accounts.passkeys(&subject(&who)).expect("passkeys").len(), 1);
    let order = ("POST", format!("/api/1/people/{who}/registration"));
    let given = bench.give_confirmed((&mut eva, "eva"), (order.0, &order.1), None);
    let given = given.expect("no task");
    assert_eq!(given["link"]["mail"], "elena@example.com", "{}", given["state"]);
    let sent = bench.mail.sent();
    let (_, letter) = sent.last().expect("a mail");
    assert_eq!((sent.len(), letter.subject.as_str()), (2, "Su nuevo acceso a Ornis"));
    assert!(letter.text.contains(&link(&given["link"])));
    // No address and no link of it is in the record, nor in what the console writes of itself.
    let secret = link(&given["link"]).rsplit('#').next().expect("a secret").to_owned();
    let entries = bench
        .behind
        .engine
        .record
        .lock()
        .expect("no panic")
        .read(noted + 1, 1_000);
    let written = format!("{:?}{:?}", entries.expect("read"), bench.log.lines());
    assert!(!written.contains(&secret) && !written.contains("elena@example.com"));
}

#[test]
fn acs_6_2_case_17h_with_an_own_domain_the_mail_has_only_the_link() {
    let world = World::new("console-mailed-domain");
    support::configured::open_to_others(&world);
    support::configured::send_mail(&world);
    support::configured::with_domain(&world);
    let bench = Bench::of(world);
    let eva = bench.enter("eva");
    let invitation = mailed(&bench, &eva);
    assert_eq!(invitation["guide"], Value::Null);
    let text = bench.mail.sent()[0].1.text.clone();
    assert!(
        !text.contains("\n\n") && text.contains(invitation["link"].as_str().expect("a link")),
        "one paragraph"
    );
}
