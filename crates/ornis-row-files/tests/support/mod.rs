//! An invented row and its files in a folder, as somebody else staged them.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "a test module: a failed expectation is a failed test, and each test file uses a part"
)]

use ornis_compatibility::{Project, identity};
use ornis_findings::{Module, Version};
use ornis_release_files::Sha256;
use ornis_sigstore::{Request, SignerPolicy, Verdict, Verifier};
use ornis_test_fixtures::{Release, ReleaseFiles, Signer};
use serde_json::{Value, json};
use std::path::PathBuf;

/// The version of the invented row.
pub const ROW: &str = "0.3.0";

pub fn version(text: &str) -> Version {
    Version::parse(text).expect("a version")
}

/// The signer that CMP-6 records for `project`.
pub fn signer(project: Project) -> Signer {
    let known = identity(project);
    let workflow = known.release_workflow.expect("a workflow");
    Signer::new(
        known.repository,
        workflow,
        known.repository_identifier,
        known.owner_identifier(),
    )
}

/// The invented releases of the row: `ornis`, a service with a sheet of C6 1.1 and three tools with one of
/// C6 1.0, each different from any published one. They fit (CMP-2).
pub fn releases() -> [(Project, Release); 5] {
    let service: Value = serde_json::from_str(include_str!(
        "../../../../spec/contracts/examples/release-sheet-1/service-1-1.json"
    ))
    .expect("JSON");
    let program = |name: &str, role: &str| json!({ "name": name, "role": role });
    let ornis = Release::ornis().with_version(ROW).with_sheet_value(
        "/programs",
        json!([
            program("ornis", "main"),
            program("ornis-updater", "helper"),
            program("ornis-service-host", "helper")
        ]),
    );
    let mut accipiter = Release::service().with_sheet_value("/delivery_contract", json!("1.1"));
    for (pointer, value) in [
        ("/configuration/bindings", service["configuration"]["bindings"].clone()),
        ("/commands/start", json!(["serve", "--odd", "{configuration}"])),
        ("/stop_seconds", json!(7)),
    ] {
        accipiter = accipiter.with_sheet_value(pointer, value);
    }
    let menura = Release::tool().with_sheet_value("/commands/serve", json!(["--forever"]));
    // What the service reads of another module.
    let mergus = Release::tool().with_module("mergus").with_version("0.9.0");
    let mergus = mergus
        .with_sheet_value("/provides", json!([{ "name": "manifest", "version": "1.4.0" }]))
        .with_sheet_value(
            "/state",
            json!([{ "name": "published", "role": "durable", "configuration_key": "published.folder", "places": ["directory"] }]),
        );
    let ceyx = Release::tool()
        .with_module("ceyx")
        .with_sheet_value("/accepts", json!([]));
    [
        (Project::Ornis, ornis.signed_by(signer(Project::Ornis))),
        (
            Project::Module(Module::Accipiter),
            accipiter.signed_by(signer(Project::Module(Module::Accipiter))),
        ),
        (
            Project::Module(Module::Menura),
            menura.signed_by(signer(Project::Module(Module::Menura))),
        ),
        (
            Project::Module(Module::Mergus),
            mergus.signed_by(signer(Project::Module(Module::Mergus))),
        ),
        (
            Project::Module(Module::Ceyx),
            ceyx.signed_by(signer(Project::Module(Module::Ceyx))),
        ),
    ]
}

/// The invented releases, built.
pub fn files() -> Vec<ReleaseFiles> {
    releases()
        .into_iter()
        .map(|(_, release)| release.build().expect("built"))
        .collect()
}

