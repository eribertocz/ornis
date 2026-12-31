//! What an installation has of invented modules, whose sheets differ from those published (ARC-2.4).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_durable::{Disk, DocumentError, FileName, SimulatedDisk, read_document};
use ornis_findings::Module;
use ornis_module::{
    BindingError, Hold, Hosted, Installation, Issuer, IssuerIdentifier, Layout, Owner, PROVIDER_SETTINGS, Pause,
    ProviderSettings, Purpose, Role, SecretKind, ServiceName, Values, configuration_of, folders_of, issuer_secret,
    may_start, memory_limits, provider_folders, secret_places,
};
use ornis_release_sheet::{ReleaseSheet, SheetReader};
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::time::SystemTime;

const SERVICE: &str = include_str!("../../../spec/contracts/examples/release-sheet-1/service-1-1.json");
const TOOL: &str = include_str!("../../../spec/contracts/examples/release-sheet-1/tool.json");

/// The sheet of an invented module: an example with another name everywhere, changed by `change`.
fn sheet(example: &str, from: &str, module: &str, change: impl FnOnce(&mut Value)) -> ReleaseSheet {
    let mut sheet: Value = serde_json::from_str(&example.replace(from, module)).expect("JSON");
    change(&mut sheet);
    let reader = SheetReader::new().expect("a schema");
    let bytes = serde_json::to_vec(&sheet).expect("JSON");
    reader.read(&bytes).expect("a valid sheet")
}

/// Nucifraga as an invented service: other commands, keys and places than any published module.
fn invented() -> ReleaseSheet {
    sheet(SERVICE, "accipiter", "nucifraga", |sheet| {
        sheet["programs"] = json!([{ "name": "nucifraga-main", "role": "main" }]);
        sheet["commands"]["start"] = json!(["%n $HOME \"go\"", "{configuration}"]);
        sheet["commands"]["probe"] = json!(["alive", "{configuration}"]);
        sheet["stop_seconds"] = json!(77);
        sheet["configuration"]["bindings"] = json!({
            "listen_address": "a.b.address", "listen_port": "a.port", "tls_certificate": "c",
            "tls_key": null, "tls_trust_bundle": null, "tls_reload": "none", "public_url": null,
            "issuers": "who", "language": "tongue", "secret_reference": "file_table",
            "issuer_keys": { "client_id": "x.id", "client_secret": "x.secret", "groups_claim": null, "scope_ceiling": "most" },
            "role_mapping": { "key": "map", "roles": ["seer"] },
            "generated_secrets": [{ "key": "deep.er.key", "bytes": 16 }],
            "peers": { "accipiter": "sibling" },
            "peer_places": [{ "module": "accipiter", "place": "work", "key": "other" }]
        });
        sheet["state"] = json!([
            { "name": "nest", "role": "durable", "configuration_key": "a.nest", "places": ["directory"] },
            { "name": "beside", "role": "cache", "configuration_key": null, "places": ["directory"] }
        ]);
        sheet["accepts"] = json!([]);
    })
}

fn tool_that_serves() -> ReleaseSheet {
    sheet(TOOL, "menura", "menura", |sheet| {
        sheet["commands"]["serve"] = json!(["--forever"]);
    })
}

fn installation() -> Installation {
    let accipiter = sheet(SERVICE, "accipiter", "accipiter", |sheet| {
        sheet["configuration"]["bindings"]["peers"] = json!({});
    });
    // The order of the sheets is not that of the start.
    let sheets = vec![invented(), tool_that_serves(), accipiter];
    Installation::new(Layout::linux(Path::new("/")), sheets, 8 << 30)
}

/// `text` with the paths as Linux writes them: the tests of Windows join them with its own separator.
fn as_on_linux(text: &str) -> String {
    if cfg!(windows) {
        text.replace(r"\\", "/").replace('\\', "/")
    } else {
        text.to_owned()
    }
}

