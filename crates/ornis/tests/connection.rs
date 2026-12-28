//! What each module and the provider receive so that persons sign in, with invented modules (ACS-1, IDP-7).
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

use ornis::identity::{
    ProviderInUse, Reached, clients_of, issuer_of, notified_hosts, plan_of, roles_of, without_client,
};
use ornis_access::{Assignment, Mapping, ProductRole, Scope};
use ornis_compatibility::Table;
use ornis_configuration::{Configuration, IdentityPath};
use ornis_findings::Module;
use ornis_identity::{CONSOLE_CLIENT, Secret};
use ornis_module::{Installation, IssuerIdentifier, Layout, Values, configuration_of};
use ornis_release_sheet::{ReleaseSheet, SheetReader};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;

const SERVICE: &str = include_str!("../../../spec/contracts/examples/release-sheet-1/service-1-1.json");
const CONSOLE: &str = "https://office.local:8443";
const PAGES: &str = "https://ceyx.office.local";
const TOKENS: &str = "https://accipiter.office.local:8444";

/// An invented module named `module`, with these bindings.
fn sheet(module: &str, bindings: &Value) -> ReleaseSheet {
    let mut sheet: Value = serde_json::from_str(&SERVICE.replace("accipiter", module)).expect("JSON");
    for (key, value) in bindings.as_object().expect("an object") {
        sheet["configuration"]["bindings"][key] = value.clone();
    }
    sheet["accepts"] = json!([]);
    let bytes = serde_json::to_vec(&sheet).expect("JSON");
    SheetReader::new()
        .expect("a schema")
        .read(&bytes)
        .expect("a valid sheet")
}

/// One module that shows pages and one that takes the tokens of their persons. `reads_the_claim` says that the
/// second one declares the binding of ACS-1.8.
fn installation(reads_the_claim: bool) -> Installation {
    let mut keys = json!({ "client_id": null, "client_secret": null, "groups_claim": null, "scope_ceiling": "most" });
    if reads_the_claim {
        keys["scope_claim"] = json!("claim");
    }
    let tokens = json!({
        "issuer_keys": keys, "issuers": "who", "peers": {}, "peer_places": [], "role_mapping": null,
    });
    let pages = json!({
        "issuer_keys": { "client_id": "client", "client_secret": null, "groups_claim": "groups", "scope_ceiling": null },
        "issuers": "who", "peers": { "accipiter": "source" }, "peer_places": [],
        "role_mapping": { "key": "map", "roles": ["Reader", "Author", "Administrator"] },
    });
    let sheets = vec![sheet("accipiter", &tokens), sheet("ceyx", &pages)];
    Installation::new(Layout::linux(Path::new("/")), sheets, 16 << 30)
}

/// A table whose row states the addresses of the client of `modules` (IDP-7.10), which ask for little.
fn table(modules: &[&str]) -> Table {
    let modules: Vec<_> = modules
        .iter()
        .map(|module| (*module, &["discover", "query"][..]))
        .collect();
    asking(&modules)
}

/// A table whose row states the client of each module of `clients`, and the scopes that it asks for (ACS-1.11).
fn asking(clients: &[(&str, &[&str])]) -> Table {
    let client = |scopes: &[&str]| {
        let scopes: Vec<_> = scopes.iter().map(|scope| format!("accipiter:{scope}")).collect();
        json!({ "redirect_paths": ["/back"], "sign_out_paths": ["/"], "back_channel_logout_path": "/ended",
            "offline_access": true, "scopes": scopes })
    };
    let clients: serde_json::Map<String, Value> = clients
        .iter()
        .map(|(module, scopes)| ((*module).to_owned(), client(scopes)))
        .collect();
    let sheet = "0a".repeat(32);
    let table = json!({ "table": 1, "rows": [{
        "ornis": "0.3.0", "status": "current", "delivery_contract": "1.1", "platforms": ["linux-x86-64"],
        "modules": { "accipiter": "0.9.0", "ceyx": "0.9.0" }, "sheets": { "accipiter": sheet, "ceyx": sheet },
        "not_included": ["menura", "mergus", "nucifraga"],
        "bundled_provider": null, "tested_commit": "0123456789abcdef0123456789abcdef01234567", "clients": clients,
    }]});
    Table::read(table.to_string().as_bytes()).expect("a table")
}

