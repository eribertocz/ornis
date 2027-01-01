//! The workspace: its toolchain (ENG-1.1), its lints (ENG-1.2, ENG-1.8) and the graph of its
//! crates (ENG-1.4), read from `cargo metadata` and `architecture/crates.toml`.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

type Graph = BTreeMap<String, BTreeSet<String>>;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(relative: &str) -> String {
    std::fs::read_to_string(root().join(relative)).expect("a file of the workspace is readable")
}

/// The crates of the workspace, as `cargo metadata` describes them.
fn packages() -> Vec<Value> {
    packages_of(&root())
}

/// The crates of the workspace or of the crate in `folder`.
fn packages_of(folder: &Path) -> Vec<Value> {
    let output = Command::new(env!("CARGO"))
        .args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--offline",
            "--manifest-path",
        ])
        .arg(folder.join("Cargo.toml"))
        .output()
        .expect("cargo metadata runs");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let metadata: Value = serde_json::from_slice(&output.stdout).expect("cargo metadata is JSON");
    metadata["packages"].as_array().expect("packages is a list").clone()
}

/// The workspace crates and the workspace crates each one depends on, of any kind.
fn actual_graph() -> Graph {
    let packages = packages();
    let names: BTreeSet<String> = packages
        .iter()
        .map(|package| package["name"].as_str().expect("a name").to_owned())
        .collect();
    packages
        .iter()
        .map(|package| {
            let dependencies = package["dependencies"].as_array().expect("dependencies is a list");
            let internal = dependencies
                .iter()
                .map(|dependency| dependency["name"].as_str().expect("a name").to_owned())
                .filter(|name| names.contains(name))
                .collect();
            (package["name"].as_str().expect("a name").to_owned(), internal)
        })
        .collect()
}

/// The crates and allowed dependencies of `architecture/crates.toml`.
fn allowed_graph(text: &str) -> Graph {
    let document: toml::Table = toml::from_str(text).expect("crates.toml is TOML");
    let crates = document["crates"].as_table().expect("a [crates] table");
    crates
        .iter()
        .map(|(name, entry)| {
            let allowed = entry["depends_on"].as_array().expect("depends_on is a list");
            let allowed = allowed
                .iter()
                .map(|item| item.as_str().expect("a crate name").to_owned())
                .collect();
            (name.clone(), allowed)
        })
        .collect()
}

/// The layer of each crate of `architecture/crates.toml` (ARC-2.1).
fn layers(text: &str) -> BTreeMap<String, String> {
    let document: toml::Table = toml::from_str(text).expect("crates.toml is TOML");
    let crates = document["crates"].as_table().expect("a [crates] table");
    crates
        .iter()
        .map(|(name, entry)| (name.clone(), entry["layer"].as_str().expect("a layer").to_owned()))
        .collect()
}

/// The layers a layer may use: those above it in the table of ARC-2.1, and the wrappers of the
/// system where that layer may touch the system.
fn usable_layers(layer: &str) -> &'static [&'static str] {
    let known: Option<&'static [&'static str]> = match layer {
        "system" => Some(&[]),
        "foundation" => Some(&["system"]),
        "rules" => Some(&["foundation", "delivery"]),
        "doors" => Some(&["foundation", "rules", "system", "delivery"]),
        "tasks" => Some(&["foundation", "rules", "doors"]),
        "programs" => Some(&["foundation", "rules", "doors", "tasks", "system", "delivery"]),
        "delivery" => Some(&["foundation", "delivery"]),
        _ => None,
    };
    known.expect("a layer of ARC-2.1")
}

/// Edges inside one layer that are older than the layers.
const OLDER_EDGES: [(&str, &str); 1] = [("ornis-authority", "ornis-names")];

