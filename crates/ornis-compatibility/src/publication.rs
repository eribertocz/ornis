//! The publication of the table with every release of `ornis` (CMP-7.1): the whole table as
//! `ornis-<version>-compatibility.json` and as the readable page `ornis-<version>-compatibility.md`,
//! both generated from the same data, byte-identical on every platform.

use crate::row::{Row, Status};
use crate::table::Table;
use ornis_findings::Version;
use serde::Serialize;
use std::collections::BTreeMap;

/// The two files of the table attached to a release of `ornis`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Publication {
    /// `ornis-<version>-compatibility.json`.
    pub json_name: String,
    /// The table as JSON: two-space indentation, the members in the order of the schema,
    /// non-ASCII characters not escaped and one final newline.
    pub json: String,
    /// `ornis-<version>-compatibility.md`.
    pub page_name: String,
    /// The table as a Markdown page: one table row per row of the table, newest first.
    pub page: String,
}

#[derive(Serialize)]
struct TableText<'a> {
    table: u64,
    rows: Vec<RowText<'a>>,
}

#[derive(Serialize)]
struct ProviderText<'a> {
    name: &'a str,
    version: &'a str,
    signer: &'a str,
}

#[derive(Serialize)]
struct RowText<'a> {
    ornis: &'a str,
    status: &'a str,
    delivery_contract: String,
    platforms: Vec<&'a str>,
    modules: BTreeMap<&'a str, &'a str>,
    not_included: Vec<&'a str>,
    bundled_provider: Option<ProviderText<'a>>,
    tested_commit: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    withdrawn_for: Option<Vec<&'a str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    move_to: Option<Option<&'a str>>,
}

fn row_text(row: &Row) -> RowText<'_> {
    let (withdrawn_for, move_to) = match &row.status {
        Status::Withdrawn { withdrawn_for, move_to } => (
            Some(withdrawn_for.iter().map(|advisory| advisory.as_str()).collect()),
            Some(move_to.as_ref().map(Version::as_str)),
        ),
        Status::Current | Status::Superseded => (None, None),
    };
    RowText {
        ornis: row.ornis.as_str(),
        status: row.status.as_str(),
        delivery_contract: row.set.delivery_contract.text(),
        platforms: row.set.platforms.iter().map(|platform| platform.as_str()).collect(),
        modules: row
            .set
            .modules
            .iter()
            .map(|(module, version)| (module.as_str(), version.as_str()))
            .collect(),
        not_included: row.not_included.iter().map(|module| module.as_str()).collect(),
        bundled_provider: row.set.bundled_provider.as_ref().map(|provider| ProviderText {
            name: provider.name.as_str(),
            version: provider.version.as_str(),
            signer: provider.signer.as_str(),
        }),
        tested_commit: row.tested_commit.as_str(),
        withdrawn_for,
        move_to,
    }
}

/// The table as the JSON of `compatibility-table-1.schema.json`.
pub fn table_json(table: &Table) -> Result<String, serde_json::Error> {
    let text = TableText {
        table: 1,
        rows: table.rows().iter().map(row_text).collect(),
    };
    let mut json = serde_json::to_string_pretty(&text)?;
    json.push('\n');
    Ok(json)
}

/// The columns of the page: the fields of a row, in the order of the schema.
const COLUMNS: [&str; 10] = [
    "ornis",
    "status",
    "delivery_contract",
    "platforms",
    "modules",
    "not_included",
    "bundled_provider",
    "tested_commit",
    "withdrawn_for",
    "move_to",
];

/// A value written in a cell: `|` and `\` escaped and every control character as `\u{…}`, so
/// that no value breaks the table.
fn cell(value: &str) -> String {
    let mut text = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '|' => text.push_str("\\|"),
            '\\' => text.push_str("\\\\"),
            control if control.is_control() => text.push_str(&format!("\\u{{{:04x}}}", u32::from(control))),
            other => text.push(other),
        }
    }
    text
}

fn row_cells(row: &RowText<'_>) -> [String; 10] {
    let list = |values: &[&str]| cell(&values.join(", "));
    let modules: Vec<String> = row
        .modules
        .iter()
        .map(|(module, version)| format!("{module} {version}"))
        .collect();
    let provider = row
        .bundled_provider
        .as_ref()
        .map(|provider| format!("{} {}, {}", provider.name, provider.version, provider.signer));
    [
        cell(row.ornis),
        cell(row.status),
        cell(&row.delivery_contract),
        list(&row.platforms),
        cell(&modules.join(", ")),
        list(&row.not_included),
        provider.as_deref().map(cell).unwrap_or_default(),
        cell(row.tested_commit),
        row.withdrawn_for.as_deref().map(list).unwrap_or_default(),
        row.move_to.flatten().map(cell).unwrap_or_default(),
    ]
}

/// The table as a Markdown page headed by its file name, one line per row, newest first.
pub fn table_page(table: &Table, ornis: &Version) -> String {
    let mut page = format!("# ornis-{}-compatibility\n\n", ornis.as_str());
    page.push_str(&format!("| {} |\n", COLUMNS.join(" | ")));
    page.push_str(&format!("|{}\n", "---|".repeat(COLUMNS.len())));
    for row in table.rows() {
        page.push_str(&format!("| {} |\n", row_cells(&row_text(row)).join(" | ")));
    }
    page
}

/// The two files of the table for the release `ornis` of `ornis` (CMP-7.1). The table comes from
/// [`Table::read_source`], which refuses the fields that these files would lose (CMP-7.4).
pub fn publish(table: &Table, ornis: &Version) -> Result<Publication, serde_json::Error> {
    Ok(Publication {
        json_name: format!("ornis-{}-compatibility.json", ornis.as_str()),
        json: table_json(table)?,
        page_name: format!("ornis-{}-compatibility.md", ornis.as_str()),
        page: table_page(table, ornis),
    })
}