/// Case 5t: a module whose addresses nobody stated gets no client, and the console says which.
#[test]
fn idp_7_10_case_5t_a_module_without_an_entry_gets_no_client() {
    let installation = installation(true);
    let identifiers = |modules: &[&str]| -> Vec<String> {
        let table = table(modules);
        let clients = clients_of(&installation, table.rows().first());
        clients.identifiers().into_iter().collect()
    };
    assert_eq!(identifiers(&["ceyx"]), ["ceyx", "ornis-console"]);
    assert_eq!(identifiers(&[]), ["ornis-console"]);
    assert_eq!(clients_of(&installation, None).identifiers().len(), 1);
    assert_eq!(without_client(&installation, &table(&[]).rows()[0]), [Module::Ceyx]);
    assert!(without_client(&installation, &table(&["ceyx"]).rows()[0]).is_empty());
    let mut reached = reached();
    reached.get_mut(&Module::Ceyx).expect("reached").client = None;
    let plan = plan_of(&installation, &reached, "https://office.example", Secret::new("s"), 300);
    assert_eq!(plan.clients.len(), 1, "only the console");
}

fn reached() -> HashMap<Module, Reached> {
    let table = table(&["ceyx"]);
    let row = &table.rows()[0];
    let of = |address: &str, module: Module| Reached {
        address: address.to_owned(),
        client: row.client(module).cloned(),
        secret: Some(Secret::new("a-secret-that-nobody-asked-for")),
    };
    HashMap::from([
        (Module::Accipiter, of(TOKENS, Module::Accipiter)),
        (Module::Ceyx, of(PAGES, Module::Ceyx)),
    ])
}

/// The configuration that `ornis` writes in `module` for `provider`, as TOML.
fn written(installation: &Installation, module: Module, provider: &ProviderInUse) -> toml::Table {
    written_for((installation, &table(&["ceyx"])), module, provider)
}

/// The same, with the clients of the row of `table`.
fn written_for(
    (installation, table): (&Installation, &Table),
    module: Module,
    provider: &ProviderInUse,
) -> toml::Table {
    let identifier = IssuerIdentifier::new("people").expect("an identifier");
    let issuer = issuer_of(
        (installation, &table.rows()[0]),
        module,
        (&identifier, "https://id.office.local"),
        provider,
    );
    let values = Values {
        listen_address: "0.0.0.0".to_owned(),
        listen_port: 443,
        public_url: PAGES.to_owned(),
        issuers: issuer.into_iter().collect(),
        roles: roles_of(installation, module, provider),
        peers: HashMap::new(),
        language: "en".to_owned(),
    };
    let text = configuration_of(installation, module, &values)
        .expect("written")
        .expect("a configuration");
    text.whole().parse().expect("TOML")
}

fn company() -> ProviderInUse {
    let mapping = Mapping::new("g-1".to_owned()).with(ProductRole::Reader, "g-2".to_owned());
    ProviderInUse::Company {
        mapping: mapping.with(ProductRole::Auditor, "g-3".to_owned()),
        clients: HashMap::from([(Module::Ceyx, "pages-of-the-office".to_owned())]),
    }
}

/// The ceiling that `file` has for its one issuer.
fn ceiling(file: &toml::Table) -> Vec<&str> {
    let scopes = file["who"][0]["most"].as_array().expect("a list").iter();
    scopes
        .map(|scope| {
            scope
                .as_str()
                .and_then(|scope| scope.strip_prefix("accipiter:"))
                .expect("a scope")
        })
        .collect()
}

/// Cases 9 and 9c of `access.md`.
#[test]
fn acs_1_4_acs_1_5_acs_1_11_case_9_case_9c_the_ceiling_is_what_the_clients_of_the_row_ask_for() {
    let wide = asking(&[("ceyx", &["audit", "discover", "background"])]);
    let little = table(&["ceyx"]);
    for (reads, row, expected) in [
        (true, &little, &["discover", "query"][..]),
        (false, &little, &["discover", "query"]),
        (true, &wide, &["discover", "background", "audit"]),
        (false, &wide, &["discover"]),
        (true, &table(&[]), &[]),
    ] {
        let installation = installation(reads);
        let file = written_for((&installation, row), Module::Accipiter, &ProviderInUse::Bundled);
        assert_eq!(ceiling(&file), expected);
        assert_eq!(
            file["who"][0].get("claim").and_then(toml::Value::as_str),
            reads.then_some("ornis_scopes")
        );
        // The roles of the model belong to whoever writes the model.
        assert!(!file.to_string().contains("roles_map") && !file.to_string().contains("roles_allow"));
    }
}

