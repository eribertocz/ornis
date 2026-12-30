//! The real updater as a service of Windows (PRC-5.2, ARC-1.3, ARC-1.4): it installs an invented row in
//! this computer and removes it. `just system` runs it.
#![cfg(windows)]
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_local_call::CallError;
use ornis_module::Layout;
use ornis_updater::layout_here;
use ornis_windows::{is_elevated_administrator, own_sid, start_service, stop_and_wait, view_service};
use serde_json::{Value, json};
use std::process::Command;
use std::time::Duration;
use support::windows::{
    self, HELPER, HELPER_ACCOUNT, Installed, PIPE, STOP, SYSTEM, call, call_as, install_row, outcome, runs, said,
    told_here, until,
};
use support::{ROW, TASK, files};

/// The other half of every call, which the services of the installation run in the place of their programs.
#[test]
#[ignore = "the other half of a test that needs an administrator: `just system` runs both"]
fn call_as_this_account() {
    windows::call_as_this_account();
}

fn install(layout: &Layout) -> Installed {
    let programs = [
        "ornis-updater.exe",
        "ornis-service-host.exe",
        "ornis-issuing-helper.exe",
    ];
    install_row(layout, &files(), &programs)
}

/// Case 9b of the console: `ornis` does not remove the installation, and an administrator of the computer does.
fn only_an_administrator_uninstalls(layout: &Layout) {
    let uninstall = json!({ "kind": "uninstall" });
    let answer = call_as(layout, "ornis", &uninstall);
    assert!(answer.contains("\"wrong-caller\""), "{answer}");
    assert!(layout.updater().join("installed.json").exists());
    assert!(view_service("ornis-accipiter").expect("asked").is_some());
    let answer = told_here(&uninstall);
    assert_eq!(answer["outcome"], "done", "{answer}");
    until("the updater ends", || {
        view_service("ornis-updater").is_ok_and(|view| view.is_none())
    });
    assert!(!layout.programs_parent().exists());
}

/// What the firewall, the names and the trust of this computer have of the installation `office`.
fn network() -> [bool; 3] {
    let rules = ornis_windows::firewall_rules().expect("read");
    let windows = ornis_windows::windows_folder().expect("a folder");
    let hosts = std::fs::read_to_string(windows.join(r"System32\drivers\etc\hosts")).expect("readable");
    let roots = ornis_windows::root_certificates().expect("read");
    let name = b"office root";
    [
        rules.keys().any(|rule| rule.starts_with("Ornis-")),
        hosts.contains("office-admin.local"),
        roots
            .iter()
            .any(|root| root.windows(name.len()).any(|part| part == name)),
    ]
}

/// The address that the real issuing helper and the real updater prepare for the account of `ornis`
/// (PRC-5.2 and PRC-5.3): the authority, the trust, the firewall and the names, and then a leaf.
fn the_address_is_prepared(layout: &Layout) {
    assert_eq!(network(), [false; 3]);
    start_service("ornis-issuing-helper", &[]).expect("started");
    until("the helper runs", || runs("ornis-issuing-helper"));
    let account = ornis_windows::sid_of_account(HELPER_ACCOUNT).expect("an account");
    let of_helper = [HELPER, account.as_str()];
    let create = json!({ "kind": "create", "installation": "office" });
    let stranger = call(layout, "ornis-accipiter", of_helper, &create);
    assert!(serde_json::from_str::<Value>(&stranger).is_err(), "{stranger}");
    let made = call(layout, "ornis", of_helper, &create);
    let made: Value = serde_json::from_str(&made).unwrap_or_else(|_| json!({ "outcome": made }));
    assert_eq!(made["outcome"], "done", "{made}");
    let ports = json!([80, 443, 5353, 7443, 8443, 9443, 10443]);
    let prepare = json!({ "kind": "prepare-address", "installation": "office", "root": made["authority"]["root"],
                          "ranges": ["10.0.0.0/8"], "ports": ports, "exposed": false, "address": null });
    for _ in 0..2 {
        let prepared = call_as(layout, "ornis", &prepare);
        assert!(prepared.contains("\"done\""), "{prepared}");
        assert_eq!(network(), [true; 3]);
    }
    let secret = json!({ "kind": "leaf", "again": false });
    let leaf = json!({ "kind": "write-secret", "module": "accipiter", "secret": secret });
    let answer = call_as(layout, "ornis", &leaf);
    assert!(answer.contains("\"done\"") && answer.contains("\"until\""), "{answer}");
}