/// Every edge of `graph` that goes to a layer not above that of its crate.
fn layer_problems(graph: &Graph, layers: &BTreeMap<String, String>) -> Vec<String> {
    let mut problems = Vec::new();
    for (name, dependencies) in graph {
        let usable = usable_layers(&layers[name]);
        for dependency in dependencies {
            let older = OLDER_EDGES.contains(&(name.as_str(), dependency.as_str()));
            if !older && !usable.contains(&layers[dependency].as_str()) {
                problems.push(format!("layer not above: {name} -> {dependency}"));
            }
        }
    }
    problems
}

/// Every problem of the actual graph against the allowed one, and every cycle of the allowed one.
fn graph_problems(actual: &Graph, allowed: &Graph) -> Vec<String> {
    let mut problems = Vec::new();
    for name in actual.keys().filter(|name| !allowed.contains_key(*name)) {
        problems.push(format!("crate not in architecture/crates.toml: {name}"));
    }
    for name in allowed.keys().filter(|name| !actual.contains_key(*name)) {
        problems.push(format!(
            "crate of architecture/crates.toml not in the workspace: {name}"
        ));
    }
    for (name, dependencies) in actual {
        let permitted = allowed.get(name).cloned().unwrap_or_default();
        for dependency in dependencies.difference(&permitted) {
            problems.push(format!("dependency not allowed: {name} -> {dependency}"));
        }
    }
    for name in allowed.keys() {
        if reaches(allowed, name, name, &mut BTreeSet::new()) {
            problems.push(format!("dependency cycle through {name}"));
        }
    }
    problems
}

fn reaches(graph: &Graph, from: &str, target: &str, seen: &mut BTreeSet<String>) -> bool {
    let Some(next) = graph.get(from) else { return false };
    next.iter()
        .any(|name| name == target || (seen.insert(name.clone()) && reaches(graph, name, target, seen)))
}

fn graph(edges: &[(&str, &[&str])]) -> Graph {
    edges
        .iter()
        .map(|(name, dependencies)| {
            (
                name.to_string(),
                dependencies.iter().map(|item| item.to_string()).collect(),
            )
        })
        .collect()
}

#[test]
fn eng_1_4_the_workspace_graph_is_the_allowed_one() {
    let allowed = allowed_graph(&read("architecture/crates.toml"));
    assert_eq!(graph_problems(&actual_graph(), &allowed), Vec::<String>::new());
}

#[test]
fn arc_2_1_every_crate_uses_only_the_layers_above_its_own() {
    let text = read("architecture/crates.toml");
    assert_eq!(
        layer_problems(&allowed_graph(&text), &layers(&text)),
        Vec::<String>::new()
    );
}

#[test]
fn arc_2_1_case_3_a_rules_crate_that_depends_on_a_door_fails() {
    let named = |pairs: &[(&str, &str)]| -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(name, layer)| (name.to_string(), layer.to_string()))
            .collect()
    };
    let layers = named(&[
        ("a-rule", "rules"),
        ("a-door", "doors"),
        ("a-task", "tasks"),
        ("base", "foundation"),
    ]);
    let actual = graph(&[
        ("a-rule", &["a-door", "base"]),
        ("a-door", &["a-rule"]),
        ("a-task", &["a-door"]),
        ("base", &["a-task"]),
    ]);
    assert_eq!(
        layer_problems(&actual, &layers),
        vec!["layer not above: a-rule -> a-door", "layer not above: base -> a-task"]
    );
}

#[test]
fn eng_1_4_an_edge_not_allowed_fails() {
    let allowed = graph(&[("a", &[]), ("b", &["a"])]);
    let actual = graph(&[("a", &["b"]), ("b", &["a"])]);
    assert_eq!(
        graph_problems(&actual, &allowed),
        vec!["dependency not allowed: a -> b"]
    );
}

#[test]
fn eng_1_4_a_crate_missing_from_the_architecture_fails() {
    let allowed = graph(&[("a", &[])]);
    let actual = graph(&[("a", &[]), ("c", &[])]);
    assert_eq!(
        graph_problems(&actual, &allowed),
        vec!["crate not in architecture/crates.toml: c"]
    );
}