fn values() -> Values {
    Values {
        listen_address: "127.0.0.1".into(),
        listen_port: 8443,
        public_url: "https://n.local".into(),
        issuers: vec![Issuer {
            identifier: IssuerIdentifier::new("bundled").expect("an identifier"),
            issuer: "https://id.local".into(),
            client: "ornis-n".into(),
            groups_claim: "groups".into(),
            scope_ceiling: vec!["read".into()],
            scope_claim: Some("ornis_scopes".into()),
        }],
        roles: [("office".to_owned(), "seer".to_owned())].into(),
        peers: HashMap::from([(Module::Accipiter, "https://a.local".into())]),
        language: "es".into(),
    }
}

#[test]
fn arc_2_4_case_6_and_dlv_6_6_the_configuration_has_only_the_keys_of_the_sheet() {
    let text = configuration_of(&installation(), Module::Nucifraga, &values());
    let text = text.expect("written").expect("a configuration");
    let written: toml::Table = toml::from_str(&as_on_linux(&text.whole())).expect("TOML");
    let expected = toml::toml! {
        c = "/var/lib/ornis/secrets/nucifraga/c"
        map = { office = "seer" }
        other = "/var/lib/ornis/state/accipiter/work"
        sibling = "https://a.local"
        tongue = "es"
        [a]
        port = 8443
        nest = "/var/lib/ornis/state/nucifraga/nest"
        b = { address = "127.0.0.1" }
        [deep.er.key]
        file = "/var/lib/ornis/secrets/nucifraga/deep.er.key"
        [[who]]
        id = "bundled"
        issuer = "https://id.local"
        most = ["read"]
        x = { id = "ornis-n", secret = { file = "/var/lib/ornis/secrets/nucifraga/who.bundled.x.secret" } }
    };
    assert_eq!(written, expected);
    assert_eq!(configuration_of(&installation(), Module::Menura, &values()), Ok(None));
    assert_eq!(configuration_of(&installation(), Module::Ceyx, &values()), Ok(None));
}

#[test]
fn dlv_6_7_a_role_that_is_not_published_and_keys_in_conflict_are_refused() {
    let mut other = values();
    other.roles.insert("office".into(), "owner".into());
    assert_eq!(
        configuration_of(&installation(), Module::Nucifraga, &other),
        Err(BindingError::Role("owner".into()))
    );
    for key in ["a", "a.port", "a.port.deeper"] {
        let sheet = sheet(SERVICE, "accipiter", "ceyx", |sheet| {
            sheet["configuration"]["bindings"]["listen_address"] = json!("a.port");
            sheet["configuration"]["bindings"]["listen_port"] = json!(key);
        });
        let installation = Installation::new(Layout::linux(Path::new("/")), vec![sheet], 1);
        assert_eq!(
            configuration_of(&installation, Module::Ceyx, &values()),
            Err(BindingError::Conflict(key.into()))
        );
    }
}

#[test]
fn prc_5_7_the_secret_places_are_those_of_the_sheet() {
    let layout = Layout::linux(Path::new("/"));
    let owner = Owner::Module(Module::Nucifraga);
    let places = secret_places(&invented(), owner, &layout);
    let places: Vec<_> = places.iter().map(|place| (place.key.as_str(), place.kind)).collect();
    assert_eq!(
        places,
        [
            ("deep.er.key", SecretKind::Generated(16)),
            ("c", SecretKind::Certificate)
        ]
    );
    for wrong in ["", "../x", "a/b", "A", "a.b", &"a".repeat(33)] {
        assert_eq!(IssuerIdentifier::new(wrong), None, "{wrong}");
    }
    let issuer = IssuerIdentifier::new("one").expect("an identifier");
    let place = issuer_secret(&invented(), owner, &layout, &issuer).expect("a place");
    assert_eq!(
        place.path,
        Path::new("/var/lib/ornis/secrets/nucifraga/who.one.x.secret")
    );
    assert_eq!(issuer_secret(&tool_that_serves(), owner, &layout, &issuer), None);
}