/// Case 40: neither the updater nor the system lets `ornis` stop who signs the leaves, as it lets it stop a module.
fn the_issuing_helper_is_not_of_ornis(layout: &Layout) {
    for action in ["stop", "restart", "start"] {
        let act = json!({ "kind": "service", "service": "ornis-issuing-helper", "action": action });
        assert_eq!(outcome(layout, &act), "refused", "{action}");
    }
    let stop = |service: &str| said(layout, "ornis", [PIPE, SYSTEM], &format!("{STOP}{service}"));
    assert_eq!(stop("ornis-issuing-helper"), "PermissionDenied");
    assert_eq!(stop("ornis-accipiter"), "stopped");
    assert!(runs("ornis-issuing-helper"));
    let secret = json!({ "kind": "leaf", "again": true });
    let leaf = json!({ "kind": "write-secret", "module": "accipiter", "secret": secret });
    let answer = call_as(layout, "ornis", &leaf);
    assert!(
        answer.contains("\"done\"") && answer.contains("\"is_new\":true"),
        "{answer}"
    );
}

#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn prc_5_2_arc_1_3_and_arc_1_4_the_account_of_ornis_and_no_other_uses_the_updater() {
    let layout = layout_here().expect("folders");
    let _installed = install(&layout);
    start_service("ornis-updater", &[]).expect("started");
    until("the updater runs", || runs("ornis-updater"));

    // An elevated administrator is heard, and told that this operation is not its own.
    assert!(is_elevated_administrator());
    assert_ne!(own_sid().expect("an account"), SYSTEM);
    let start = json!({ "kind": "service", "service": "ornis-accipiter", "action": "start" });
    assert_eq!(told_here(&start)["reason"], "wrong-caller");
    let stranger = call_as(&layout, "ornis-accipiter", &start);
    assert!(
        stranger.starts_with("Failed") || stranger == format!("{:?}", CallError::Closed),
        "{stranger}"
    );

    // On Windows `ornis` itself starts its services.
    assert_eq!(outcome(&layout, &start), "refused");
    let secret = json!({ "kind": "client", "issuer": "bundled", "value": "of a client" });
    let write = json!({ "kind": "write-secret", "module": "accipiter", "secret": secret });
    assert_eq!(outcome(&layout, &write), "done");
    let written = layout
        .data()
        .join(r"secrets\accipiter\identity.issuers.bundled.client_secret");
    assert_eq!(
        std::fs::read(&written).expect("an administrator reads it"),
        b"of a client"
    );

    the_address_is_prepared(&layout);
    the_issuing_helper_is_not_of_ornis(&layout);

    // Case 26: the power goes in the middle of an operation, and the next start ends it.
    stop_and_wait("ornis-updater", Duration::from_secs(30)).expect("stopped");
    let journal = json!({ "version": 1, "task": TASK, "operation": "uninstall", "from": ROW, "path": [],
                          "row": null, "step": "remove", "committed": true });
    std::fs::write(layout.updater().join("journal.json"), journal.to_string()).expect("written");
    start_service("ornis-updater", &[]).expect("started");
    until("everything but its own program is removed", || {
        let absent = |service: &str| view_service(service).is_ok_and(|view| view.is_none());
        let folders = ["state", "secrets", "logs", "configuration", "updater"].map(|name| layout.data().join(name));
        absent("ornis") && absent("ornis-accipiter") && folders.iter().all(|folder| !folder.exists())
    });
    // The program that ran leaves its place at once, and is deleted at the next start under another name:
    // what is installed again meanwhile stays.
    // It does all of it while it is still starting, so that it does not "run" yet: its end is that its service goes.
    until("the updater ends", || {
        view_service("ornis-updater").is_ok_and(|view| view.is_none())
    });
    assert!(!layout.programs_parent().exists());
    assert_eq!(network(), [false; 3], "as before");
    let manager = r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager";
    let pending = Command::new("reg")
        .args(["query", manager, "/v", "PendingFileRenameOperations"])
        .output()
        .expect("ran");
    let pending = String::from_utf8_lossy(&pending.stdout).into_owned();
    assert!(pending.contains(r"\Ornis.removed-"), "{pending}");
    assert!(!pending.contains(r"\Ornis\"), "{pending}");

    // Installed again, and removed by its operation 5.
    let _again = install(&layout);
    start_service("ornis-updater", &[]).expect("started");
    until("the updater runs", || runs("ornis-updater"));
    only_an_administrator_uninstalls(&layout);
}