#[test]
fn eng_1_4_a_cycle_in_the_architecture_fails() {
    let allowed = graph(&[("a", &["b"]), ("b", &["a"])]);
    let actual = graph(&[("a", &[]), ("b", &[])]);
    assert_eq!(
        graph_problems(&actual, &allowed),
        vec!["dependency cycle through a", "dependency cycle through b"]
    );
}

/// The names of what opens a connection, or resolves a name to open one. The name alone is refused,
/// not the call: an import, a list of imports, an alias or another name for it says it too.
const OUTBOUND_NAMES: [&str; 14] = [
    "HttpsConnector",
    "SystemNetwork",
    "TcpSocket",
    "TcpStream",
    "ToSocketAddrs",
    "UdpSocket",
    "UnixDatagram",
    "hyper",
    "hyper_rustls",
    "hyper_util",
    "lookup_host",
    "mio",
    "socket2",
    "to_socket_addrs",
];

/// The libraries that open connections, which only [`OUTBOUND_CRATES`] may depend on. The feature
/// `net` of `tokio` is one more.
const NETWORK_LIBRARIES: [&str; 14] = [
    "async-net",
    "curl",
    "h2",
    "h3",
    "hyper",
    "hyper-rustls",
    "hyper-util",
    "mio",
    "quinn",
    "reqwest",
    "socket2",
    "tokio-rustls",
    "tokio-tungstenite",
    "ureq",
];

/// The crates that may: the door itself, and the program `ornis-delivery`, which is not `ornis` and
/// has its own rule (DLV-14.15).
const OUTBOUND_CRATES: [&str; 2] = ["ornis-delivery", "ornis-outbound"];

/// The door that listens for the browsers (ADM-1.4), with the libraries that it may use for that and the one name that they give
/// it. It opens no connection: its `hyper` has no feature `client`, and its code no word of [`OPENS`].
const LISTENING_CRATE: &str = "ornis-console";
const LISTENS_WITH: [&str; 4] = ["hyper", "hyper-util", "tokio", "tokio-rustls"];
/// The words of those libraries that open a connection.
const OPENS: [&str; 6] = [
    "TcpSocket",
    "TlsConnector",
    "client",
    "connect",
    "legacy",
    "lookup_host",
];

/// The one name of a socket that a door of the local network uses, which opens no connection of CFG-3:
/// `ornis-names` asks the network for its own names with a multicast question that no router forwards
/// (NET-2.1), and `ornis-ports` only looks whether a port of this computer is free (INS-5.1), with the
/// feature `net` of `tokio`. Any other name of the lists is refused to both, as to every crate.
const LOCAL_SOCKETS: [(&str, &str); 2] = [("ornis-names", "UdpSocket"), ("ornis-ports", "TcpSocket")];

/// Whether `name` in the crate `package` is the socket of a door of the local network.
fn is_local_socket(package: &str, name: &str) -> bool {
    let listens = package == LISTENING_CRATE && (LISTENS_WITH.contains(&name) || name == "hyper_util");
    listens || LOCAL_SOCKETS.contains(&(package, name)) || (package, name) == ("ornis-ports", "tokio")
}

/// The Rust files of the program of `package`, with their contents: every one of its folder but
/// those of its tests, `build.rs` included, and any other that its manifest names.
fn code_of(package: &Value) -> Vec<(PathBuf, String)> {
    let manifest = Path::new(package["manifest_path"].as_str().expect("a path"));
    let folder = manifest.parent().expect("a folder");
    let tests = ["tests", "benches", "examples"].map(|name| folder.join(name));
    let mut code = sources(folder);
    code.retain(|(path, _)| !tests.iter().any(|tests| path.starts_with(tests)));
    for target in package["targets"].as_array().expect("targets is a list") {
        let path = PathBuf::from(target["src_path"].as_str().expect("a path"));
        if !path.starts_with(folder) {
            let text = std::fs::read_to_string(&path).expect("a source file is text");
            code.push((path, text));
        }
    }
    code
}

