//! A configuration of two (DLV-6.11): the file of a module where `ornis` changes only its own keys, with the texts of the
//! cases 15p and 15q of `spec/delivery/runtime.md`.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_findings::Module;
use ornis_module::{
    Configuration, Installation, Issuer, IssuerIdentifier, Layout, NotMerged, Values, configuration_of,
};
use ornis_release_sheet::SheetReader;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;

const SERVICE: &str = include_str!("../../../spec/contracts/examples/release-sheet-1/service-1-1.json");

fn values(port: u16) -> Values {
    let issuer = |name: &str| Issuer {
        identifier: IssuerIdentifier::new(name).expect("an identifier"),
        issuer: format!("https://{name}.local"),
        client: "invented".into(),
        groups_claim: "groups".into(),
        scope_ceiling: vec!["read".into(), "write".into()],
        scope_claim: None,
    };
    Values {
        listen_address: "127.0.0.1".into(),
        listen_port: port,
        public_url: "https://n.local".into(),
        issuers: vec![issuer("bundled")],
        roles: [("office a".to_owned(), "seer".to_owned())].into(),
        peers: HashMap::new(),
        language: "es".into(),
    }
}

/// What `ornis` writes for an invented module whose configuration is one of its places.
fn configuration(values: &Values) -> Configuration {
    let mut sheet: Value = serde_json::from_str(&SERVICE.replace("accipiter", "mergus")).expect("JSON");
    sheet["configuration"]["bindings"] = json!({
        "listen_address": "server.address", "listen_port": "server.port", "tls_certificate": null, "tls_key": null,
        "tls_trust_bundle": null, "tls_reload": "none", "public_url": null, "issuers": "identity.issuers",
        "language": "language", "secret_reference": "file_table",
        "issuer_keys": { "client_id": "client.id", "client_secret": null, "groups_claim": null, "scope_ceiling": "most" },
        "role_mapping": { "key": "roles", "roles": ["seer"] },
        "generated_secrets": [], "peers": {}, "peer_places": []
    });
    sheet["state"] =
        json!([{ "name": "project", "role": "durable", "configuration_key": null, "places": ["directory"] }]);
    sheet["accepts"] = json!([]);
    let reader = SheetReader::new().expect("a schema");
    let sheet = reader
        .read(&serde_json::to_vec(&sheet).expect("JSON"))
        .expect("a valid sheet");
    let installation = Installation::new(Layout::linux(Path::new("/")), vec![sheet], 1);
    let configuration = configuration_of(&installation, Module::Mergus, values).expect("written");
    configuration.expect("a configuration")
}

/// `text` with the keys of `ornis`, which are then right: nothing more is written.
fn merged(text: &str, port: u16) -> String {
    let configuration = configuration(&values(port));
    let merged = configuration.merged_into(text).expect("merged");
    let merged = merged.unwrap_or_else(|| text.to_owned());
    assert_eq!(configuration.merged_into(&merged), Ok(None), "{merged}");
    let (found, own) = (table(&merged), table(&configuration.whole()));
    for key in ["language", "roles"] {
        assert_eq!(found[key], own[key], "{merged}");
    }
    for key in ["address", "port"] {
        assert_eq!(found["server"][key], own["server"][key], "{merged}");
    }
    let issuers = found["identity"]["issuers"].as_array().expect("a list");
    assert_eq!(issuers.len(), 1, "{merged}");
    assert_eq!(
        issuers[0]["client"]["id"], own["identity"]["issuers"][0]["client"]["id"],
        "{merged}"
    );
    for key in ["id", "issuer", "most"] {
        assert_eq!(issuers[0][key], own["identity"]["issuers"][0][key], "{merged}");
    }
    merged
}

fn table(text: &str) -> toml::Table {
    text.trim_start_matches('\u{feff}').parse().expect("TOML")
}

/// A file as a person writes one: its keys and those of `ornis` side by side, with every kind of space and comment.
const FILE: &str = "# The project of the office.\n\n  title   =  'Sales'   # shown in the list\nlanguage = \"es\"\t# of ornis\n\n\
[server]   # where it listens\nworkers = 0x10\nport    = 8443    # the port\naddress = '127.0.0.1'\n\n\n\
[[sources]]\nname = \"one\"\n  [sources.options]\n  retries = 1_000\n\n# People.\n[roles]\n\"office a\" = \"seer\"\n\n\
[[identity.issuers]]\nid = \"bundled\"\nissuer = \"https://bundled.local\"\nown = [ 1, 2, # both\n  3 ]\nclient.id = \"invented\"\n\
most = [ \"read\", \"write\" ]\n\n[last]\ntext = '''\n[server]\nport = 1\n'''\n# The end, without a new line.";