#[test]
fn prc_1_1_and_prc_2_4_case_3_every_service_its_account_and_its_order() {
    let services = installation().services();
    let names: Vec<&str> = services.iter().map(|service| service.name.as_str()).collect();
    let running = &names[..7];
    assert_eq!(
        running,
        [
            "ornis-updater",
            "ornis",
            "ornis-issuing-helper",
            "ornis-backup-helper",
            "ornis-accipiter",
            "ornis-nucifraga",
            "ornis-menura"
        ]
    );
    let after = |name: &str| {
        let service = services.iter().find(|service| service.name.as_str() == name);
        service
            .expect("a service")
            .hosted
            .after
            .as_ref()
            .map(ServiceName::as_str)
    };
    assert_eq!(after("ornis-accipiter"), None);
    assert_eq!(after("ornis-nucifraga"), Some("ornis-accipiter"));
    // Case 3c: a tool waits for no other, and no other waits for it.
    assert_eq!(after("ornis-menura"), None);
    for command in ["backup", "check-configuration", "restore", "verify-backup", "version"] {
        let name = format!("ornis-accipiter-{command}");
        let command = services.iter().find(|service| service.name.as_str() == name);
        let command = command.expect("a command");
        assert_eq!((command.role, command.hosted.held_as.as_ref()), (Role::Command, None));
    }
    assert!(!names.contains(&"ornis-accipiter-probe") && !names.contains(&"ornis-accipiter-start"));
}

#[test]
fn arc_2_4_the_service_is_what_the_sheet_says() {
    let services = installation().services();
    let service = services
        .iter()
        .find(|service| service.name.as_str() == "ornis-nucifraga");
    let service = service.expect("a service");
    let hosted = &service.hosted;
    assert_eq!(
        hosted.program,
        Path::new("/opt/ornis/programs/current/nucifraga/nucifraga-main")
    );
    let configuration = "/etc/ornis/nucifraga/nucifraga.toml";
    let as_on_linux_all = |words: &[String]| -> Vec<String> { words.iter().map(|word| as_on_linux(word)).collect() };
    assert_eq!(as_on_linux_all(&hosted.arguments), ["%n $HOME \"go\"", configuration]);
    assert_eq!(
        hosted.probe.as_deref().map(as_on_linux_all),
        Some(vec!["alive".into(), configuration.into()])
    );
    assert_eq!(
        (hosted.stop_seconds, hosted.held_as.as_deref()),
        (77, Some("nucifraga"))
    );
    assert_eq!(hosted.exit_codes[&2], "Start-up failed");
    // The folder of the configuration is a place, because the sheet says so (DLV-9.6).
    let writes: Vec<_> = service
        .writes
        .iter()
        .map(|path| as_on_linux(&path.display().to_string()))
        .collect();
    assert_eq!(
        writes,
        [
            "/var/lib/ornis/state/nucifraga/nest",
            "/etc/ornis/nucifraga",
            "/var/lib/ornis/exchange/nucifraga",
            "/var/log/ornis/nucifraga"
        ]
    );
    assert_eq!(service.groups, ["ornis-accipiter-1"]);
}

#[test]
fn prc_8_1_the_logs_of_a_service_and_its_commands_stay_under_the_limit() {
    let services = installation().services();
    for module in ["accipiter", "nucifraga", "menura"] {
        let of_module = services.iter().filter(|service| service.owner.as_str() == module);
        assert_eq!(
            of_module.map(|service| service.hosted.log_bytes).sum::<u64>(),
            200_000_000
        );
    }
}