/// The Rust files under `folder`, with their contents.
fn sources(folder: &Path) -> Vec<(PathBuf, String)> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).expect("a folder of the workspace is readable") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            found.extend(sources(&path));
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            let text = std::fs::read_to_string(&path).expect("a source file is text");
            found.push((path, text));
        }
    }
    found
}

/// Every name of `OUTBOUND_NAMES` in the code of `text`, its comments left out.
fn outbound_names(text: &str) -> Vec<&'static str> {
    let code = text.lines().filter(|line| !line.trim_start().starts_with("//"));
    let words: BTreeSet<&str> = code
        .flat_map(|line| line.split(|letter: char| !letter.is_ascii_alphanumeric() && letter != '_'))
        .collect();
    OUTBOUND_NAMES.into_iter().filter(|name| words.contains(name)).collect()
}

/// Every library of the network that `package` depends on, its tests left out.
fn network_libraries(package: &Value) -> Vec<String> {
    let dependencies = package["dependencies"].as_array().expect("dependencies is a list");
    let opens = |dependency: &&Value| {
        let name = dependency["name"].as_str().expect("a name");
        let features = dependency["features"].as_array().expect("features is a list");
        let with_net = ["net", "full"].iter().any(|net| features.contains(&(*net).into()));
        dependency["kind"] != "dev" && (NETWORK_LIBRARIES.contains(&name) || name == "tokio" && with_net)
    };
    let found = dependencies.iter().filter(opens);
    found
        .map(|dependency| dependency["name"].as_str().expect("a name").to_owned())
        .collect()
}

#[test]
fn cfg_3_1_and_exp_6_1_only_the_door_opens_outbound_connections() {
    for package in packages() {
        let name = package["name"].as_str().expect("a name");
        if OUTBOUND_CRATES.contains(&name) {
            continue;
        }
        let mut libraries = network_libraries(&package);
        libraries.retain(|library| !is_local_socket(name, library));
        assert_eq!(libraries, Vec::<String>::new(), "{name}");
        for (path, text) in code_of(&package) {
            let mut names = outbound_names(&text);
            names.retain(|found| !is_local_socket(name, found));
            assert_eq!(names, Vec::<&str>::new(), "{}", path.display());
        }
    }
    let door = sources(&root().join("crates/ornis-outbound/src"));
    assert!(door.iter().any(|(_, text)| !outbound_names(text).is_empty()));
}

#[test]
fn cfg_3_1_the_door_of_the_browsers_opens_no_connection() {
    let packages = packages();
    let package = packages.iter().find(|package| package["name"] == LISTENING_CRATE);
    let package = package.expect("the crate of the console");
    for dependency in package["dependencies"].as_array().expect("dependencies is a list") {
        let features = dependency["features"].as_array().expect("features is a list");
        let opens = |feature: &Value| {
            feature
                .as_str()
                .is_some_and(|feature| feature.starts_with("client") || feature == "full")
        };
        assert!(
            dependency["kind"] == "dev" || !features.iter().any(opens),
            "{}",
            dependency["name"]
        );
    }
    for (path, text) in code_of(package) {
        let code = text.lines().filter(|line| !line.trim_start().starts_with("//"));
        for word in code.flat_map(|line| line.split(|letter: char| !letter.is_ascii_alphanumeric() && letter != '_')) {
            assert!(!OPENS.contains(&word), "{}: {word}", path.display());
        }
    }
}

#[test]
fn cfg_3_1_a_connection_opened_anywhere_else_is_found() {
    for (text, found) in [
        ("// TcpStream::connect\nlet a = 1;", vec![]),
        ("let hyperbola = my_socket2;", vec![]),
        ("std::net::TcpStream::connect(\"host:1\");", vec!["TcpStream"]),
        ("use hyper_util::{client::legacy::Client, rt};", vec!["hyper_util"]),
        ("use tokio::net::TcpStream as Socket;", vec!["TcpStream"]),
        ("use tokio::{\n    net::{self, UdpSocket},\n};", vec!["UdpSocket"]),
        ("type Socket = std::net::TcpStream;", vec!["TcpStream"]),
        ("let socket = socket2::Socket::new();", vec!["socket2"]),
    ] {
        assert_eq!(outbound_names(text), found, "{text}");
    }
}

