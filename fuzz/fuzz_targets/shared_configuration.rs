//! The configuration that a module writes too (DLV-6.11), on any text: nothing makes `ornis` panic, what it writes is TOML
//! where each of its keys has its value, and everything else is as the module wrote it.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_findings::Module;
use ornis_module::{Configuration, Installation, Issuer, IssuerIdentifier, Layout, Values, configuration_of};
use ornis_release_sheet::SheetReader;
use std::collections::HashMap;
use std::path::Path;
use std::sync::LazyLock;

const SERVICE: &str = include_str!("../../spec/contracts/examples/release-sheet-1/service-1-1.json");
/// A line of the module after everything of `ornis`.
const LAST: &str = "\n[own-of-the-module]\nx  =  1 # as it was\r\n";

/// What `ornis` writes for an invented module with short keys, so that the fuzzer finds them.
static CONFIGURATION: LazyLock<Configuration> = LazyLock::new(|| {
    let mut sheet: serde_json::Value = serde_json::from_str(&SERVICE.replace("accipiter", "mergus")).expect("JSON");
    sheet["configuration"]["bindings"] = serde_json::json!({
        "listen_address": "s.a", "listen_port": "s.p.q", "tls_certificate": null, "tls_key": null,
        "tls_trust_bundle": null, "tls_reload": "none", "public_url": null, "issuers": "i.s", "language": "l",
        "secret_reference": "file_table",
        "issuer_keys": { "client_id": "c.d", "client_secret": null, "groups_claim": null, "scope_ceiling": "m" },
        "role_mapping": { "key": "r", "roles": ["x"] }, "generated_secrets": [], "peers": {}, "peer_places": []
    });
    sheet["state"] =
        serde_json::json!([{ "name": "n", "role": "durable", "configuration_key": null, "places": ["directory"] }]);
    sheet["accepts"] = serde_json::json!([]);
    let bytes = serde_json::to_vec(&sheet).expect("JSON");
    let sheet = SheetReader::new().expect("a schema").read(&bytes).expect("a sheet");
    let installation = Installation::new(Layout::linux(Path::new("/")), vec![sheet], 1);
    let values = Values {
        listen_address: "a".into(),
        listen_port: 1,
        public_url: String::new(),
        issuers: vec![Issuer {
            identifier: IssuerIdentifier::new("b").expect("an identifier"),
            issuer: "u".into(),
            client: "c".into(),
            groups_claim: String::new(),
            scope_ceiling: vec!["d".into()],
            scope_claim: None,
        }],
        roles: [("g".to_owned(), "x".to_owned())].into(),
        peers: HashMap::new(),
        language: "e".into(),
    };
    let configuration = configuration_of(&installation, Module::Mergus, &values).expect("written");
    configuration.expect("a configuration")
});

/// What `text` has that is not of `ornis`, or `None` when the module put something else where a table of `ornis` goes.
fn of_the_module(text: &str) -> Option<toml::Table> {
    /// Take `path` out of `table`, and each table of it that is then empty.
    fn take(table: &mut toml::Table, path: &[&str]) -> Option<()> {
        let (first, rest) = path.split_first()?;
        if rest.is_empty() {
            table.remove(*first);
            return Some(());
        }
        let Some(inner) = table.get_mut(*first) else {
            return Some(());
        };
        take(inner.as_table_mut()?, rest)?;
        if inner.as_table().is_some_and(toml::Table::is_empty) {
            table.remove(*first);
        }
        Some(())
    }
    let mut table: toml::Table = text.trim_start_matches('\u{feff}').parse().ok()?;
    for path in [&["l"][..], &["r"], &["s", "a"], &["s", "p", "q"], &["i", "s"]] {
        take(&mut table, path)?;
    }
    Some(table)
}

fuzz_target!(|text: &str| {
    let text = format!("{text}{LAST}");
    let Ok(Some(merged)) = CONFIGURATION.merged_into(&text) else {
        return;
    };
    assert!(merged.contains(LAST), "{merged:?}");
    assert_eq!(CONFIGURATION.merged_into(&merged), Ok(None), "{merged:?}");
    if let Some(before) = of_the_module(&text) {
        // As text, because a number that is none is not equal to itself.
        let after = of_the_module(&merged).map(|table| format!("{table:?}"));
        assert_eq!(after, Some(format!("{before:?}")), "{merged:?}");
    }
    // Read by the other library, which the modules may use.
    let (found, own) = (merged.trim_start_matches('\u{feff}'), CONFIGURATION.whole());
    let found: toml::Table = found.parse().expect("TOML");
    let own: toml::Table = own.parse().expect("TOML");
    for key in ["l", "r"] {
        assert_eq!(found[key], own[key], "{merged:?}");
    }
    assert_eq!(found["s"]["a"], own["s"]["a"], "{merged:?}");
    assert_eq!(found["s"]["p"]["q"], own["s"]["p"]["q"], "{merged:?}");
    let issuers = found["i"]["s"].as_array().expect("a list");
    assert_eq!(issuers.len(), 1, "{merged:?}");
    assert_eq!(issuers[0]["c"]["d"], own["i"]["s"][0]["c"]["d"], "{merged:?}");
});