/// Case 9i, the part of `ornis`: whatever the provider puts in a token, Accipiter takes only what is in its ceiling.
#[test]
fn acs_1_11_case_9i_the_ceiling_of_a_company_has_no_scope_of_an_administrator_nor_of_an_auditor() {
    let all = ["discover", "query", "export", "background", "operate", "admin", "audit"];
    for (asked, expected) in [
        (&["discover", "query"][..], &["discover", "query"][..]),
        (&all, &["discover", "query", "export", "background"]),
    ] {
        let row = asking(&[("ceyx", asked)]);
        let file = written_for((&installation(true), &row), Module::Accipiter, &company());
        assert_eq!(ceiling(&file), expected);
        assert_eq!(file["who"][0].get("claim"), None, "the company has its own claim");
    }
}

/// Case 9h, the part of `ornis`: two clients of one row, and the ceiling of both together.
#[test]
fn acs_1_11_case_9h_each_client_of_the_row_asks_for_its_own_scopes() {
    let row = asking(&[("accipiter", &["operate", "admin"]), ("ceyx", &["discover", "query"])]);
    let mut keys =
        json!({ "client_id": "client", "client_secret": null, "groups_claim": null, "scope_ceiling": "most" });
    keys["scope_claim"] = json!("claim");
    let own = json!({ "issuer_keys": keys, "issuers": "who", "peers": {}, "peer_places": [], "role_mapping": null });
    let pages = installation(true).sheet(Module::Ceyx).expect("a sheet").clone();
    let layout = Layout::linux(Path::new("/"));
    let installation = Installation::new(layout, vec![sheet("accipiter", &own), pages], 16 << 30);
    let file = written_for((&installation, &row), Module::Accipiter, &ProviderInUse::Bundled);
    assert_eq!(ceiling(&file), ["discover", "query", "operate", "admin"]);
    let clients = clients_of(&installation, row.rows().first());
    let scopes = |client| clients.scopes(client, Assignment::Administrator);
    assert_eq!(scopes("ceyx").as_deref(), Some("accipiter:discover accipiter:query"));
    assert_eq!(
        scopes("accipiter").as_deref(),
        Some("accipiter:operate accipiter:admin")
    );
    assert_eq!(scopes("ornis-console"), None);
}

/// Case 5j of `identity-provider.md`. C6 has no field for introspection, so a module could only be told of it with a key
/// that nobody asked for: the entry has exactly those that its sheet declares.
#[test]
fn idp_7_6_case_5j_no_module_is_told_to_ask_about_a_token() {
    for (module, keys) in [
        (Module::Accipiter, &["claim", "id", "issuer", "most"][..]),
        (Module::Ceyx, &["client", "groups", "id", "issuer"][..]),
    ] {
        let file = written(&installation(true), module, &ProviderInUse::Bundled);
        let entry = file["who"][0].as_table().expect("an entry");
        let found: Vec<&str> = entry.keys().map(String::as_str).collect();
        assert_eq!(found, keys, "{module:?}");
    }
}

#[test]
fn acs_1_4_acs_1_7_acs_1_9_every_group_of_ornis_has_its_role_and_an_auditor_has_none() {
    let file = written(&installation(true), Module::Ceyx, &ProviderInUse::Bundled);
    let roles = file["map"].as_table().expect("a table");
    let expected = [
        ("ornis-administrator", "Administrator"),
        ("ornis-administrator-auditor", "Administrator"),
        ("ornis-author", "Author"),
        ("ornis-author-auditor", "Author"),
        ("ornis-reader", "Reader"),
        ("ornis-reader-auditor", "Reader"),
    ];
    let found: Vec<(&str, &str)> = roles
        .iter()
        .map(|(group, role)| (group.as_str(), role.as_str().expect("text")))
        .collect();
    assert_eq!(found, expected);
    assert_eq!(file["who"][0]["client"].as_str(), Some("ceyx"));
}

