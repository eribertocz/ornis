//! The page of a pause as a service of Windows, with an account of its own to which the updater gives the certificate of Ceyx
//! (NET-4.7): what it reads and what it does not, and that its port is free once it ends. `just system` runs it.
#![cfg(windows)]
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_findings::Module;
use ornis_module::{Layout, Owner};
use ornis_updater::layout_here;
use ornis_windows::{let_services_read, service_process, start_service, stop_and_wait, view_service};
use serde_json::{Value, json};
use std::net::TcpListener;
use std::process::Command;
use std::time::Duration;
use support::ceyx::files_with_ceyx;
use support::windows::{
    self, HELPER, HELPER_ACCOUNT, call, for_everybody, install_row, outcome, read_as, runs, told_here, until, write_as,
};

const PAGE: &str = "ornis-ceyx-pause-page";
const CEYX: Owner = Owner::Module(Module::Ceyx);

/// The other half of every call, which the services of the installation run in the place of their programs.
#[test]
#[ignore = "the other half of a test that needs an administrator: `just system` runs both"]
fn call_as_this_account() {
    windows::call_as_this_account();
}

/// Give the installation its address and Ceyx its secrets, as `ornis` asks for them, and write what the page says.
fn prepare(layout: &Layout) {
    start_service("ornis-issuing-helper", &[]).expect("started");
    until("the helper runs", || runs("ornis-issuing-helper"));
    let account = ornis_windows::sid_of_account(HELPER_ACCOUNT).expect("an account");
    let create = json!({ "kind": "create", "installation": "office" });
    let made = call(layout, "ornis", [HELPER, account.as_str()], &create);
    let made: Value = serde_json::from_str(&made).unwrap_or_else(|_| json!({ "outcome": made }));
    assert_eq!(made["outcome"], "done", "{made}");
    let prepare = json!({ "kind": "prepare-address", "installation": "office", "root": made["authority"]["root"],
                          "ranges": [], "ports": [], "exposed": false, "address": null });
    assert_eq!(outcome(layout, &prepare), "done");
    for secret in [
        json!({ "kind": "generated", "key": "keys.sessions" }),
        json!({ "kind": "leaf", "again": false }),
    ] {
        let write = json!({ "kind": "write-secret", "module": "ceyx", "secret": secret });
        assert_eq!(outcome(layout, &write), "done");
    }
    let settings = json!({ "version": 1, "settings": {
        "ORNIS_PAUSE_CONSOLE": "office-admin.local",
        "ORNIS_PAUSE_LANGUAGE": "en",
        "ORNIS_PAUSE_LISTEN": "127.0.0.1:443",
    }});
    std::fs::write(layout.pause_page_settings(), settings.to_string()).expect("written");
    let_services_read(&layout.pause_page_settings()).expect("opened");
}

/// The status that the page answers to a program of this computer, which trusts what Windows trusts.
fn status() -> String {
    let ask = "(Invoke-WebRequest https://office.local/dashboards/7 -SkipHttpErrorCheck -NoProxy).StatusCode";
    let output = Command::new("pwsh")
        .args(["-NoProfile", "-NonInteractive", "-Command", ask])
        .output()
        .expect("ran");
    let said = [output.stdout, output.stderr].concat();
    String::from_utf8_lossy(&said).trim().to_owned()
}

fn is_free() -> bool {
    TcpListener::bind(("127.0.0.1", 443)).is_ok()
}

/// Its account reads its three files, and neither anything else of Ceyx nor writes anything; `ornis` reads no key.
fn the_page_has_only_its_three_files(layout: &Layout) {
    let secrets = layout.secrets(CEYX);
    let key = secrets.join("server.tls.key");
    for file in [
        &secrets.join("server.tls.certificate"),
        &key,
        &layout.pause_page_settings(),
    ] {
        assert_eq!(read_as(layout, PAGE, file), "read", "{}", file.display());
    }
    assert_eq!(
        read_as(layout, PAGE, &secrets.join("keys.sessions")),
        "PermissionDenied"
    );
    for folder in [
        secrets,
        layout.configuration(CEYX),
        layout.logs(CEYX),
        layout.programs_parent(),
    ] {
        let refused = write_as(layout, PAGE, &folder.join("new"));
        assert_eq!(refused, "PermissionDenied", "{}", folder.display());
    }
    assert_eq!(
        write_as(layout, PAGE, &layout.pause_page_settings()),
        "PermissionDenied"
    );
    assert_eq!(read_as(layout, "ornis", &key), "PermissionDenied");
}

#[test]
#[ignore = "it installs services in this computer: `just system` runs it"]
fn net_4_7_the_real_page_has_its_own_account_and_leaves_its_port_free() {
    let layout = layout_here().expect("folders");
    let programs = [
        "ornis-updater.exe",
        "ornis-service-host.exe",
        "ornis-issuing-helper.exe",
        "ornis-pause-page.exe",
    ];
    install_row(&layout, &files_with_ceyx(), &programs);
    start_service("ornis-updater", &[]).expect("started");
    until("the updater runs", || runs("ornis-updater"));
    prepare(&layout);
    // The icon of every person reads where the console is (PRC-3.1).
    let console: Value = serde_json::from_slice(&std::fs::read(layout.console()).expect("readable")).expect("JSON");
    assert_eq!(console, json!({ "version": 1, "host": "office-admin.local" }));

    assert!(is_free() && !runs(PAGE), "nothing starts it with the computer");
    for is_killed in [false, true] {
        start_service(PAGE, &[]).expect("started");
        until("the page", || !is_free());
        assert_eq!(status(), "503");
        if is_killed {
            let process = service_process(PAGE).expect("asked").expect("it runs").to_string();
            let status = Command::new("taskkill").args(["/F", "/PID", &process]).status();
            assert!(status.expect("ran").success());
            until("it ends", || !runs(PAGE));
            // The system ends its job a moment after its host.
            until("its port", is_free);
        } else {
            stop_and_wait(PAGE, Duration::from_secs(30)).expect("stopped");
            assert!(is_free());
        }
    }
    the_page_has_only_its_three_files(&layout);

    assert_eq!(told_here(&json!({ "kind": "uninstall" }))["outcome"], "done");
    until("the updater ends", || {
        view_service("ornis-updater").is_ok_and(|view| view.is_none())
    });
    assert!(view_service(PAGE).expect("asked").is_none() && !layout.programs_parent().exists());
    std::fs::remove_dir_all(for_everybody()).expect("removed");
}
