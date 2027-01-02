//! What `ornis` asks the updater (ARC-1.3, PRC-5.2).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/callers.rs"]
mod callers;
#[path = "../../ornis-updater/tests/support/schema.rs"]
mod schema;

use callers::{Heard, task};
use ornis::updater_call::{Action, Operation, Secret, Usage, ask};
use serde_json::Value;

const REQUEST: &str = include_str!("../../ornis-updater/contract/request-1.schema.json");
const DONE: &str = r#"{"version":1,"outcome":"done","reason":null,"code":null,"address":null,"certificate":null,"refused_by_others":null}"#;

#[test]
fn arc_1_3_every_call_of_ornis_is_of_the_schema_of_the_updater() {
    let schema: Value = serde_json::from_str(REQUEST).expect("JSON");
    let updater = Heard::new(|_| Ok(serde_json::from_str(DONE).expect("JSON")));
    let text = String::from;
    let secret = |secret| Operation::WriteSecret {
        module: text("accipiter"),
        secret,
    };
    let service = |action| Operation::Service {
        service: text("ornis-ceyx"),
        action,
    };
    for operation in [
        Operation::RestoreRow {
            signer: "0".repeat(64),
            signature: "0".repeat(128),
            fingerprint: "0".repeat(64),
        },
        Operation::Uninstall {},
        service(Action::Start),
        service(Action::Stop),
        service(Action::Restart),
        service(Action::Reload),
        secret(Secret::Generated { key: text("a.b") }),
        secret(Secret::Leaf { again: true }),
        Operation::PrepareAddress {
            installation: text("tejidos"),
            root: None,
            ranges: vec![text("100.64.0.0/10")],
            ports: vec![443],
            exposed: false,
            address: None,
        },
        secret(Secret::Client {
            issuer: text("bundled"),
            value: text("x"),
        }),
        secret(Secret::Certificate {
            address: text("ornis.example.com"),
            certificate: text("x"),
            key: text("y"),
        }),
        secret(Secret::PreviousCertificate {
            address: text("ornis.example.com"),
            loaded: "0".repeat(64),
        }),
        secret(Secret::SameCertificate {
            address: text("ornis.example.com"),
        }),
        secret(Secret::Request {
            address: text("ornis.example.com"),
        }),
        secret(Secret::Issued {
            address: text("ornis.example.com"),
            certificate: text("x"),
        }),
        secret(Secret::InPlace {
            address: text("ornis.example.com"),
        }),
        Operation::AllowFolder {
            folder: text("/mnt"),
            usage: Usage::Backups,
        },
        Operation::AllowFolder {
            folder: text("/mnt"),
            usage: Usage::Seals,
        },
        Operation::AllowFolder {
            folder: text("/mnt"),
            usage: Usage::ReadBackups,
        },
        Operation::OpenForOrnis {
            services: vec![text("ceyx")],
        },
        Operation::OpenForOrnis { services: Vec::new() },
    ] {
        assert_eq!(ask(updater.as_ref(), task(), &operation), Ok(()));
        // What it holds is never shown (PRI-6).
        assert!(!format!("{operation:?}").contains("bundled"));
    }
    for message in updater.messages.lock().expect("no panic").iter() {
        assert!(schema::is_valid(&schema, message), "{message}");
        assert_eq!(message["task"], task().to_string());
    }
}