#[test]
fn prc_5_9_every_folder_comes_after_the_one_that_holds_it() {
    for layout in [
        Layout::linux(Path::new("/")),
        Layout::windows(Path::new("p"), Path::new("d")),
    ] {
        let sheets = vec![invented()];
        let folders = folders_of(&Installation::new(layout.clone(), sheets, 1));
        let every: BTreeSet<_> = folders.iter().map(|folder| &folder.path).collect();
        let mut seen = BTreeSet::new();
        for folder in &folders {
            let parent = folder.path.parent().expect("a parent").to_owned();
            let is_first = matches!(folder.purpose, Purpose::Shared | Purpose::Programs) && !every.contains(&parent);
            assert!(is_first || seen.contains(&parent), "{folder:?}");
            assert!(seen.insert(folder.path.clone()), "twice: {folder:?}");
        }
    }
    let folders = folders_of(&installation());
    let purpose = |path: &str| {
        let folder = folders.iter().find(|folder| folder.path == Path::new(path));
        folder.expect("a folder").purpose.clone()
    };
    let read = Purpose::Place(Some("ornis-accipiter-1".into()));
    assert_eq!(purpose("/var/lib/ornis/state/accipiter/work"), read);
    assert_eq!(purpose("/var/lib/ornis/state/accipiter/durable"), Purpose::Place(None));
    assert_eq!(purpose("/var/lib/ornis/state/accipiter"), Purpose::Places(true));
    assert_eq!(purpose("/var/lib/ornis/state/nucifraga"), Purpose::Places(false));
}

/// On Windows an account exists only with its service, and the folders of an account that does not exist cannot be made.
#[test]
fn prc_5_4_every_account_of_a_folder_is_that_of_a_service() {
    let tool = sheet(TOOL, "menura", "menura", |sheet| {
        sheet["commands"].as_object_mut().expect("commands").remove("serve");
    });
    assert!(tool.commands().start.is_none() && tool.commands().serve.is_none());
    for layout in [
        Layout::linux(Path::new("/")),
        Layout::windows(Path::new("p"), Path::new("d")),
    ] {
        let accipiter = sheet(SERVICE, "accipiter", "accipiter", |_| {});
        let sheets = vec![invented(), tool.clone(), accipiter];
        let installation = Installation::new(layout, sheets, 1).with_provider(Some(true));
        let services = installation.services();
        let known: BTreeSet<_> = services.iter().map(|service| &service.name).collect();
        let folders = folders_of(&installation);
        assert!(
            folders
                .iter()
                .any(|folder| folder.owner == Owner::Module(Module::Menura))
        );
        for folder in &folders {
            for account in folder.accounts.iter().chain(&folder.readers) {
                assert!(known.contains(account), "{account} of {}", folder.path.display());
            }
        }
        let menura = Owner::Module(Module::Menura);
        assert!(!known.contains(&menura.service()));
    }
}

#[test]
fn prc_5_9_the_folders_of_windows_are_under_those_that_the_system_states() {
    let layout = Layout::windows(Path::new("P"), Path::new("D"));
    let service = Owner::Module(Module::Ceyx);
    assert_eq!(
        layout.program(service, "ceyx"),
        Path::new("P").join("Ornis/programs/current/ceyx/ceyx.exe")
    );
    assert_eq!(layout.secrets(service), Path::new("D").join("Ornis/secrets/ceyx"));
    assert_eq!(layout.call(), Path::new(r"\\.\pipe\ornis-updater"));
}

#[test]
fn prc_6_1_the_limit_is_the_greater_of_twice_the_need_and_the_share() {
    const MIB: u64 = 1 << 20;
    // 4 GiB: 3 GiB to share, one part and three parts.
    assert_eq!(memory_limits(&[256, 768], 4096 * MIB), [768 * MIB, 2304 * MIB]);
    // A small computer: twice what each needs.
    assert_eq!(memory_limits(&[256, 768], 1024 * MIB), [512 * MIB, 1536 * MIB]);
    assert_eq!(memory_limits(&[], 1), Vec::<u64>::new());
    assert_eq!(memory_limits(&[u64::MAX, u64::MAX], u64::MAX), [u64::MAX, u64::MAX]);
}

/// Every service of a module has it, its commands too, and nothing of `ornis` itself.
#[test]
fn prc_6_2_each_service_of_a_module_has_a_limit_of_processes() {
    let sheets = || vec![invented(), tool_that_serves()];
    for (layout, limit) in [
        (Layout::linux(Path::new("/")), 1024),
        (Layout::windows(Path::new("p"), Path::new("d")), 128),
    ] {
        for service in Installation::new(layout, sheets(), 1).services() {
            let is_of_a_module = matches!(service.owner, Owner::Module(_));
            let expected = is_of_a_module.then_some(limit);
            assert_eq!(service.hosted.most_processes, expected, "{}", service.name);
            // In place of its service, a command has the same one.
            let mut command = service.hosted;
            command.becomes_command(Vec::new());
            assert_eq!(command.most_processes, expected);
        }
    }
}

