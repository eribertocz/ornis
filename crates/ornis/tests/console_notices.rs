//! The notices on the console: what a person closes, reviews or does not want (NTC-1.4, ADM-1.12).
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/console.rs"]
mod support;

use ornis_access::Assignment;
use ornis_notices::{Cause, Person};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use support::restores::ISSUER;
use support::{Bench, Browser, body};

#[test]
fn ntc_1_4_a_notice_is_closed_shown_again_and_a_severe_one_stays() {
    let bench = Bench::new("notices");
    let eva = bench.enter("eva");
    bench.behind.pieces.look();
    bench.found(Cause::BackupRoomLow);
    bench.found(Cause::PortTaken {
        port: 8443,
        program: Some("other".to_owned()),
    });
    bench.found(Cause::BackupFailed);
    let notices = || {
        bench.settle();
        body(&bench.ask(&eva, "/api/1/installation"))["notices"].clone()
    };
    let texts = |notices: &Value| -> Vec<String> {
        let notices = notices.as_array().expect("notices").iter();
        notices
            .map(|one| one["text"].as_str().expect("a text").to_owned())
            .collect()
    };
    let shown = notices();
    let of = |text: &str| {
        let one = shown
            .as_array()
            .expect("notices")
            .iter()
            .find(|one| one["text"] == text)
            .expect("it is there");
        format!("/api/1/notices/{}/answer", one["notice"].as_str().expect("a name"))
    };
    // The severe ones first, in the order of NTC-2.1.
    assert_eq!(texts(&shown)[..2], ["notice.backup-failed", "notice.port-taken-by"]);
    let taken = shown
        .as_array()
        .expect("notices")
        .iter()
        .find(|one| one["text"] == "notice.port-taken-by");
    assert_eq!(
        taken.map(|one| &one["parameters"]),
        Some(&json!({ "port": "8443", "program": "other" }))
    );
    let closed = json!({ "answer": "closed" });
    let room = of("notice.backup-room-low");
    assert_eq!(bench.give(&eva, ("PUT", &room), Some(closed.clone())).status, 204);
    assert!(!texts(&notices()).contains(&"notice.backup-room-low".to_owned()));
    assert_eq!(bench.give(&eva, ("DELETE", &room), None).status, 204);
    assert!(texts(&notices()).contains(&"notice.backup-room-low".to_owned()));
    for (text, answer) in [
        ("notice.backup-failed", "closed"),
        ("notice.backup-room-low", "not_wanted"),
        ("notice.backup-failed", "reviewed"),
    ] {
        assert_eq!(
            bench
                .give(&eva, ("PUT", &of(text)), Some(json!({ "answer": answer })))
                .status,
            404,
            "{text} {answer}"
        );
    }
    assert_eq!(
        bench
            .give(
                &eva,
                ("PUT", &format!("/api/1/notices/{}/answer", "0".repeat(32))),
                Some(closed)
            )
            .status,
        404
    );
}

/// The notices that `browser` sees, each by its text with the address of its answer.
fn notices(bench: &Bench, browser: &Browser) -> BTreeMap<String, String> {
    bench.settle();
    let home = body(&bench.ask(browser, "/api/1/installation"));
    let notices = home["notices"].as_array().expect("notices").iter();
    let named = notices.map(|one| {
        let text = |member: &str| one[member].as_str().expect("a text").to_owned();
        (text("text"), format!("/api/1/notices/{}/answer", text("notice")))
    });
    named.collect()
}

/// The first entry that the page of the record shows: its action, its item and its outcome.
fn last_entry(bench: &Bench, browser: &Browser) -> Value {
    let entry = body(&bench.ask(browser, "/api/1/record"))["entries"][0].clone();
    assert_eq!(entry["name"], "eva");
    entry
}

#[test]
fn idp_4_11_what_an_administrator_reviewed_is_in_the_record() {
    let bench = Bench::new("reviewed");
    let eva = bench.enter("eva");
    bench.behind.pieces.look();
    let person = Person {
        issuer: ISSUER.to_owned(),
        subject: "eva".to_owned(),
    };
    bench.found(Cause::PasskeyRemoved {
        person,
        name: "eva".to_owned(),
    });
    let path = notices(&bench, &eva)["notice.passkey-removed"].clone();
    let reviewed = Some(json!({ "answer": "reviewed" }));
    assert_eq!(bench.give(&eva, ("PUT", &path), reviewed.clone()).status, 204);
    assert_eq!(last_entry(&bench, &eva)["action"], "passkey.reviewed");
    assert!(!notices(&bench, &eva).contains_key("notice.passkey-removed"));
    assert_eq!(bench.give(&eva, ("PUT", &path), reviewed).status, 404);
}