/// The table with the row, changed by `change`.
pub fn table(files: &[ReleaseFiles], change: impl FnOnce(&mut Value)) -> Vec<u8> {
    let modules: serde_json::Map<String, Value> = files
        .iter()
        .filter(|files| files.module() != "ornis")
        .map(|files| (files.module().to_owned(), json!(files.version())))
        .collect();
    let modules_of_the_row = files.iter().filter(|files| files.module() != "ornis");
    let sheets: serde_json::Map<String, Value> = modules_of_the_row
        .map(|files| {
            let sheet = files.get(&files.sheet_name()).expect("a sheet");
            (files.module().to_owned(), json!(Sha256::of(sheet).to_hex()))
        })
        .collect();
    let mut table = json!({ "table": 1, "rows": [{
        "ornis": ROW, "status": "current", "delivery_contract": "1.0",
        "platforms": ["linux-x86-64", "windows-x86-64"], "modules": modules, "sheets": sheets,
        "not_included": ["nucifraga"], "bundled_provider": null,
        "tested_commit": "0123456789abcdef0123456789abcdef01234567",
    }]});
    change(&mut table);
    serde_json::to_vec(&table).expect("JSON")
}

/// A verifier that reads the invented bundles of the fixtures.
pub struct TestVerifier;

impl TestVerifier {
    fn verdict(request: &Request, policy: &SignerPolicy) -> Option<Verdict> {
        let bundle: Value = serde_json::from_slice(&std::fs::read(request.bundle()).ok()?).ok()?;
        let bundle = bundle.get("invented_test_bundle")?;
        let file = std::fs::read(request.file()).ok()?;
        let name = request.file().file_name()?.to_str()?;
        let subject = &bundle["subject"];
        let digest = Sha256::of(&file).to_hex();
        if subject["name"] != name || subject["sha256"] != digest {
            return Some(Verdict::SignatureInvalid);
        }
        let identifier = policy.repository_identifier().to_string();
        let signer = &bundle["signer"];
        let expected = signer["subject"].as_str() == Some(policy.subject().as_str())
            && signer["repository_identifier"].as_str() == Some(identifier.as_str());
        Some(if expected {
            Verdict::Verified
        } else {
            Verdict::SignerUnexpected
        })
    }
}

impl Verifier for TestVerifier {
    fn verify(&self, request: &Request, policy: &SignerPolicy) -> Verdict {
        Self::verdict(request, policy).unwrap_or(Verdict::SignatureInvalid)
    }
}

/// The name of the table of the row.
pub const TABLE: &str = "ornis-0.3.0-compatibility.json";

/// A folder with the staged files, and the one of the copies.
pub struct Staged(pub PathBuf);

impl Staged {
    pub fn new(test: &str, files: &[ReleaseFiles], table: &[u8]) -> Self {
        let staged = Self(std::env::temp_dir().join(format!("ornis-staged-{}-{test}", std::process::id())));
        let _earlier = std::fs::remove_dir_all(&staged.0);
        for release in files {
            let folder = staged.given().join(release.module());
            std::fs::create_dir_all(&folder).expect("a folder");
            release.write_to(&folder).expect("written");
        }
        staged.sign_table(table, Project::Ornis);
        staged
    }

    /// Write the table and its invented signature by `project`.
    pub fn sign_table(&self, table: &[u8], project: Project) {
        // The fixtures sign the files that they attach: the bundle has the form of any other.
        let signed = Release::ornis()
            .with_version(ROW)
            .signed_by(signer(project))
            .build()
            .expect("built");
        let sheet = signed.sheet_name();
        let bundle = signed.get(&format!("{sheet}.sigstore.json")).expect("a bundle");
        let mut bundle: Value = serde_json::from_slice(bundle).expect("JSON");
        let digest = Sha256::of(table).to_hex();
        bundle["invented_test_bundle"]["subject"] = json!({ "name": TABLE, "sha256": digest });
        let folder = self.given().join("ornis");
        std::fs::write(folder.join(TABLE), table).expect("written");
        std::fs::write(folder.join(format!("{TABLE}.sigstore.json")), bundle.to_string()).expect("written");
    }

    pub fn given(&self) -> PathBuf {
        self.0.join("given")
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        let _removed = std::fs::remove_dir_all(&self.0);
    }
}