#[test]
fn cfg_3_1_a_library_of_the_network_in_another_manifest_is_found() {
    let dependency = |name: &str, kind: Option<&str>, features: &[&str]| {
        let package = serde_json::json!({ "dependencies": [{ "name": name, "kind": kind, "features": features }] });
        network_libraries(&package)
    };
    assert_eq!(dependency("socket2", None, &[]), ["socket2"]);
    assert_eq!(dependency("hyper-util", Some("build"), &[]), ["hyper-util"]);
    assert_eq!(dependency("tokio", None, &["rt", "net"]), ["tokio"]);
    assert_eq!(dependency("tokio", None, &["rt", "signal"]), Vec::<String>::new());
    assert_eq!(dependency("tokio", Some("dev"), &["net"]), Vec::<String>::new());
}

/// The libraries that only their doors name (TEC-1), so that another can take their place.
const DOORS: [(&str, &[&str]); 9] = [
    ("hickory-proto", &["ornis-issuing-helper"]),
    ("instant-acme", &["ornis-acme"]),
    ("jiff", &["ornis-clock"]),
    ("jsonwebtoken", &["ornis-identity"]),
    ("lettre", &["ornis-mail"]),
    ("mdns-sd", &["ornis-names"]),
    (
        "rustix",
        &[
            "ornis-clock",
            "ornis-durable",
            "ornis-local-call",
            "ornis-service-host",
            "ornis-services",
        ],
    ),
    ("tray-icon", &["ornis-tray"]),
    ("zbus", &["ornis-names", "ornis-tray"]),
];

/// The libraries of [`DOORS`] that `package` depends on without being their door, whatever name it
/// gives them and in any kind of dependency.
fn libraries_of_a_door(package: &Value) -> Vec<&'static str> {
    let name = package["name"].as_str().expect("a name");
    let dependencies = package["dependencies"].as_array().expect("dependencies is a list");
    let depends = |library: &str| dependencies.iter().any(|dependency| dependency["name"] == library);
    let others = DOORS.into_iter().filter(|(_, doors)| !doors.contains(&name));
    others
        .map(|(library, _)| library)
        .filter(|library| depends(library))
        .collect()
}

#[test]
fn arc_2_2_a_library_with_a_door_is_named_by_no_other_crate() {
    for package in packages() {
        assert_eq!(libraries_of_a_door(&package), Vec::<&str>::new(), "{}", package["name"]);
    }
}

#[test]
fn arc_2_2_and_cfg_3_1_another_name_another_table_and_a_build_script_hide_nothing() {
    for (test, dependencies, libraries, network) in [
        (
            "renamed",
            "[dependencies]\nzones = { package = 'jiff', version = '0' }",
            vec!["jiff"],
            vec![],
        ),
        ("table", "[dependencies.jiff]\nversion = '0'", vec!["jiff"], vec![]),
        (
            "system",
            "[target.'cfg(unix)'.dependencies]\nsystem = { package = 'rustix', version = '1' }",
            vec!["rustix"],
            vec![],
        ),
        (
            "build",
            "[build-dependencies.net]\npackage = 'socket2'\nversion = '0'",
            vec![],
            vec!["socket2"],
        ),
    ] {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("hidden-{test}"));
        std::fs::create_dir_all(folder.join("src")).expect("a folder");
        std::fs::create_dir_all(folder.join("tests")).expect("a folder");
        let write = |name: &str, text: &str| std::fs::write(folder.join(name), text).expect("written");
        let manifest = format!("[package]\nname = 'hidden'\nversion = '0.0.0'\n{dependencies}\n[workspace]\n");
        write("Cargo.toml", &manifest);
        write("src/lib.rs", "");
        write("tests/a.rs", "use std::net::TcpStream;");
        write("build.rs", "fn main() { std::net::TcpStream::connect(\"host:1\"); }");
        let packages = packages_of(&folder);
        assert_eq!(libraries_of_a_door(&packages[0]), libraries, "{test}");
        assert_eq!(network_libraries(&packages[0]), network, "{test}");
        let code = code_of(&packages[0]);
        let found: Vec<&str> = code.iter().flat_map(|(_, text)| outbound_names(text)).collect();
        assert_eq!((code.len(), found), (2, vec!["TcpStream"]), "{test}");
    }
}