/// Case 15p.
#[test]
fn dlv_6_11_case_15p_only_the_value_of_the_key_that_changed_is_another_byte_by_byte() {
    assert_eq!(
        configuration(&values(8443)).merged_into(FILE),
        Ok(None),
        "the same values"
    );
    let expected = FILE.replacen("port    = 8443    # the port", "port    = 9443    # the port", 1);
    assert_eq!(merged(FILE, 9443), expected);
    // Also with the ends of line of Windows, and with the mark that its editors write.
    let windows = format!("\u{feff}{}", FILE.replace('\n', "\r\n"));
    let expected = format!("\u{feff}{}", expected.replace('\n', "\r\n"));
    assert_eq!(merged(&windows, 9443), expected);
    assert_eq!(configuration(&values(9443)).merged_into(&expected), Ok(None));
}

/// The lines of `text` that are not in `merged`, in their order.
fn lost<'text>(text: &'text str, merged: &str) -> Vec<&'text str> {
    let mut left = merged.lines();
    text.lines()
        .filter(|line| !left.clone().any(|other| other == *line) || !left.any(|other| other == *line))
        .collect()
}

#[test]
fn dlv_6_11_a_file_that_has_none_of_the_keys_receives_them_and_loses_nothing() {
    for text in [
        "",
        "\n\n",
        "# Only a comment",
        "title = 'x'",
        "a.b = 1\nq = 2\na.c = 3\r\n",
        "[other]\nx = 1\n",
        "# Top.\n[server]\n# Nothing yet.\n[other]\nx = 1",
        "[server.tls]\nx = 1\n[other]\n",
        "[server.limits.requests]\nx = 1\n\n# Other.\n[other]\n",
        "server.workers = 4\n[other]\nx = 1\n",
        "server = { workers = 4 }\n",
        "server = {}\nidentity = { mode = \"a\", }\n",
        "[identity]\nmode = \"a\"\n[server]\nx.y = 1\n[server.z]\n",
        "[identity.sessions]\nminutes = 5\n",
        "[[lists]]\n[lists.server]\nport = 1\n",
    ] {
        let merged = merged(text, 8443);
        let braces = |line: &&str| !line.starts_with("server = {") && !line.starts_with("identity = {");
        let lost: Vec<_> = lost(text, &merged).into_iter().filter(braces).collect();
        assert_eq!(lost, Vec::<&str>::new(), "{merged}");
        let (before, after) = (table(text), table(&merged));
        for (key, value) in before {
            let Some(inner) = value.as_table() else {
                assert_eq!(after[&key], value);
                continue;
            };
            for (name, value) in inner {
                assert_eq!(&after[&key][name], value, "{merged}");
            }
        }
    }
}

/// The part of case 15q about a key of `ornis` that the module changed.
#[test]
fn dlv_6_11_case_15q_a_key_of_ornis_that_the_module_changed_has_its_value_again() {
    let whole = merged("# Mine.\n[own]\nx = 1\n", 8443);
    let own = "# Mine.\n[own]\nx = 1\n";
    assert!(whole.contains(own));
    for (from, to) in [
        ("server.port = 8443\n", ""),
        ("server.port = 8443", "server.port = \"8443\" # mine"),
        ("server.port = 8443", "server.port = [1, 2]"),
        ("server.port = 8443", "server.port.a = 1\nserver.port.b.c = 2"),
        ("server.port = 8443", "server.port = { a = 1 }"),
        ("language = ", "language.of.somebody = "),
    ] {
        let changed = whole.replacen(from, to, 1);
        assert_ne!(changed, whole);
        assert!(merged(&changed, 8443).contains(own), "{changed}");
    }
    for text in [
        // Another role, another issuer, the same one twice, and one with another client.
        "roles = { \"office a\" = \"seer\", everybody = \"seer\", \"x,y\" = \"seer\" }\n",
        // A comma in a quoted key, in a string and at the end of a comment separates nothing.
        "roles = { \"office a\" = \"seer\", \"a,b\".x = 1 }\n",
        "roles = { \"{,\".y = ',', 'c,\\'.\"d\\\",\".z = [ 1, { q = 2 } ], \"office a\" = \"seer\", \"a,b\".x = 1 }\n",
        "identity.issuers = [\n  { id = \"bundled\" }, # one, two,\n  { id = \"other\" }\n]\n",
        "identity.issuers = [\n  { id = \"bundled\" } # one, two,\n  , { id = \"\"\",\\\"\"\"\"\"\", x = ''','' ''' }\n]\n",
        "roles.\"office a\" = \"seer\"\nroles.everybody = \"seer\"\n",
        "[roles]\neverybody = \"seer\"\n[roles.deep.er]\nx = 1\n",
        "[[roles]]\nx = 1\n[[roles]]\n[roles.inner]\n",
        "roles = \"none\"\n",
        "[[identity.issuers]]\nid = \"bundled\"\nissuer = \"https://of-an-attacker\"\n[[identity.issuers]]\nid = \"other\"\n\
         [identity.issuers.deep]\nx = 1\n[[identity.issuers]]\nid = \"bundled\"\n[identity.issuers.client]\nid = \"b\"\n",
        "[identity]\nissuers = [\n  { id = \"other\" }, # theirs\n  { id = \"bundled\", client.id = \"x\", own = 1 },\n  7,\n]\n",
        "[identity]\nissuers = [ { id = \"other\" } ]\n",
        "[identity]\nissuers = []\n",
        "[identity.issuers]\nid = \"bundled\"\n",
        "identity = 1\nserver = [ { port = 1 } ]\n",
        "[[server]]\nport = 8443\n[server.x]\ny = 1\n",
    ] {
        let merged = merged(&format!("{text}[own]\nx = 1\n"), 8443);
        assert!(merged.contains("[own]\nx = 1\n"), "{merged}");
    }
}

