//! The files of the invented row in a folder, as somebody else staged them.

use super::{ROW, TestVerifier, signer, version};
use ornis_compatibility::Project;
use ornis_release_files::Platform;
use ornis_test_fixtures::{Release, ReleaseFiles};
use ornis_updater::{Refusal, RowSource, StagedRow, VerifiedRow};
use serde_json::{Value, json};
use std::path::PathBuf;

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
        let digest = ornis_release_files::Sha256::of(table).to_hex();
        bundle["invented_test_bundle"]["subject"] = json!({ "name": TABLE, "sha256": digest });
        let folder = self.given().join("ornis");
        std::fs::write(folder.join(TABLE), table).expect("written");
        std::fs::write(folder.join(format!("{TABLE}.sigstore.json")), bundle.to_string()).expect("written");
    }

    pub fn given(&self) -> PathBuf {
        self.0.join("given")
    }

    pub fn verified(&self, platform: Platform) -> Result<VerifiedRow, Refusal> {
        self.source(platform).verified()
    }

    pub fn source(&self, platform: Platform) -> StagedRow<'static> {
        StagedRow {
            given: self.given(),
            copies: self.0.join("copies"),
            version: version(ROW),
            platform,
            verifier: &TestVerifier,
            trust: PathBuf::new(),
        }
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        let _removed = std::fs::remove_dir_all(&self.0);
    }
}
