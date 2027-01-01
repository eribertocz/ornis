//! The orders of a restore that a browser gives, over the console of the tests.
#![allow(
    clippy::expect_used,
    clippy::panic,
    dead_code,
    reason = "test support, not used whole by every test program; ENG-1.2 forbids `expect` outside tests"
)]

use crate::support::restores::World;
use crate::support::{Bench, Browser, body};
use ornis_access::Assignment;
use ornis_durable::{Disk, FileName};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

pub const RESTORE: (&str, &str) = ("POST", "/api/1/restore");

/// Make a backup from the console: the folder and the name of its file.
pub fn back_up(bench: &Bench, browser: &Browser) -> (String, String) {
    let begun = body(&bench.give(browser, ("POST", "/api/1/backups"), None));
    let ended = bench.ended(browser, begun["task"].as_str().expect("a task"));
    assert_eq!(ended["state"], "finished", "{ended}");
    let files = bench.read(browser, "/api/1/restore/files");
    let first = &files["files"][0];
    let text = |name: &str| first[name].as_str().expect(name).to_owned();
    (text("folder"), text("file"))
}

/// Give `file` and its sheet, and wait until it was read: what the page says of it.
pub fn check(bench: &Bench, browser: &Browser, (folder, file): &(String, String), key: Option<&str>) -> Value {
    let sheet = bench.world.sheet();
    let recovery = key.unwrap_or(&sheet.recovery).to_lowercase();
    let content = json!({ "folder": folder, "file": file, "recovery": recovery, "check_code": sheet.check_code });
    assert_eq!(
        bench
            .give(browser, ("POST", "/api/1/restore/check"), Some(content))
            .status,
        204
    );
    until("it is read", || {
        let checked = bench.read(browser, "/api/1/restore")["checked"].clone();
        (checked["state"] != "reading").then_some(checked)
    })
}

pub fn until<T>(what: &str, mut found: impl FnMut() -> Option<T>) -> T {
    let end = Instant::now() + Duration::from_secs(40);
    while Instant::now() < end {
        if let Some(found) = found() {
            return found;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("never: {what}")
}

pub fn order(file: &str) -> Option<Value> {
    Some(json!({ "file": file, "without": null }))
}

/// A backup without any entry of the record: nobody knows what was done after it.
pub fn without_a_record(test: &str) -> Bench {
    let world = World::new(&format!("console-{test}"));
    world.add("leo", Assignment::Author);
    for file in ["record.jsonl", "record-head.json"] {
        let name = FileName::new(file).expect("a name");
        world.rotating.computer.state.remove(&name).expect("removed");
    }
    Bench::of(world)
}
