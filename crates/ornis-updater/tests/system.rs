//! The real updater under the real systemd, called by the real account of `ornis` (ARC-1.3, PRC-5.2):
//! it installs an invented row in this computer and removes it. `just system` runs it.
#![cfg(target_os = "linux")]
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_authority::Certificate;
use ornis_durable::MemoryLog;
use ornis_local_call::SocketCaller;
use ornis_module::{Layout, Owner};
use ornis_names::{Interfaces, MulticastQuestion, NameQuestion, Proof, SystemInterfaces, own_address};
use ornis_ports::SimulatedPorts;
use ornis_updater::{COPIES, SimulatedComputer, StagedRow, Updater, layout_here, platform_here, updater_here};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::Arc;
use std::time::{Duration, Instant};
use support::staging::Staged;
use support::{ROW, TASK, TestVerifier, ask, files, table, task, version};

/// What the client program reads: the message that it sends.
const MESSAGE: &str = "ORNIS_TEST_MESSAGE";
/// The variables with the call that it uses, and the account that receives it.
const SOCKET: &str = "ORNIS_TEST_SOCKET";
const RECEIVER: &str = "ORNIS_TEST_RECEIVER";
/// The call of `ornis` to the updater, and to the issuing helper.
const UPDATER: &str = "/run/ornis-updater/call";
const HELPER: &str = "/run/ornis-issuing-helper/ornis";
/// Where the test puts itself, so that every account can run it.
const CLIENT: &str = "/srv/ornis-test-client";
/// The invented service: it is ready at once, and stops when it is asked to. Before that it does what the file
/// [`ASKED`] says: use all the memory that its sheet declares and both its places, or start processes without end.
const SERVICE: &str = r#"#!/bin/sh
[ "$1" = serve ] || exit 0
trap 'exit 0' TERM
asked=
[ -r /etc/ornis/accipiter/asked ] && read asked < /etc/ornis/accipiter/asked
state=/var/lib/ornis/state/accipiter
case "$asked" in
everything) dd if=/dev/zero of="$state/work/all" bs=512M count=1 && rm "$state/work/all" && echo done > "$state/durable/used" ;;
endless) (while :; do sleep 600 & done); exec sleep 600 ;;
esac
echo '{"message":"up"}'
while :; do sleep 0.05; done
"#;
const ASKED: &str = "/etc/ornis/accipiter/asked";

fn run(program: &str, arguments: &[&str]) -> Output {
    Command::new(program).args(arguments).output().expect("ran")
}

fn systemctl(arguments: &[&str]) -> bool {
    run("systemctl", arguments).status.success()
}

