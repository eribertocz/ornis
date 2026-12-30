//! An installation of invented modules.
#![allow(dead_code, reason = "a test module: each test file uses a part")]

use ornis_findings::Module;
use ornis_module::{Installation, Layout, Owner};
use ornis_release_sheet::{ReleaseSheet, SheetReader};
use serde_json::{Value, json};
use std::path::Path;

/// The module of the tests.
pub const OWNER: Owner = Owner::Module(Module::Nucifraga);

const SERVICE: &str = include_str!("../../../../spec/contracts/examples/release-sheet-1/service-1-1.json");

fn sheet(module: &str, change: impl FnOnce(&mut Value)) -> ReleaseSheet {
    let mut sheet: Value = serde_json::from_str(&SERVICE.replace("accipiter", module)).expect("JSON");
    change(&mut sheet);
    let bytes = serde_json::to_vec(&sheet).expect("JSON");
    let reader = SheetReader::new().expect("a schema");
    reader.read(&bytes).expect("a valid sheet")
}

/// Two invented services under `root`: Nucifraga reads the place `durable` of Accipiter.
pub fn installation(root: &Path) -> Installation {
    installation_in(Layout::linux(root))
}

/// The same in the folders `layout`.
pub fn installation_in(layout: Layout) -> Installation {
    let accipiter = sheet("accipiter", |_| {});
    let nucifraga = sheet("nucifraga", |sheet| {
        sheet["commands"]["start"] = json!(["serve", "%n $HOME \"go\"", "{configuration}"]);
        let read = json!([{ "module": "accipiter", "place": "durable", "key": "other" }]);
        sheet["configuration"]["bindings"]["peer_places"] = read;
    });
    Installation::new(layout, vec![accipiter, nucifraga], 8 << 30)
}

/// Ceyx alone, as an invented service, under `root`.
pub fn ceyx_in(root: &Path) -> Installation {
    Installation::new(Layout::linux(root), vec![sheet("ceyx", |_| {})], 8 << 30)
}