/// Case 8 of `access.md`.
#[test]
fn acs_1_6_acs_2_3_case_8_a_group_of_the_company_that_was_not_chosen_is_nowhere() {
    let installation = installation(true);
    let file = written(&installation, Module::Ceyx, &company());
    let roles = file["map"].as_table().expect("a table");
    assert_eq!(roles.len(), 2, "that of the auditors has no role there");
    assert_eq!(
        (roles["g-1"].as_str(), roles["g-2"].as_str()),
        (Some("Administrator"), Some("Reader"))
    );
    assert!(!file.to_string().contains("ornis-") && !file.to_string().contains("finance-admin"));
    // One group with two roles gives the stronger one.
    let ProviderInUse::Company { clients, .. } = company() else {
        unreachable!("a company")
    };
    let mapping = Mapping::new("g".to_owned()).with(ProductRole::Reader, "g".to_owned());
    let twice = ProviderInUse::Company { mapping, clients };
    assert_eq!(roles_of(&installation, Module::Ceyx, &twice)["g"], "Administrator");
}

/// The default path is the bundled provider (INS-6.4).
#[test]
fn idp_1_1_idp_1_2_the_bundled_provider_is_the_default_path() {
    let path = |text: &str| {
        Configuration::parse(text.as_bytes())
            .expect("a configuration")
            .identity
            .path
    };
    assert_eq!(path(""), IdentityPath::Bundled);
    for (word, expected) in [
        ("bundled", IdentityPath::Bundled),
        ("company", IdentityPath::Company),
        ("bridge", IdentityPath::Bridge),
    ] {
        assert_eq!(path(&format!("identity.path = \"{word}\"")), expected);
    }
}

/// The same keys with one provider and with the other: no module knows which one it is.
#[test]
fn idp_1_3_idp_7_3_the_modules_receive_one_format() {
    let installation = installation(false);
    for module in [Module::Accipiter, Module::Ceyx] {
        let keys = |provider| {
            let file = written(&installation, module, provider);
            let entry = file["who"][0].as_table().expect("a table").clone();
            entry.keys().cloned().collect::<Vec<_>>()
        };
        assert_eq!(keys(&ProviderInUse::Bundled), keys(&company()));
    }
    let file = written(&installation, Module::Ceyx, &company());
    assert_eq!(file["who"][0]["client"].as_str(), Some("pages-of-the-office"));
    // A module whose client the company did not make yet has no way to sign in, and no wrong one.
    let ProviderInUse::Company { mapping, .. } = company() else {
        unreachable!("a company")
    };
    let clients = HashMap::new();
    let missing = ProviderInUse::Company { mapping, clients };
    assert!(
        written(&installation, Module::Ceyx, &missing)["who"]
            .as_array()
            .is_some_and(Vec::is_empty)
    );
}

#[test]
fn idp_7_1_idp_7_5_idp_7_8_the_plan_has_a_client_for_each_module_where_persons_sign_in() {
    let plan = plan_of(&installation(true), &reached(), CONSOLE, Secret::new("kept"), 299);
    assert_eq!(plan.token_minutes, 4, "never longer than was asked");
    let [console, pages] = &plan.clients[..] else {
        panic!("{:?}", plan.clients)
    };
    assert_eq!(console.identifier, CONSOLE_CLIENT);
    assert_eq!(console.returns, [format!("{CONSOLE}/signed-in")]);
    assert_eq!(pages.identifier, "ceyx");
    assert_eq!(pages.returns, [format!("{PAGES}/back")]);
    assert_eq!(pages.sign_out_returns, [format!("{PAGES}/")]);
    assert_eq!(pages.sign_out_notice, Some(format!("{PAGES}/ended")));
    // The module takes no secret, so its client is a public one.
    assert_eq!(pages.secret, None);
    assert_eq!(pages.interface.as_deref(), Some(TOKENS));
    assert_eq!(pages.scopes, [Scope::Discover, Scope::Query]);
    assert_eq!(console.scopes, []);
    let resources: Vec<&str> = plan
        .interfaces
        .iter()
        .map(|interface| interface.resource.as_str())
        .collect();
    assert_eq!(resources, [TOKENS]);
    assert_eq!(
        notified_hosts(&plan).into_iter().collect::<Vec<_>>(),
        ["ceyx.office.local"]
    );
}
