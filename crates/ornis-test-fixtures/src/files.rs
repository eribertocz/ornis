//! The files of a built fixture release.

use crate::platform::Platform;
use std::collections::BTreeMap;
use std::path::Path;

/// The release files of a fixture release, by name, in byte order of their names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseFiles {
    module: String,
    version: String,
    files: BTreeMap<String, Vec<u8>>,
}

impl ReleaseFiles {
    pub(crate) fn new(module: String, version: String, files: BTreeMap<String, Vec<u8>>) -> Self {
        Self { module, version, files }
    }

    pub(crate) fn insert(&mut self, name: String, content: Vec<u8>) {
        self.files.insert(name, content);
    }

    pub(crate) fn remove(&mut self, name: &str) -> Option<Vec<u8>> {
        self.files.remove(name)
    }

    /// The module of the release, for example `menura`.
    pub fn module(&self) -> &str {
        &self.module
    }

    /// The version of the release, for example `1.7.0`.
    pub fn version(&self) -> &str {
        &self.version
    }

    /// The content of a file, when the release has it.
    pub fn get(&self, name: &str) -> Option<&[u8]> {
        self.files.get(name).map(Vec::as_slice)
    }

    /// Every file, by name and content, in byte order of the names.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.files
            .iter()
            .map(|(name, content)| (name.as_str(), content.as_slice()))
    }

    /// The names of every file, in byte order.
    pub fn names(&self) -> Vec<&str> {
        self.files.keys().map(String::as_str).collect()
    }

    /// Writes every file into a directory the test gives, which must exist.
    pub fn write_to(&self, directory: &Path) -> std::io::Result<()> {
        for (name, content) in &self.files {
            std::fs::write(directory.join(name), content)?;
        }
        Ok(())
    }

    /// The name of the archive of a platform: `.zip` on Windows, `.tar.gz` elsewhere.
    pub fn archive_name(&self, platform: Platform) -> String {
        let ending = if platform.is_windows() { "zip" } else { "tar.gz" };
        self.platform_name(platform, ending)
    }

    /// The name of the bill of materials of a platform.
    pub fn bill_name(&self, platform: Platform) -> String {
        self.platform_name(platform, "cdx.json")
    }

    /// The name of the image of a platform.
    pub fn image_name(&self, platform: Platform) -> String {
        self.platform_name(platform, "oci.tar")
    }

    /// The name of the release sheet.
    pub fn sheet_name(&self) -> String {
        format!("{}-{}-release.json", self.module, self.version)
    }

    /// The name of the checksums file.
    pub fn checksums_name(&self) -> String {
        format!("{}-{}-sha256sums.txt", self.module, self.version)
    }

    fn platform_name(&self, platform: Platform, ending: &str) -> String {
        format!("{}-{}-{}.{ending}", self.module, self.version, platform.as_str())
    }
}