fn until(what: &str, done: impl Fn() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < Duration::from_secs(30), "never: {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Call the updater as the account of this process, and write its answer: what [`call_as`] starts.
#[test]
#[ignore = "the other half of a test that needs an administrator: `just system` runs both"]
fn call_as_this_account() {
    // Without the variable nobody started it: it is only the other half.
    let Ok(message) = std::env::var(MESSAGE) else {
        return;
    };
    let socket = std::env::var(SOCKET).expect("a call");
    let receiver = std::env::var(RECEIVER).expect("an account").parse().expect("a number");
    let is_updater = socket == UPDATER;
    let answer = ask(&SocketCaller::new(socket, receiver), is_updater, message.as_bytes());
    let answer = answer.map(|answer| String::from_utf8(answer).expect("text"));
    let mut output = std::io::stdout();
    output
        .write_all(format!("\nANSWER {answer:?}\n").as_bytes())
        .expect("written");
}

/// A command of the account `name`, with its own group only; that of `ornis`, also with the group that its unit
/// gives it to reach the issuing helper.
fn as_account(name: &str) -> Command {
    let mut command = Command::new("setpriv");
    let groups = if name == "ornis" {
        "--groups=ornis-issuing-helper"
    } else {
        "--clear-groups"
    };
    command.args([format!("--reuid={name}"), format!("--regid={name}"), groups.into()]);
    command.current_dir("/");
    command
}

/// The answer of the updater to `operation` when the account `name` asks, or `None` when it is not even heard.
fn call_as(name: &str, operation: &Value) -> Option<Value> {
    call(name, UPDATER, 0, operation)
}

/// The answer to `operation` of what listens on `socket` as the account `receiver`.
fn call(name: &str, socket: &str, receiver: u32, operation: &Value) -> Option<Value> {
    let request = json!({ "version": 1, "task": TASK, "operation": operation }).to_string();
    let mut command = as_account(name);
    command
        .arg(CLIENT)
        .args(["--ignored", "--exact", "--nocapture", "call_as_this_account"]);
    command.env(SOCKET, socket).env(RECEIVER, receiver.to_string());
    let output = command.env(MESSAGE, request).output().expect("ran");
    let text = String::from_utf8(output.stdout).expect("text");
    let answer = text
        .lines()
        .find_map(|line| line.strip_prefix("ANSWER "))
        .expect("an answer");
    let answer = answer.strip_prefix("Ok(")?.strip_suffix(')')?;
    let answer: String = serde_json::from_str(answer).expect("a text");
    Some(serde_json::from_str(&answer).expect("JSON"))
}

fn outcome(operation: &Value) -> Value {
    call_as("ornis", operation).expect("answered")["outcome"].clone()
}

fn can_read(name: &str, path: &Path) -> bool {
    as_account(name)
        .arg("cat")
        .arg(path)
        .output()
        .expect("ran")
        .status
        .success()
}

/// The updater of this computer and the staged files of the invented row.
fn updater() -> (Updater, Staged) {
    let files = files();
    let staged = Staged::new("system", &files, &table(&files, |_| {}));
    let layout = layout_here().expect("folders");
    let mut updater = updater_here(layout, Arc::new(MemoryLog::default())).expect("an office door");
    // What the runner has, its free space and its programs on the ports, is not what is tried here.
    updater.computer = Arc::new(SimulatedComputer::default());
    updater.network.ports = Arc::new(SimulatedPorts::default());
    (updater, staged)
}

fn install(layout: &Layout) {
    let (updater, staged) = updater();
    let source = StagedRow {
        given: staged.given(),
        copies: layout.updater().join(COPIES),
        version: version(ROW),
        platform: platform_here().expect("a platform"),
        verifier: &TestVerifier,
        trust: PathBuf::new(),
    };
    updater.install(task(), &source).expect("installed");
    // The programs of the fixtures are invented bytes: the real ones, and a script, take their place.
    let current = layout.current();
    let own = Path::new(env!("CARGO_BIN_EXE_ornis-updater"));
    for name in ["ornis-updater", "ornis-service-host", "ornis-issuing-helper", "ornis"] {
        let from = if name == "ornis-updater" {
            own.to_owned()
        } else {
            find_program(own, name)
        };
        std::fs::copy(from, current.join("ornis").join(name)).expect("copied");
    }
    std::fs::write("/etc/ornis/ornis/ornis.toml", "").expect("written");
    std::fs::set_permissions("/etc/ornis/ornis/ornis.toml", PermissionsExt::from_mode(0o644)).expect("a mode");
    for script in ["accipiter/accipiter", "menura/menura"] {
        std::fs::write(current.join(script), SERVICE).expect("written");
    }
    std::fs::copy(std::env::current_exe().expect("a program"), CLIENT).expect("copied");
    std::fs::set_permissions(CLIENT, PermissionsExt::from_mode(0o755)).expect("a mode");
}

/// Another program of `ornis`, which cargo built with the tests of its own crate: the newest one, wherever
/// this version puts it.
fn find_program(own: &Path, name: &str) -> PathBuf {
    let target = own
        .ancestors()
        .find(|folder| folder.join("debug").is_dir())
        .expect("the folder of cargo");
    let arguments = ["-name", name, "-type", "f", "-perm", "/111"];
    let found = Command::new("find").arg(target).args(arguments).output().expect("ran");
    let found = String::from_utf8(found.stdout).expect("text");
    let made = |path: &PathBuf| path.metadata().and_then(|file| file.modified()).expect("readable");
    found
        .lines()
        .map(PathBuf::from)
        .max_by_key(made)
        .expect("the program is built")
}

fn has_nothing_of_ornis() -> bool {
    let folders = [
        "/opt/ornis",
        "/etc/ornis",
        "/var/lib/ornis",
        "/var/log/ornis",
        "/etc/sysusers.d/ornis.conf",
    ];
    let names = |path: &str| std::fs::read_to_string(path).expect("readable").contains("ornis");
    let units = std::fs::read_dir("/etc/systemd/system").expect("readable");
    let units = units
        .flatten()
        .any(|unit| unit.file_name().to_string_lossy().starts_with("ornis"));
    folders.iter().all(|path| !Path::new(path).exists()) && !names("/etc/passwd") && !names("/etc/group") && !units
}

/// The process of the service `name`.
fn process(name: &str) -> String {
    let shown = run("systemctl", &["show", "--property=MainPID", "--value", name]);
    String::from_utf8(shown.stdout).expect("text").trim().to_owned()
}

/// Case 1 of PRC-1.3: the real `ornis` starts in its unit, and when it dies the services go on and the
/// service manager starts it again.
fn ornis_is_killed_and_comes_back() {
    let started = || {
        let logs = std::fs::read_dir("/var/log/ornis/ornis").expect("readable").flatten();
        let logs = logs.filter_map(|file| std::fs::read_to_string(file.path()).ok());
        logs.map(|log| log.matches("ornis started").count()).sum::<usize>()
    };
    assert!(systemctl(&["start", "ornis"]));
    until("ornis starts", || started() == 1);
    let (ornis, service) = (process("ornis"), process("ornis-accipiter"));
    assert!(systemctl(&["kill", "--signal=KILL", "ornis"]));
    until("ornis starts again", || started() == 2);
    assert_ne!(process("ornis"), ornis);
    assert_eq!(process("ornis-accipiter"), service);
    assert!(systemctl(&["is-active", "ornis-accipiter"]));
}

/// The number that systemd has for `property` of the service of the module.
fn shown(property: &str) -> u64 {
    let property = format!("--property={property}");
    let shown = run("systemctl", &["show", &property, "--value", "ornis-accipiter"]);
    let shown = String::from_utf8(shown.stdout).expect("text");
    // `[not set]` while it does not run.
    shown.trim().parse().unwrap_or(0)
}

/// Case 41: a module that uses everything that its sheet declares works inside its limits, which systemd itself says, and
/// one that starts processes without end stays at its limit while the others answer.
fn a_module_stays_inside_its_limits() {
    // By the updater, which also ends the count of the starts that systemd allows.
    let restart = json!({ "kind": "service", "service": "ornis-accipiter", "action": "restart" });
    assert_eq!(shown("TasksMax"), 1024);
    // Its sheet declares 512 MiB (PRC-6.1).
    assert!(shown("MemoryMax") >= 1 << 30, "{}", shown("MemoryMax"));
    let used = Path::new("/var/lib/ornis/state/accipiter/durable/used");
    std::fs::write(ASKED, "everything\n").expect("written");
    assert_eq!(outcome(&restart), "done");
    until("it used all that it declares", || used.exists());
    until("it runs", || systemctl(&["is-active", "ornis-accipiter"]));

    std::fs::write(ASKED, "endless\n").expect("written");
    assert_eq!(outcome(&restart), "done");
    // The one that could not start another ended.
    until("it is at its limit", || shown("TasksCurrent") >= 1020);
    let start = json!({ "kind": "service", "service": "ornis-menura", "action": "start" });
    for _ in 0..5 {
        assert!(shown("TasksCurrent") <= 1024);
        assert_eq!(outcome(&start), "done", "the updater answers");
        assert!(root_served().is_some(), "ornis answers");
    }
    std::fs::remove_file(ASKED).expect("removed");
    assert_eq!(outcome(&restart), "done");
    until("nothing of it is left", || (1..20).contains(&shown("TasksCurrent")));
}

/// Case 40: `ornis` cannot stop who signs the leaves, which goes on.
fn the_issuing_helper_is_not_of_ornis() {
    let before = process("ornis-issuing-helper");
    assert_ne!(before, "0");
    for action in ["stop", "restart", "start", "reload"] {
        let act = json!({ "kind": "service", "service": "ornis-issuing-helper", "action": action });
        assert_eq!(outcome(&act), "refused", "{action}");
    }
    let status = as_account("ornis")
        .args(["systemctl", "--no-ask-password", "stop", "ornis-issuing-helper"])
        .output();
    assert!(!status.expect("ran").status.success());
    assert_eq!(process("ornis-issuing-helper"), before);
    let secret = json!({ "kind": "leaf", "again": true });
    let leaf = json!({ "kind": "write-secret", "module": "accipiter", "secret": secret });
    let answer = call_as("ornis", &leaf).expect("answered");
    assert_eq!(
        (&answer["outcome"], &answer["is_new"]),
        (&json!("done"), &json!(true)),
        "{answer}"
    );
}

/// What the firewall, the names and the trust of this computer have of the installation `office`.
fn network() -> [bool; 3] {
    let tables = run("nft", &["list", "tables"]);
    let tables = String::from_utf8(tables.stdout).expect("text");
    let hosts = std::fs::read_to_string("/etc/hosts").expect("readable");
    let roots = std::fs::read("/etc/ssl/certs/ca-certificates.crt").expect("readable");
    let own = std::fs::read_dir("/usr/local/share/ca-certificates").expect("readable");
    let own = own
        .flatten()
        .filter(|file| file.file_name().to_string_lossy().contains("ornis"));
    let mut texts = own.filter_map(|file| std::fs::read(file.path()).ok());
    let is_trusted = texts.any(|text| roots.windows(text.len()).any(|part| part == text));
    [
        tables.contains("inet ornis"),
        hosts.contains("office-admin.local"),
        is_trusted,
    ]
}

/// The address that the real issuing helper and the real updater prepare for the account of `ornis`
/// (PRC-5.2 and PRC-5.3): the authority, the trust, the firewall and the names, and then the leaves.
fn the_address_is_prepared(layout: &Layout) -> Certificate {
    assert_eq!(network(), [false; 3]);
    assert!(systemctl(&["start", "ornis-issuing-helper"]));
    until("the call of the helper", || Path::new(HELPER).exists());
    let account = std::fs::metadata(HELPER).expect("readable").uid();
    assert_ne!(account, 0);
    let create = json!({ "kind": "create", "installation": "office" });
    for stranger in ["ornis-accipiter", "65534"] {
        assert_eq!(call(stranger, HELPER, account, &create), None, "{stranger}");
    }
    let made = call("ornis", HELPER, account, &create).expect("answered");
    let root = &made["authority"]["root"];
    assert_eq!(made["outcome"], "done", "{made}");
    // `ornis` gets no leaf, neither there nor by the call of the updater (PRC-5.3).
    let sign = json!({ "kind": "sign", "request": "x" });
    assert_ne!(
        call("ornis", HELPER, account, &sign).expect("answered")["outcome"],
        "done"
    );
    assert_eq!(call("ornis", "/run/ornis-issuing-helper/updater", account, &sign), None);

    let ports = json!([80, 443, 7443, 8443, 9443, 10443]);
    let prepare = json!({ "kind": "prepare-address", "installation": "office", "root": root,
                          "ranges": ["10.0.0.0/8"], "ports": ports, "exposed": false, "address": null });
    for _ in 0..2 {
        let prepared = call_as("ornis", &prepare).expect("answered");
        assert_eq!(prepared["outcome"], "done", "{prepared}");
        assert_eq!(network(), [true; 3]);
    }
    for owner in ["accipiter", "ornis"] {
        let secret = json!({ "kind": "leaf", "again": false });
        let leaf = json!({ "kind": "write-secret", "module": owner, "secret": secret });
        let answer = call_as("ornis", &leaf).expect("answered");
        assert_eq!(answer["outcome"], "done", "{owner}: {answer}");
        assert!(answer["certificate"]["until"].is_string());
    }
    let own = layout.data().join("secrets/issuing-helper");
    for name in ["ornis", "ornis-accipiter", "65534"] {
        assert!(!can_read(name, &own.join("authority.json")), "{name}");
    }
    let settings = "installation.name = \"office\"\ninstallation.devices = \"other_devices\"\n";
    std::fs::write("/etc/ornis/ornis/ornis.toml", settings).expect("written");
    Certificate::from_pem(root.as_str().expect("a root")).expect("a root")
}

/// What the real `ornis` answers on port 80.
fn root_served() -> Option<Vec<u8>> {
    let mut connection = TcpStream::connect(("127.0.0.1", 80)).ok()?;
    connection.write_all(b"GET /root HTTP/1.1\r\n\r\n").ok()?;
    let mut answer = Vec::new();
    connection.read_to_end(&mut answer).ok()?;
    Some(answer).filter(|answer| !answer.is_empty())
}

/// The real `ornis`, with the rights of its unit alone, serves the root on port 80 and publishes the names
/// (NET-4.5, NET-2.1).
fn ornis_serves_its_address(layout: &Layout, root: &Certificate) {
    until("the root is served", || {
        root_served().is_some_and(|answer| answer.ends_with(root.der()))
    });
    // A computer without a network has no name to publish.
    if let Some(own) = own_address(&SystemInterfaces.list().expect("listed")) {
        let proof = || MulticastQuestion::SOON.prove("office-admin.local", own.address.into());
        until("the names are published", || proof() == Proof::Answered);
    }
    // With the rights of its unit it tells its own ports from those of others (INS-5.6), which it looks at every
    // minute: this test has one, and its own port 80 has no notice.
    let notices = layout.state(Owner::Ornis).join("notices.json");
    let read = || std::fs::read_to_string(&notices).unwrap_or_default();
    // Which program it is, only the system may see; its service, everybody.
    let groups = std::fs::read_to_string("/proc/self/cgroup").expect("readable");
    let service = groups.lines().find_map(|line| {
        let parts = line.rsplit(['/', ':']);
        parts.filter_map(|part| part.strip_suffix(".service")).next()
    });
    let mut cause = json!({ "kind": "port-taken", "port": 7443 });
    if let Some(service) = service.filter(|name| !name.starts_with("user@")) {
        cause["program"] = json!(service);
    }
    let (cause, started) = (cause.to_string(), Instant::now());
    while !read().contains(&cause) {
        assert!(started.elapsed() < Duration::from_secs(90), "{}", read());
        std::thread::sleep(Duration::from_millis(500));
    }
    let notices: Value = serde_json::from_str(&read()).expect("JSON");
    assert_eq!(notices.to_string().matches("port-taken").count(), 1, "{notices}");
}

#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn prc_1_3_case_1_prc_5_2_and_arc_1_3_the_account_of_ornis_and_no_other_uses_the_updater() {
    let layout = layout_here().expect("folders");
    assert!(has_nothing_of_ornis(), "a computer without ornis");
    install(&layout);
    assert!(systemctl(&["start", "ornis-updater"]));
    until("the socket", || Path::new("/run/ornis-updater/call").exists());
    // Until then it refuses every operation (PRC-5.5).
    until("settled", || Path::new("/run/ornis-updater/settled").exists());
    let folder = std::fs::metadata("/run/ornis-updater").expect("readable");
    assert_eq!((folder.uid(), folder.mode() & 0o777), (0, 0o755));

    // Case 1: the account of a module, and that of nobody, are not even heard. Root is, and told that this is not its own.
    let start = json!({ "kind": "service", "service": "ornis-accipiter", "action": "start" });
    assert_eq!(call_as("root", &start).expect("answered")["reason"], "wrong-caller");
    for stranger in ["ornis-accipiter", "nobody"] {
        let name = if stranger == "nobody" { "65534" } else { stranger };
        assert_eq!(call_as(name, &start), None, "{stranger}");
    }
    assert_eq!(outcome(&start), "done");
    until("the service", || systemctl(&["is-active", "ornis-accipiter"]));

    // Case 22b: nothing else is started, neither by the updater nor by systemd itself.
    for wrong in ["ornis-updater", "ornis-x", "systemd-journald"] {
        let wrong = json!({ "kind": "service", "service": wrong, "action": "restart" });
        assert_eq!(outcome(&wrong), "refused", "{wrong}");
    }
    for arguments in [
        &["systemctl", "--no-ask-password", "stop", "ornis-accipiter"][..],
        &["systemctl", "--no-ask-password", "start", "ornis-accipiter-version"],
        &["systemd-run", "--no-ask-password", "--unit=ornis-x", "true"],
    ] {
        let status = as_account("ornis").args(arguments).output().expect("ran").status;
        assert!(!status.success(), "{arguments:?}");
    }
    assert!(systemctl(&["is-active", "ornis-accipiter"]));

    let root = the_address_is_prepared(&layout);

    // Case 9: each account reads its own secrets and no other; `ornis` reads none that it sent.
    let secret = json!({ "kind": "client", "issuer": "bundled", "value": "of a client" });
    assert_eq!(
        outcome(&json!({ "kind": "write-secret", "module": "accipiter", "secret": secret })),
        "done"
    );
    let mut secrets = 0;
    for file in std::fs::read_dir(layout.data().join("secrets/accipiter")).expect("readable") {
        let path = file.expect("a file").path();
        secrets += 1;
        assert_eq!(path.metadata().expect("readable").mode() & 0o777, 0o400);
        for (name, reads) in [
            ("ornis-accipiter", true),
            ("ornis-menura", false),
            ("ornis", false),
            ("65534", false),
        ] {
            assert_eq!(can_read(name, &path), reads, "{name} {}", path.display());
        }
    }
    // A generated one, that of the client, and the leaf with its key.
    assert!(secrets >= 4, "{secrets}");
    let another = TcpListener::bind(("127.0.0.1", 7443)).expect("a free port");
    ornis_is_killed_and_comes_back();
    ornis_serves_its_address(&layout, &root);
    drop(another);
    the_issuing_helper_is_not_of_ornis();
    a_module_stays_inside_its_limits();
    // Its port is closed to every other computer and opened again (PRC-7.8).
    for services in [json!(["accipiter"]), json!([])] {
        let open = json!({ "kind": "open-for-ornis", "services": services });
        assert_eq!(outcome(&open), "done", "{services}");
        let rules = run("nft", &["list", "table", "inet", "ornis"]);
        let rules = String::from_utf8(rules.stdout).expect("text");
        let others = rules
            .lines()
            .filter(|line| line.contains("9443") && line.contains("10.0.0.0/8"));
        assert_eq!(others.count(), usize::from(services == json!([])), "{rules}");
    }

    // Case 26: the power goes in the middle of an operation, and the next start ends it. The journal
    // of the uninstallation is what its first step leaves.
    let journal = json!({ "version": 1, "task": TASK, "operation": "uninstall", "from": ROW, "path": [],
                          "row": null, "step": "remove", "committed": true });
    assert!(systemctl(&["kill", "--signal=KILL", "ornis-updater"]));
    std::fs::write(layout.updater().join("journal.json"), journal.to_string()).expect("written");
    until("everything is removed", has_nothing_of_ornis);
    assert_eq!(network(), [false; 3], "as before");

    // Installed again, and removed by its operation 5.
    install(&layout);
    assert!(systemctl(&["start", "ornis-updater", "ornis-accipiter"]));
    until("the socket", || Path::new("/run/ornis-updater/call").exists());
    until("settled", || Path::new("/run/ornis-updater/settled").exists());
    // Case 9b of the console: `ornis` does not remove the installation, and root does.
    let uninstall = json!({ "kind": "uninstall" });
    let answer = call_as("ornis", &uninstall).expect("answered");
    assert_eq!(answer["reason"], "wrong-caller", "{answer}");
    assert!(layout.updater().join("installed.json").exists());
    until("the service goes on", || systemctl(&["is-active", "ornis-accipiter"]));
    assert_eq!(call_as("root", &uninstall).expect("answered")["outcome"], "done");
    until("everything is removed", has_nothing_of_ornis);
    std::fs::remove_file(CLIENT).expect("removed");
}
