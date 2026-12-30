//! The page of a pause under the real systemd, with the account of Ceyx and the real `ornis` (NET-4.7, PRC-3.2): what it reads and
//! what it does not, and that Ceyx always finds its port free. `just system` runs it.
#![cfg(target_os = "linux")]
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_module::{Layout, Owner};
use ornis_updater::layout_here;
use serde_json::json;
use std::io::Write;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;
use std::process::{Command, Stdio};
use support::ceyx::files_with_ceyx;
use support::linux::{
    self, CLIENT, HELPER, as_account, call, call_as, can_read, has_nothing_of_ornis, install_row, outcome, process,
    run, systemctl, until,
};

const PAGE: &str = "ornis-ceyx-pause-page";
const SECRETS: &str = "/var/lib/ornis/secrets/ceyx";
/// What the invented Ceyx saw of its port at each start.
const PORT: &str = "/var/lib/ornis/state/ceyx/durable/port";
/// The invented Ceyx: at each start it writes whether somebody listens on port 443, and then it is ready.
const SERVICE: &str = r#"#!/bin/sh
[ "$1" = serve ] || exit 0
trap 'exit 0' TERM
if grep -q ':01BB 00000000:0000 0A' /proc/net/tcp; then seen=taken; else seen=free; fi
echo "$seen" >> /var/lib/ornis/state/ceyx/durable/port
echo '{"message":"up"}'
while :; do sleep 0.05; done
"#;
/// The root of the installation, for who asks for the page.
const ROOT: &str = "/srv/ornis-test-root.pem";

/// The other half of every call, which [`call_as`] starts with another account.
#[test]
#[ignore = "the other half of a test that needs an administrator: `just system` runs both"]
fn call_as_this_account() {
    linux::call_as_this_account();
}

/// Give the installation its address and Ceyx its secrets, as `ornis` asks for them.
fn prepare() {
    assert!(systemctl(&["start", "ornis-issuing-helper"]));
    until("the call of the helper", || Path::new(HELPER).exists());
    let account = std::fs::metadata(HELPER).expect("readable").uid();
    let create = json!({ "kind": "create", "installation": "office" });
    let made = call("ornis", HELPER, account, &create).expect("answered");
    let root = &made["authority"]["root"];
    std::fs::write(ROOT, root.as_str().expect("a root")).expect("written");
    let prepare = json!({ "kind": "prepare-address", "installation": "office", "root": root, "ranges": [],
                          "ports": [], "exposed": false, "address": null });
    assert_eq!(outcome(&prepare), "done");
    for secret in [
        json!({ "kind": "leaf", "again": false }),
        json!({ "kind": "generated", "key": "keys.sessions" }),
    ] {
        let write = json!({ "kind": "write-secret", "module": "ceyx", "secret": secret });
        assert_eq!(outcome(&write), "done");
    }
    std::fs::write("/etc/ornis/ornis/ornis.toml", "installation.name = \"office\"\n").expect("written");
}