/// What the module of a shared configuration writes, `ornis` reads (DLV-6.11).
#[test]
fn dlv_6_11_the_files_of_a_module_whose_configuration_is_its_place_are_read_by_its_group() {
    let services = installation().services();
    let is_read = |name: &str| {
        let service = services.iter().find(|service| service.name.as_str() == name);
        service.expect("a service").is_read
    };
    assert!(is_read("ornis-nucifraga") && is_read("ornis-nucifraga-restore"));
    assert!(!is_read("ornis-menura"));
}

fn hold(task: &str, services: &[&str]) -> Result<Option<Hold>, DocumentError> {
    let services = services.iter().map(|name| (*name).to_owned()).collect();
    Ok(Some(Hold::new(task.into(), services)))
}

#[test]
fn prc_7_3_and_prc_7_8_a_held_service_starts_only_with_the_permission_of_its_task() {
    let unreadable = || Err(DocumentError::Format);
    let held = hold("a", &["ceyx", "accipiter"]);
    let paused = |services: &[&str]| {
        let services = services.iter().map(|name| (*name).to_owned()).collect();
        Ok(Some(Pause::new(SystemTime::UNIX_EPOCH, services)))
    };
    for (hold, permission, starts) in [
        (Ok(None), Ok(None), true),
        (Ok(None), unreadable(), true),
        (hold("a", &["accipiter"]), Ok(None), true),
        (held.clone(), Ok(None), false),
        (held.clone(), hold("a", &["ceyx"]), true),
        (held.clone(), hold("a", &["accipiter"]), false),
        (held.clone(), hold("b", &["ceyx"]), false),
        (held, unreadable(), false),
        (unreadable(), hold("a", &["ceyx"]), false),
    ] {
        assert_eq!(
            may_start("ceyx", &hold, &permission, &Ok(None)),
            starts,
            "{hold:?} {permission:?}"
        );
        assert_eq!(may_start("ceyx", &hold, &permission, &paused(&["accipiter"])), starts);
        // A pause stops what no task holds, and only a task that opens the service starts it meanwhile (PRC-3.2).
        let is_opened = starts && matches!(&hold, Ok(Some(hold)) if hold.services.contains("ceyx"));
        for pause in [paused(&["ceyx"]), Err(DocumentError::Format)] {
            assert_eq!(
                may_start("ceyx", &hold, &permission, &pause),
                is_opened,
                "{hold:?} {permission:?}"
            );
        }
    }
}

#[test]
fn arc_2_5_the_hold_of_the_engine_is_read_and_one_of_another_version_is_not() {
    let example = include_bytes!("../../ornis-task/contract/examples/hold-1.json");
    let (disk, name) = (SimulatedDisk::new(), FileName::new("hold.json").expect("a name"));
    let read = || read_document::<Hold>(&disk, &name);
    disk.write(&name, example).expect("written");
    let services = read().expect("readable").expect("a hold").services;
    assert!(services.contains("service-two"));
    for wrong in [&example[..20], b"{\"version\":2,\"task\":\"a\",\"services\":[]}"] {
        disk.write(&name, wrong).expect("written");
        assert_eq!(read(), Err(DocumentError::Format));
    }
}

/// The members of a JSON object.
fn members(object: &Value) -> BTreeSet<&String> {
    object.as_object().expect("an object").keys().collect()
}