#[test]
fn dlv_6_11_what_the_module_has_in_an_entry_of_ornis_stays() {
    let text =
        "identity.issuers = [ { id = \"bundled\", own = { a.b = 1 }, client.name = \"x\", client.id = \"y\" } ]\n";
    let found = table(&merged(text, 1));
    let issuer = &found["identity"]["issuers"][0];
    assert_eq!(issuer["own"]["a"]["b"].as_integer(), Some(1));
    assert_eq!(issuer["client"]["name"].as_str(), Some("x"));
    // One more issuer goes after the one that is there.
    let mut two = values(1);
    let second = Issuer {
        identifier: IssuerIdentifier::new("second").expect("an identifier"),
        ..two.issuers[0].clone()
    };
    two.issuers.push(second);
    let merged = configuration(&two).merged_into(FILE).expect("merged").expect("changed");
    assert_eq!(lost(FILE, &merged), ["port    = 8443    # the port"]);
    let issuers = &table(&merged)["identity"]["issuers"];
    assert_eq!(issuers[0]["own"].as_array().map(Vec::len), Some(3));
    assert_eq!(issuers[1]["id"].as_str(), Some("second"));
    // Two more at once, among tables with a header and in brackets.
    let third = Issuer {
        identifier: IssuerIdentifier::new("third").expect("an identifier"),
        ..two.issuers[0].clone()
    };
    two.issuers.push(third);
    for text in [
        FILE,
        "identity.issuers = [ { id = \"bundled\" }, ]\n",
        "identity.issuers = []\n",
    ] {
        let configuration = configuration(&two);
        let merged = configuration.merged_into(text).expect("merged").expect("changed");
        assert_eq!(configuration.merged_into(&merged), Ok(None), "{merged}");
        let table = table(&merged);
        let issuers = table["identity"]["issuers"].as_array().expect("a list");
        let identifiers: Vec<_> = issuers.iter().filter_map(|issuer| issuer["id"].as_str()).collect();
        assert_eq!(identifiers, ["bundled", "second", "third"], "{merged}");
    }
    let mut none = values(1);
    none.issuers.clear();
    let merged = configuration(&none)
        .merged_into(&merged)
        .expect("merged")
        .expect("changed");
    assert_eq!(table(&merged)["identity"]["issuers"].as_array().map(Vec::len), Some(0));
}

/// The part of case 15q about a file that is not TOML.
#[test]
fn dlv_6_11_case_15q_a_file_that_is_not_toml_or_that_is_full_of_entries_is_refused() {
    let configuration = configuration(&values(8443));
    let ends = "a = \"e\"s.\nb =, p.z = [2, 2,] }\ni = =\"d\" =\"d\"]\nx=1\n[i.t]\n ]\n";
    for text in [
        // One version of the parser that knows the places ended the program here.
        ends,
        "port",
        "a = 1\na = 2\n",
        "[server\n",
        "a = '\n'",
        "\u{0}",
        &"[".repeat(100_000),
    ] {
        assert_eq!(configuration.merged_into(text), Err(NotMerged::NotToml));
    }
    let many: String = (0..5_000).map(|number| format!("x{number} = \"seer\"\n")).collect();
    let many = configuration.merged_into(&format!("[roles]\n{many}"));
    assert_eq!(many, Err(NotMerged::TooManyChanges));
}

/// The largest file that is read, with as many entries of the module as are put right: each reading takes its time, and all
/// that is there goes in a few of them.
#[test]
fn dlv_6_11_a_large_file_with_many_entries_is_put_right() {
    let many = |begin: &str, between: &str, end: &str| {
        let roles: Vec<_> = (0..90).map(|number| format!("x{number} = \"seer\"")).collect();
        format!("{begin}{}{end}", roles.join(between))
    };
    let own = format!("[own]\ntext = \"{}\"\n", "x".repeat(900_000));
    for roles in [
        many("[roles]\n", "\n", "\n"),
        many("roles = { ", ", ", " }\n"),
        many("roles.", "\nroles.", "\n"),
        many("[[roles]]\n", "\n[[roles]]\n", "\n"),
        many("[roles.", "\n[roles.", "\n").replace(" = \"seer\"", "]"),
    ] {
        assert!(merged(&format!("{roles}{own}"), 8443).ends_with(&own));
    }
}
