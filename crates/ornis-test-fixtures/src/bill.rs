//! The CycloneDX 1.5 bill of materials of an archive (DLV-4.5).

use crate::release::BillChange;
use serde_json::{Value, json};

/// The invented third-party component every program embeds.
const LIBRARY: &str = "invented-library";

/// The bill of materials of the archive of a module version: every program, and the one
/// invented library they embed, each with its name, version and licence; then changed as the
/// test asked.
pub(crate) fn render(module: &str, version: &str, programs: &[String], changes: &[&BillChange]) -> Vec<u8> {
    let mut components: Vec<Value> = programs
        .iter()
        .map(|program| {
            json!({
                "type": "application",
                "name": program,
                "version": version,
                "licenses": [{ "expression": "MIT" }],
            })
        })
        .collect();
    components.push(json!({
        "type": "library",
        "name": LIBRARY,
        "version": "1.0.0",
        "licenses": [{ "expression": "Apache-2.0" }],
        "purl": format!("pkg:cargo/{LIBRARY}@1.0.0"),
    }));
    let mut bill = json!({
        "bomFormat": "CycloneDX",
        "specVersion": "1.5",
        "version": 1,
        "metadata": { "component": { "type": "application", "name": module, "version": version } },
        "components": components,
    });
    for change in changes {
        match change {
            BillChange::SpecVersion(spec_version) => bill["specVersion"] = json!(spec_version),
            BillChange::ComponentWithoutLicense => {
                if let Some(Value::Object(library)) = bill["components"].as_array_mut().and_then(|list| list.last_mut())
                {
                    library.remove("licenses");
                }
            }
        }
    }
    let mut text = serde_json::to_vec_pretty(&bill).unwrap_or_default();
    text.push(b'\n');
    text
}