#[test]
fn eng_1_1_the_toolchain_is_a_pinned_stable_version() {
    let document: toml::Table = toml::from_str(&read("rust-toolchain.toml")).expect("rust-toolchain.toml is TOML");
    let channel = document["toolchain"]["channel"].as_str().expect("a channel");
    let parts: Vec<&str> = channel.split('.').collect();
    assert_eq!(parts.len(), 3, "a full version such as 1.2.3, not {channel}");
    assert!(
        parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
    );
}

#[test]
fn eng_1_2_and_eng_1_8_the_workspace_lints_forbid_unsafe_and_require_documentation() {
    let document: toml::Table = toml::from_str(&read("Cargo.toml")).expect("Cargo.toml is TOML");
    let lints = &document["workspace"]["lints"];
    assert_eq!(lints["rust"]["unsafe_code"].as_str(), Some("forbid"));
    assert_eq!(lints["rust"]["missing_docs"].as_str(), Some("warn"));
    for lint in ["unwrap_used", "expect_used", "panic"] {
        assert_eq!(lints["clippy"][lint].as_str(), Some("deny"), "{lint}");
    }
}

/// The programs with more rights than `ornis`, which one person must be able to review whole (ARC-1.2).
const PRIVILEGED: [&str; 3] = ["ornis-updater", "ornis-issuing-helper", "ornis-backup-helper"];
/// The most lines of its own code that each may have [Default].
const PRIVILEGED_LINES: usize = 2_500;

/// The lines of the code `text`: neither blank, nor a comment, nor of its tests, which end each file.
fn own_lines(text: &str) -> usize {
    let code = text.split("#[cfg(test)]\nmod ").next().unwrap_or_default();
    let is_code = |line: &&str| !line.is_empty() && !line.starts_with("//");
    code.lines().map(str::trim).filter(is_code).count()
}

#[test]
fn arc_1_2_a_program_with_more_rights_is_small_enough_to_be_reviewed_whole() {
    let example = "//! Text.\n\nfn a() {\n    // Why.\n    b();\n}\n#[cfg(test)]\nmod tests {\n    fn c() {}\n}\n";
    assert_eq!(own_lines(example), 3);
    for package in packages() {
        let name = package["name"].as_str().expect("a name");
        if PRIVILEGED.contains(&name) {
            let folder = Path::new(package["manifest_path"].as_str().expect("a path")).with_file_name("src");
            let files = std::fs::read_dir(folder).expect("readable").flatten();
            let texts = files.map(|file| std::fs::read_to_string(file.path()).expect("one level of files"));
            let lines: usize = texts.map(|text| own_lines(&text)).sum();
            assert!(lines > 0 && lines <= PRIVILEGED_LINES, "{name} has {lines} lines");
        }
    }
}

#[test]
fn arc_1_2_no_program_with_more_rights_uses_the_verifier_of_the_system_which_opens_addresses() {
    for package in packages() {
        let name = package["name"].as_str().expect("a name");
        for (path, text) in code_of(&package).iter().filter(|_| PRIVILEGED.contains(&name)) {
            // The roots that only `ornis`, without rights, may ask the system to bring.
            assert!(!text.contains("SystemRoots"), "{}", path.display());
        }
    }
}
