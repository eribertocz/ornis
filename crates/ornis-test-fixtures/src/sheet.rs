//! The release sheet of a fixture release, made from a published example (DLV-5).

use crate::error::FixtureError;
use crate::platform::Platform;
use crate::pointer;
use crate::release::SheetChange;
use serde_json::{Value, json};

/// The published example of a `tool` release sheet: Menura.
const TOOL_EXAMPLE: &str = include_str!("../../../spec/contracts/examples/release-sheet-1/tool.json");
/// The published example of a `service` release sheet: Accipiter.
const SERVICE_EXAMPLE: &str = include_str!("../../../spec/contracts/examples/release-sheet-1/service.json");
/// The published example of the release sheet of `ornis` itself (DLV-14.16).
const ORNIS_EXAMPLE: &str = include_str!("../../../spec/contracts/examples/release-sheet-1/ornis.json");

/// The published example a fixture release starts from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Example {
    Tool,
    Service,
    Ornis,
}

impl Example {
    /// The example, as JSON, with the name `module` in place of its own when there is one.
    pub(crate) fn sheet(self, module: Option<&str>) -> Result<Value, FixtureError> {
        let (text, name) = match self {
            Self::Tool => (TOOL_EXAMPLE, "menura"),
            Self::Service => (SERVICE_EXAMPLE, "accipiter"),
            Self::Ornis => (ORNIS_EXAMPLE, "ornis"),
        };
        Ok(match module {
            Some(module) => serde_json::from_str(&text.replace(name, module))?,
            None => serde_json::from_str(text)?,
        })
    }
}

/// A text member of the sheet, or the empty text.
pub(crate) fn text(sheet: &Value, member: &str) -> String {
    sheet[member].as_str().unwrap_or_default().to_owned()
}

/// The programs of the sheet, the main one first, then in the order of the sheet.
pub(crate) fn programs(sheet: &Value) -> Vec<String> {
    let mut programs: Vec<(bool, String)> = sheet["programs"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|program| (program["role"] != "main", text(program, "name")))
        .collect();
    programs.sort_by_key(|(not_main, _)| *not_main);
    programs.into_iter().map(|(_, name)| name).collect()
}

/// One entry of `files[]` of the sheet (DLV-5.4).
pub(crate) struct FileEntry {
    pub(crate) name: String,
    pub(crate) role: &'static str,
    pub(crate) platform: Platform,
    pub(crate) content_sha256: String,
    pub(crate) size: usize,
    pub(crate) image: Option<ImageEntry>,
}

/// The members of `files[]` that only an image has (DLV-2.5).
pub(crate) struct ImageEntry {
    pub(crate) digest: String,
    pub(crate) program_path: String,
    pub(crate) user: &'static str,
}

impl FileEntry {
    fn to_json(&self) -> Value {
        let mut entry = json!({
            "name": self.name,
            "role": self.role,
            "platform": self.platform.as_str(),
            "sha256": self.content_sha256,
            "size": self.size,
        });
        if let Some(image) = &self.image {
            entry["image_digest"] = json!(image.digest);
            entry["program_path"] = json!(image.program_path);
            entry["user"] = json!(image.user);
        }
        entry
    }
}

/// The bytes of the sheet: the example with the version, its tag, the platforms and the files of
/// the fixture, then changed as the test asked; two-space indentation and a final line feed.
pub(crate) fn render(
    mut sheet: Value,
    version: &str,
    platforms: &[Platform],
    entries: &[FileEntry],
    changes: &[SheetChange],
) -> Result<Vec<u8>, FixtureError> {
    sheet["version"] = json!(version);
    sheet["source"]["tag"] = json!(format!("v{version}"));
    sheet["platforms"] = json!(platforms.iter().map(|platform| platform.as_str()).collect::<Vec<_>>());
    let mut files: Vec<&FileEntry> = entries.iter().collect();
    files.sort_by(|first, second| first.name.cmp(&second.name));
    sheet["files"] = Value::Array(files.iter().map(|entry| entry.to_json()).collect());
    for change in changes {
        apply(&mut sheet, change)?;
    }
    if let Some(SheetChange::Bytes(bytes)) = changes
        .iter()
        .rev()
        .find(|change| matches!(change, SheetChange::Bytes(_)))
    {
        return Ok(bytes.clone());
    }
    let mut bytes = serde_json::to_vec_pretty(&sheet)?;
    bytes.push(b'\n');
    Ok(bytes)
}

fn apply(sheet: &mut Value, change: &SheetChange) -> Result<(), FixtureError> {
    match change {
        SheetChange::Set(location, value) => pointer::set(sheet, location, value.clone()),
        SheetChange::Remove(location) => pointer::remove(sheet, location),
        SheetChange::Unlisted(name) => {
            if let Some(files) = sheet["files"].as_array_mut() {
                files.retain(|entry| entry["name"] != name.as_str());
            }
            Ok(())
        }
        SheetChange::WrongSha256(name) => {
            let entries = sheet["files"].as_array_mut().into_iter().flatten();
            for entry in entries.filter(|entry| entry["name"] == name.as_str()) {
                entry["sha256"] = json!("0".repeat(64));
            }
            Ok(())
        }
        SheetChange::Bytes(_) => Ok(()),
    }
}
