//! The publication of the table with every release of `ornis` (CMP-7.1): the whole table as
//! `ornis-<version>-compatibility.json` and as the readable page `ornis-<version>-compatibility.md`,
//! both generated from the same data, byte-identical on every platform.

use crate::client::{ClientAddresses, ClientPath, ClientScope};
use crate::row::{BundledProvider, ProviderFile, Row, Status};
use crate::table::{SourceTable, Table};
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
    #[serde(skip_serializing_if = "Vec::is_empty")]
    files: Vec<FileText<'a>>,
}

#[derive(Serialize)]
struct FileText<'a> {
    platform: &'a str,
    name: &'a str,
    sha256: &'a str,
}

#[derive(Serialize)]
struct ClientText<'a> {
    redirect_paths: Vec<&'a str>,
    sign_out_paths: Vec<&'a str>,
    back_channel_logout_path: Option<&'a str>,
    offline_access: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    scopes: Vec<&'a str>,
}

#[derive(Serialize)]
struct RowText<'a> {
    ornis: &'a str,
    status: &'a str,
    delivery_contract: String,
    platforms: Vec<&'a str>,
    modules: BTreeMap<&'a str, &'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sheets: Option<BTreeMap<&'a str, String>>,
    not_included: Vec<&'a str>,
    bundled_provider: Option<ProviderText<'a>>,
    tested_commit: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    withdrawn_for: Option<Vec<&'a str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    move_to: Option<Option<&'a str>>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    clients: BTreeMap<&'a str, ClientText<'a>>,
}

fn file_text(file: &ProviderFile) -> FileText<'_> {
    FileText {
        platform: file.platform.as_str(),
        name: &file.name,
        sha256: &file.sha256,
    }
}

fn provider_text(provider: &BundledProvider) -> ProviderText<'_> {
    ProviderText {
        name: provider.name.as_str(),
        version: provider.version.as_str(),
        signer: provider.signer.as_str(),
        files: provider.files.iter().map(file_text).collect(),
    }
}

fn client_text(client: &ClientAddresses) -> ClientText<'_> {
    fn paths(paths: &[ClientPath]) -> Vec<&str> {
        paths.iter().map(ClientPath::as_str).collect()
    }
    ClientText {
        redirect_paths: paths(&client.redirect_paths),
        sign_out_paths: paths(&client.sign_out_paths),
        back_channel_logout_path: client.back_channel_logout_path.as_ref().map(ClientPath::as_str),
        offline_access: client.offline_access,
        scopes: client.scopes.iter().map(|scope| ClientScope::as_str(*scope)).collect(),
    }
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
        sheets: row.sheets.as_ref().map(|sheets| {
            let sheets = sheets.iter();
            sheets
                .map(|(module, sheet)| (module.as_str(), sheet.to_hex()))
                .collect()
        }),
        not_included: row.not_included.iter().map(|module| module.as_str()).collect(),
        bundled_provider: row.set.bundled_provider.as_ref().map(provider_text),
        tested_commit: row.tested_commit.as_str(),
        withdrawn_for,
        move_to,
        clients: row
            .clients
            .iter()
            .map(|(module, client)| (module.as_str(), client_text(client)))
            .collect(),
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

/// The columns of the page: the fields of a row that a person reads, in the order of the schema. The files of the
/// provider and the addresses of the clients are only in the JSON.
const COLUMNS: [&str; 11] = [
    "ornis",
    "status",
    "delivery_contract",
    "platforms",
    "modules",
    "sheets",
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

fn row_cells(row: &RowText<'_>) -> [String; 11] {
    let list = |values: &[&str]| cell(&values.join(", "));
    let modules: Vec<String> = row
        .modules
        .iter()
        .map(|(module, version)| format!("{module} {version}"))
        .collect();
    let sheets = row.sheets.iter().flatten();
    let sheets: Vec<String> = sheets.map(|(module, sheet)| format!("{module} {sheet}")).collect();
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
        cell(&sheets.join(", ")),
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

/// The two files of the table for the release `ornis` of `ornis` (CMP-7.1).
pub fn publish(source: &SourceTable, ornis: &Version) -> Result<Publication, serde_json::Error> {
    let table = source.table();
    Ok(Publication {
        json_name: format!("ornis-{}-compatibility.json", ornis.as_str()),
        json: table_json(table)?,
        page_name: format!("ornis-{}-compatibility.md", ornis.as_str()),
        page: table_page(table, ornis),
    })
}
