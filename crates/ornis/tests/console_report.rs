//! The diagnostic report says nothing of a person, a place or a secret (ADM-2.4).
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/console.rs"]
mod support;

use serde_json::json;
use support::{Bench, body};

/// Secrets, addresses and names, each of another form.
fn planted() -> Vec<(&'static str, String)> {
    let mut planted = Vec::new();
    for number in 0..8_u8 {
        let hex = format!(
            "{:032x}",
            0x7c1f_4a90_b2d8_4e6f_9a03_5d1c_8e72_b640_u128.wrapping_mul(u128::from(number) + 3)
        );
        let mixed = format!("Zk{number}vQ9xT4mB7cL2pW8sY1dG6hJ3nR5fA0uE{number}tKw");
        planted.extend([
            (
                "one-time link",
                format!("https://tejidos-admin.local:7443/link#{mixed}"),
            ),
            (
                "token",
                format!("Authorization: Bearer eyJhbGciOiJFUzI1NiJ9.eyJzdWIi{number}iOiJ4In0.{mixed}"),
            ),
            ("key", format!("password={hex}")),
            ("IPv4", format!("peer 10.20.{number}.{}:4431", 30 + number)),
            ("IPv6", format!("from [2001:db8::{number}:17]:8443")),
            ("mail", format!("person{number}.surname@company{number}.example")),
        ]);
    }
    planted.push(("person", "eva".to_owned()));
    planted.push(("organization", "tejidos".to_owned()));
    planted
}

#[test]
fn adm_2_4_case_3_the_report_has_none_of_50_planted_secrets_addresses_and_names() {
    let bench = Bench::new("report");
    let eva = bench.enter("eva");
    bench.behind.pieces.look();
    let logs = bench.behind.office.layout().all_logs().join("accipiter");
    std::fs::create_dir_all(&logs).expect("a folder");
    let planted = planted();
    assert_eq!(planted.len(), 50);
    let line = |(number, (what, secret)): (usize, &(&str, String))| {
        let timestamp = format!("2026-12-26T07:{:02}:{:02}.000Z", number / 60, number % 60);
        let line = json!({ "timestamp": timestamp, "level": "info", "message": format!("step {number}: {secret} refused"), "value": secret, "what": what });
        format!("{line}\n")
    };
    let lines: String = planted.iter().enumerate().map(line).collect();
    std::fs::write(logs.join("accipiter.jsonl"), lines).expect("written");
    let answer = bench.ask(&eva, "/api/1/diagnostic-report");
    let report = body(&answer);
    let text = report["report"].as_str().expect("a report");
    assert_eq!(report["name"], "ornis-report-2026-12-26.txt");
    assert!(
        text.starts_with(&format!("ornis {}", env!("CARGO_PKG_VERSION"))),
        "{text}"
    );
    assert_eq!(text.matches(" accipiter info step ").count(), 50, "{text}");
    for (what, secret) in &planted {
        // Neither whole nor any long part of it.
        for part in secret
            .split([' ', '#', '=', '/', '[', ']', '@'])
            .filter(|part| part.len() > 9 || *part == secret)
        {
            assert!(
                part == "Authorization:" || !text.contains(part),
                "{what}: {part} in {text}"
            );
        }
    }
}

/// The newest lines of every command of a module, whatever the names of their files say, and the pause of a person.
#[test]
fn adm_2_4_the_report_has_the_newest_lines_of_each_command_and_the_real_states() {
    let bench = Bench::new("report-lines");
    let eva = bench.enter("eva");
    bench.behind.pieces.look();
    let logs = bench.behind.office.layout().all_logs().join("accipiter");
    std::fs::create_dir_all(&logs).expect("a folder");
    let line = |minute: usize, second: usize, text: &str| {
        let timestamp = format!("2026-12-26T0{}:{:02}:{second:02}.000Z", minute / 60, minute % 60);
        format!(
            "{}\n",
            json!({ "timestamp": timestamp, "level": "info", "message": text })
        )
    };
    // Nine files of old lines, whose names come last, and one of the newest line, whose name comes first.
    for file in 0..9 {
        let old: String = (0..1200).map(|number| line(number / 60, number % 60, "old")).collect();
        std::fs::write(logs.join(format!("z-{file}.jsonl")), old).expect("written");
    }
    std::fs::write(logs.join("a.jsonl"), line(400, 0, "newest")).expect("written");
    let text = |bench: &Bench| {
        body(&bench.ask(&eva, "/api/1/diagnostic-report"))["report"]
            .as_str()
            .expect("a report")
            .to_owned()
    };
    let report = text(&bench);
    assert_eq!(report.matches(" accipiter info ").count(), 1000);
    assert!(report.contains(" accipiter info newest"));
    // One thousand lines are one thousand, also with the end of the last one.
    std::fs::remove_dir_all(&logs).expect("removed");
    std::fs::create_dir_all(&logs).expect("a folder");
    let exact: String = (0..1000).map(|number| line(number / 60, number % 60, "one")).collect();
    std::fs::write(logs.join("one.jsonl"), exact).expect("written");
    assert_eq!(text(&bench).matches(" accipiter info one").count(), 1000);
    assert!(text(&bench).contains("accipiter ok"));
    let pause = json!({ "version": 1, "since": "2026-12-26T07:00:00.000Z", "services": ["accipiter"] });
    bench.write("pause.json", pause.to_string().as_bytes());
    assert!(text(&bench).contains("accipiter paused"));
}