#[test]
fn arc_2_5_what_the_service_host_reads_is_a_contract() {
    let schema: Value = serde_json::from_str(include_str!("../contract/service-1.schema.json")).expect("JSON");
    let example = include_str!("../contract/examples/service-1.json");
    let document: Value = serde_json::from_str(example).expect("JSON");
    let hosted: Hosted = serde_json::from_str(example).expect("the example is read");
    let services = installation().with_provider(Some(true)).services();
    let written = services
        .iter()
        .map(|service| serde_json::to_value(&service.hosted).expect("JSON"));
    for written in written.chain([document, serde_json::to_value(&hosted).expect("JSON")]) {
        assert_eq!(members(&written), members(&schema["properties"]));
        assert_eq!(
            schema["required"].as_array().expect("a list").len(),
            members(&written).len()
        );
    }
    for wrong in ["\"version\": 1", "\"stop_seconds\": 30"] {
        let other = example.replacen(wrong, "\"version\": 2", 1);
        assert!(serde_json::from_str::<Hosted>(&other).is_err(), "{wrong}");
    }
}

/// Case 5 of `identity-provider.md`: with the row come its account and its service, which has no settings, and no
/// folder of it.
#[test]
fn idp_4_2_idp_4_3_case_5_nothing_of_the_provider_exists_until_it_is_on() {
    let without = installation();
    assert!(
        without
            .services()
            .iter()
            .all(|service| service.owner != Owner::Provider)
    );
    let off = installation().with_provider(Some(false));
    assert_eq!(folders_of(&off), folders_of(&without));
    let services = off.services();
    let of_it: Vec<_> = services
        .iter()
        .filter(|service| service.owner == Owner::Provider)
        .collect();
    let names: Vec<&str> = of_it.iter().map(|service| service.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "ornis-provider",
            "ornis-provider-export",
            "ornis-provider-import",
            "ornis-provider-rotate-key"
        ]
    );
    // It starts before the modules (PRC-2.4), and only `ornis` and it may read what one writes for the other.
    let first = services
        .iter()
        .find(|service| service.role == Role::Module && service.owner != Owner::Provider);
    let after = first.expect("a module").hosted.after.as_ref();
    assert_eq!(after.map(ServiceName::as_str), Some("ornis-provider"));
    assert!(services[1].groups.contains(&"ornis-provider".to_owned()));

    let on = installation().with_provider(Some(true));
    let folders = folders_of(&on);
    assert_eq!(
        folders.len(),
        folders_of(&off).len() + provider_folders(on.layout()).len()
    );
    for service in of_it {
        let settings = service.hosted.settings.as_ref().expect("settings");
        assert!(folders.iter().any(|folder| settings.file.starts_with(&folder.path)));
        assert_eq!(settings.names.len(), PROVIDER_SETTINGS.len(), "no name twice");
        // What the updater gives lies in folders of the provider alone.
        for (name, path) in &settings.own {
            assert!(
                service
                    .hosted
                    .settings
                    .as_ref()
                    .is_some_and(|settings| !settings.names.contains(name))
            );
            assert!(
                folders
                    .iter()
                    .any(|folder| { folder.owner == Owner::Provider && Path::new(path).starts_with(&folder.path) })
            );
        }
    }
}

#[test]
fn arc_2_5_the_settings_of_the_provider_are_a_contract() {
    let schema: Value =
        serde_json::from_str(include_str!("../contract/provider-settings-1.schema.json")).expect("JSON");
    let example = include_str!("../contract/examples/provider-settings-1.json");
    let read: ProviderSettings = serde_json::from_str(example).expect("the example is read");
    let written = serde_json::to_value(&read).expect("JSON");
    assert_eq!(written, serde_json::from_str::<Value>(example).expect("JSON"));
    assert_eq!(members(&written), members(&schema["properties"]));
    assert!(
        read.settings
            .keys()
            .all(|name| PROVIDER_SETTINGS.contains(&name.as_str()))
    );
}

#[test]
fn prc_5_9_a_name_of_a_service_is_one_of_ornis() {
    let name = |text: &str| ServiceName::try_from(text.to_owned()).is_ok();
    for right in ["ornis", "ornis-ceyx", "ornis-ceyx-check-configuration"] {
        assert!(name(right), "{right}");
    }
    for wrong in [
        "",
        "ornis-",
        "sshd",
        "ornis.service",
        "ornis-x;y",
        "ornis-../a",
        "-ornis",
        "ornisx",
    ] {
        assert!(!name(wrong), "{wrong}");
    }
}