/// What the page answers to a device that trusts the root alone, and asks for the name of Ceyx.
fn page() -> String {
    let mut asking = Command::new("openssl")
        .args(["s_client", "-quiet", "-connect", "127.0.0.1:443", "-CAfile", ROOT])
        .args([
            "-servername",
            "office.local",
            "-verify_hostname",
            "office.local",
            "-verify_return_error",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("openssl");
    let request = b"GET /dashboards/7 HTTP/1.1\r\nHost: office.local\r\n\r\n";
    // One that could not even connect has nothing to read it.
    let _sent = asking.stdin.as_mut().expect("its input").write_all(request);
    let answer = asking.wait_with_output().expect("ended").stdout;
    String::from_utf8_lossy(&answer).into_owned()
}

fn is_active(service: &str) -> bool {
    systemctl(&["is-active", "--quiet", service])
}

/// Pause Ceyx as `ornis` keeps it, and start `ornis`, which shows the page.
fn pause(layout: &Layout) {
    assert!(systemctl(&["stop", "ornis", "ornis-ceyx"]));
    // This test starts it more often than the manager allows a service that fails.
    assert!(systemctl(&["reset-failed"]));
    let file = layout.state(Owner::Ornis).join("pause.json");
    let pause = json!({ "version": 1, "since": "2026-12-26T07:30:00.000Z", "services": ["ceyx"] });
    let mut writing = as_account("ornis")
        .args(["tee", &file.display().to_string()])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .expect("ran");
    let mut input = writing.stdin.take().expect("its input");
    input.write_all(pause.to_string().as_bytes()).expect("written");
    drop(input);
    assert!(writing.wait().expect("ended").success());
    // Not by hand either: its condition is not met.
    let _refused = systemctl(&["start", "ornis-ceyx"]);
    assert!(!is_active("ornis-ceyx"));
    assert!(systemctl(&["start", "ornis"]));
    until("the page", || page().starts_with("HTTP/1.1 503 "));
    assert!(is_active(PAGE) && !is_active("ornis-ceyx"));
}

/// End the pause and start Ceyx: the page goes before it.
fn resume(layout: &Layout) {
    std::fs::remove_file(layout.state(Owner::Ornis).join("pause.json")).expect("removed");
    assert!(systemctl(&["start", "ornis-ceyx"]));
    assert!(is_active("ornis-ceyx") && !is_active(PAGE));
    let seen = std::fs::read_to_string(PORT).expect("readable");
    assert!(!seen.contains("taken"), "{seen}");
}

/// Whether a shell command works with the account of the page and what its unit shows of the disk.
fn inside(command: &str) -> bool {
    let process = process(PAGE);
    let namespace = ["--target", &process, "--mount", "--", "setpriv"];
    let account = ["--reuid=ornis-ceyx", "--regid=ornis-ceyx", "--clear-groups", "sh", "-c"];
    let arguments = [&namespace[..], &account[..], &[command][..]].concat();
    run("nsenter", &arguments).status.success()
}

/// It has the account of Ceyx, reads its three files, and neither anything else of Ceyx nor writes anything.
fn the_page_has_only_its_three_files() {
    let process = process(PAGE);
    let status = std::fs::read_to_string(format!("/proc/{process}/status")).expect("it runs");
    let ceyx = String::from_utf8(run("id", &["-u", "ornis-ceyx"]).stdout).expect("text");
    let account = status.lines().find_map(|line| line.strip_prefix("Uid:"));
    let mut accounts = account.expect("an account").split_whitespace();
    assert!(accounts.all(|account| account == ceyx.trim()), "{status}");
    for name in ["server.tls.certificate", "server.tls.key"] {
        assert!(inside(&format!("cat {SECRETS}/{name}")), "{name}");
        for stranger in ["ornis", "65534"] {
            assert!(!can_read(stranger, &Path::new(SECRETS).join(name)), "{stranger} {name}");
        }
    }
    assert!(inside("cat /etc/ornis/ceyx/pause-page.json"));
    // The account itself reads this one: only the unit keeps it from the page.
    let other = format!("{SECRETS}/keys.sessions");
    assert!(can_read("ornis-ceyx", Path::new(&other)));
    assert!(!inside(&format!("cat {other}")));
    assert!(!inside("ls /var/lib/ornis/state/ceyx") && !inside("ls /var/log/ornis/ceyx"));
    for folder in [
        "/var/lib/ornis",
        SECRETS,
        "/etc/ornis/ceyx",
        "/var/log/ornis",
        "/opt/ornis",
    ] {
        assert!(!inside(&format!("touch {folder}/new")), "{folder}");
    }
    assert!(!inside("echo x >> /etc/ornis/ceyx/pause-page.json"));
}

#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn net_4_7_and_prc_3_2_the_real_page_has_the_account_of_ceyx_and_leaves_its_port_free() {
    let layout = layout_here().expect("folders");
    assert!(has_nothing_of_ornis(), "a computer without ornis");
    let programs = [
        "ornis-updater",
        "ornis-service-host",
        "ornis-issuing-helper",
        "ornis",
        "ornis-pause-page",
    ];
    install_row(&layout, &files_with_ceyx(), &programs);
    let service = layout.current().join("ceyx/ceyx");
    std::fs::write(&service, SERVICE).expect("written");
    std::fs::set_permissions(service, PermissionsExt::from_mode(0o755)).expect("a mode");
    assert!(systemctl(&["start", "ornis-updater"]));
    until("settled", || Path::new("/run/ornis-updater/settled").exists());
    prepare();
    // The icon of every person reads where the console is (PRC-3.1).
    assert!(can_read("65534", Path::new("/opt/ornis/console.json")));
    // The state folder is one of `ornis` from its first start on.
    assert!(systemctl(&["start", "ornis", "ornis-ceyx"]));
    let lock = layout.state(Owner::Ornis).join("run.lock");
    until("ornis starts", || lock.exists());
    assert!(is_active("ornis-ceyx") && !is_active(PAGE));

    pause(&layout);
    the_page_has_only_its_three_files();
    resume(&layout);
    // Also when it is killed.
    pause(&layout);
    assert!(systemctl(&["kill", "--signal=KILL", PAGE]));
    resume(&layout);
    // And when Ceyx is there already, the page takes nothing from it.
    let start = json!({ "kind": "service", "service": PAGE, "action": "start" });
    assert_eq!(call_as("65534", &start), None, "only ornis asks for it");
    assert!(is_active("ornis-ceyx"));

    assert!(systemctl(&["stop", "ornis"]));
    let uninstall = json!({ "kind": "uninstall" });
    assert_eq!(call_as("root", &uninstall).expect("answered")["outcome"], "done");
    until("everything is removed", has_nothing_of_ornis);
    for file in [CLIENT, ROOT] {
        std::fs::remove_file(file).expect("removed");
    }
}
