//! The mark with which the host of a service says that it is ready.

use ornis_module::{Service, ServiceName};
use std::sync::atomic::{AtomicUsize, Ordering};

static STARTS: AtomicUsize = AtomicUsize::new(1);

/// The service `name` of `installed` started again: its host writes another mark, when the test has the folder for it.
pub fn renew(installed: &[Service], name: &ServiceName) {
    for service in installed.iter().filter(|service| service.name == *name) {
        let number = STARTS.fetch_add(1, Ordering::SeqCst);
        let _none = std::fs::write(service.hosted.ready_mark(), number.to_string());
    }
}

/// What a test reads of operation 8 for `usage`: one that gives, one that gives again what was used, and one that only lets read.
pub fn verb_of(usage: &serde_json::Value) -> &'static str {
    match usage.as_str() {
        Some("backups" | "seals") => "allow",
        Some("backups-again" | "seals-again") => "allow again",
        Some("read-backups") => "let read",
        other => unreachable!("{other:?}"),
    }
}
