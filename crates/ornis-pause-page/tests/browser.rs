//! The page of a pause in a real browser, whose certificate is valid for it (NET-4.7). `just system` runs it: it needs the driver of
//! the tests of the identity, and on Windows an administrator.
#![cfg(any(target_os = "linux", windows))]
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_catalog::{Catalogs, Key, Language, Message};
use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;
use support::{HOST, Served, maintenance, paused};

/// What Chromium shows of `served`.
fn seen(served: &Served) -> Vec<Value> {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("browser.mjs");
    let output = Command::new("node")
        .arg(script)
        .arg(served.root_file())
        .args([HOST.to_owned(), served.address.port().to_string()])
        .output()
        .expect("node, which the tests of the identity need");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    serde_json::from_slice(&output.stdout).expect("JSON")
}

#[test]
#[ignore = "it needs a real browser: `just system` runs it"]
fn net_4_7_case_14c_a_real_browser_shows_the_page_with_a_valid_certificate_and_503_on_every_path() {
    let catalogs = Catalogs::read().expect("catalogs");
    let catalog = catalogs.of(Language::of_code("es").expect("a language"));
    let title = |key| {
        catalog
            .expect("a catalog")
            .render(&Message::new(key).with("time", "03:10"))
    };
    for (told, key) in [
        (paused(), Key::PAGE_PAUSED_TITLE),
        (maintenance("03:10", "America/La_Paz"), Key::PAGE_MAINTENANCE_TITLE),
    ] {
        let served = Served::start(&told);
        let seen = seen(&served);
        assert_eq!(seen.len(), 4);
        for page in seen {
            assert_eq!(page["status"], 503, "{page}");
            assert_eq!(page["protocol"], "TLS 1.3", "{page}");
            assert_eq!(page["headings"][0], title(key), "{page}");
            assert_eq!((&page["others"], &page["cookies"]), (&json!([]), &json!(0)), "{page}");
            let links = page["links"].as_array().expect("a list");
            let is_of_the_console = |link: &Value| {
                let link = link.as_str().unwrap_or_default();
                link.starts_with("https://tejidos-admin.local:7443/")
            };
            assert!(!links.is_empty() && links.iter().all(is_of_the_console), "{page}");
        }
    }
}