#[test]
fn adm_1_12_case_15g_not_wanted_is_hidden_also_after_another_start_and_its_undo_shows_it_again() {
    let mut bench = Bench::new("not-wanted");
    bench.world.add("lucia", Assignment::Reader);
    bench = bench.again();
    let texts = [
        "notice.second-passkey",
        "notice.second-administrator",
        "notice.outside-copy",
    ];
    let items = ["second-passkey", "second-administrator", "outside-copy"];
    let configured = |bench: &Bench| {
        let bytes = support::restores::rotating::backups::read(&bench.world.configuration, "ornis.toml");
        String::from_utf8(bytes.expect("a configuration")).expect("text")
    };
    let mut eva = bench.enter("eva");
    let look = |bench: &Bench| {
        bench.behind.pieces.look();
        bench.look_at_people();
    };
    look(&bench);
    let first = notices(&bench, &eva);
    for (text, item) in texts.iter().zip(items) {
        let refused = Some(json!({ "answer": "not_wanted" }));
        assert_eq!(bench.give(&eva, ("PUT", &first[*text]), refused).status, 204, "{text}");
        let entry = last_entry(&bench, &eva);
        assert_eq!(
            (&entry["action"], &entry["target"]["item"]),
            (&json!("choice.not_wanted"), &json!(item)),
            "{entry}"
        );
    }
    assert!(configured(&bench).contains("outside_copy = \"not_wanted\""));
    for starts in 0..2 {
        look(&bench);
        let shown = notices(&bench, &eva);
        assert!(
            texts.iter().all(|text| !shown.contains_key(*text)),
            "{starts}: {shown:?}"
        );
        bench = bench.again();
        eva = bench.enter("eva");
    }
    look(&bench);
    // The second passkey of another person is of nobody else: not of who looks for it in the record, nor of who has its name.
    let lucia = support::restores::subject("lucia");
    let people = bench.behind.entrance.people().expect("the people").clone();
    assert!(!people.is_content_with_one_passkey(&lucia));
    for (text, item) in texts.iter().zip(items) {
        assert_eq!(bench.give(&eva, ("DELETE", &first[*text]), None).status, 204, "{text}");
        let entry = last_entry(&bench, &eva);
        assert_eq!(
            (&entry["target"]["item"], &entry["target"]["outcome"]),
            (&json!(item), &json!("undone")),
            "{entry}"
        );
        assert_eq!(notices(&bench, &eva).get(*text), first.get(*text), "{text}");
        // There is nothing more to undo.
        assert_eq!(bench.give(&eva, ("DELETE", &first[*text]), None).status, 404, "{text}");
    }
    assert!(!configured(&bench).contains("outside_copy"), "{}", configured(&bench));
    look(&bench);
    assert!(notices(&bench, &eva).keys().eq(first.keys()));
}

/// Case 15g: the notice of the second passkey is of its person alone, and so is its answer.
#[test]
fn adm_1_12_case_15g_nobody_answers_for_the_second_passkey_of_another() {
    const TEXT: &str = "notice.second-passkey";
    let bench = Bench::new("of-another");
    bench.world.add("vega", Assignment::Administrator);
    let bench = bench.again();
    let (eva, vega) = (bench.enter("eva"), bench.enter("vega"));
    bench.behind.pieces.look();
    bench.look_at_people();
    let of = |browser: &Browser| notices(&bench, browser).get(TEXT).cloned().expect("its own");
    let (own, other) = (of(&eva), of(&vega));
    let press = |method: &str, path: &str| {
        let answer = (method == "PUT").then(|| json!({ "answer": "not_wanted" }));
        bench.give(&eva, (method, path), answer).status
    };
    assert_ne!(own, other);
    assert_eq!((press("PUT", &other), press("DELETE", &other)), (404, 404));
    assert_eq!(press("PUT", &own), 204);
    bench.look_at_people();
    assert!(!notices(&bench, &eva).contains_key(TEXT));
    assert_eq!(of(&vega), other);
    let people = bench.behind.entrance.people().expect("the people").clone();
    let is_content = |name| people.is_content_with_one_passkey(&support::restores::subject(name));
    assert_eq!((is_content("eva"), is_content("vega")), (true, false));
}
