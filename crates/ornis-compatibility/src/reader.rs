//! Reading the table: JSON of the form of `compatibility-table-1.schema.json`, then the rules the
//! schema cannot express (CMP-1.2, CMP-1.3, CMP-7.2). Every object keeps the names of the fields
//! this reader does not know, which are ignored or refused (CMP-7.4).

use crate::error::TableError;
use crate::precedence;
use crate::row::{BundledProvider, CommitId, ContractVersion, PlatformSet, Row, Status, Text};
use crate::table::Table;
use ornis_findings::{Module, Version};
use ornis_release_files::Platform;
use serde::Deserialize;
use serde::de::{IgnoredAny, MapAccess, Visitor};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt;

/// The value of `table` this reader knows.
const TABLE_VERSION: u64 = 1;

/// What to do with a field that this reader does not know (CMP-7.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UnknownFields {
    /// Ignore it: an installation reads a later table.
    Ignored,
    /// Refuse it: the writer never loses a field.
    Refused,
}

/// The fields of an object that this reader does not know, by name.
type Unknown = BTreeMap<String, IgnoredAny>;

#[derive(Deserialize)]
struct RawTable {
    table: u64,
    rows: Vec<RawRow>,
    #[serde(flatten)]
    unknown: Unknown,
}

#[derive(Deserialize)]
struct RawRow {
    ornis: String,
    status: String,
    delivery_contract: String,
    platforms: Vec<String>,
    #[serde(deserialize_with = "members")]
    modules: Vec<(String, String)>,
    not_included: Vec<String>,
    #[serde(default, deserialize_with = "present")]
    bundled_provider: Option<Option<RawProvider>>,
    tested_commit: String,
    withdrawn_for: Option<Vec<String>>,
    #[serde(default, deserialize_with = "present")]
    move_to: Option<Option<String>>,
    #[serde(flatten)]
    unknown: Unknown,
}

#[derive(Deserialize)]
struct RawProvider {
    name: String,
    version: String,
    signer: String,
    #[serde(flatten)]
    unknown: Unknown,
}

/// A member that may be absent (`None`), `null` (`Some(None)`) or a value.
fn present<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<Option<T>>, D::Error> {
    Option::<T>::deserialize(deserializer).map(Some)
}

/// The members of an object in the order of the text, a repeated name kept, so that a module
/// given twice is refused (CMP-1.1).
fn members<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Vec<(String, String)>, D::Error> {
    struct Members;
    impl<'de> Visitor<'de> for Members {
        type Value = Vec<(String, String)>;
        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("an object of texts")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut members = Vec::new();
            while let Some(member) = map.next_entry::<String, String>()? {
                members.push(member);
            }
            Ok(members)
        }
    }
    deserializer.deserialize_map(Members)
}

fn module_of(text: &str) -> Option<Module> {
    Module::ALL.into_iter().find(|module| module.as_str() == text)
}

impl RawRow {
    fn has_unknown_field(&self) -> bool {
        let provider = self.bundled_provider.as_ref().and_then(Option::as_ref);
        !self.unknown.is_empty() || provider.is_some_and(|provider| !provider.unknown.is_empty())
    }
}

/// `UnknownField` for the first object with a field this reader does not know: the table, then
/// each row.
fn refuse_unknown_fields(table: &RawTable) -> Result<(), TableError> {
    if !table.unknown.is_empty() {
        return Err(TableError::UnknownField { row: None });
    }
    match table.rows.iter().position(RawRow::has_unknown_field) {
        Some(row) => Err(TableError::UnknownField { row: Some(row) }),
        None => Ok(()),
    }
}

/// Reads the table from its bytes.
pub(crate) fn read(bytes: &[u8], unknown_fields: UnknownFields) -> Result<Table, TableError> {
    let raw: RawTable = serde_json::from_slice(bytes).map_err(|_| TableError::Invalid { row: None })?;
    if raw.table != TABLE_VERSION {
        return Err(TableError::Invalid { row: None });
    }
    if unknown_fields == UnknownFields::Refused {
        refuse_unknown_fields(&raw)?;
    }
    let rows = raw
        .rows
        .into_iter()
        .enumerate()
        .map(|(index, row)| convert(row).ok_or(TableError::Invalid { row: Some(index) }))
        .collect::<Result<Vec<_>, _>>()?;
    check_rows(&rows)?;
    Ok(Table::new(rows))
}

/// Every row once, newest first (CMP-1.2, CMP-7.2), each stating every module it does not
/// include (CMP-1.3).
fn check_rows(rows: &[Row]) -> Result<(), TableError> {
    for (index, pair) in rows.windows(2).enumerate() {
        if let [newer, older] = pair {
            match precedence::compare(&newer.ornis, &older.ornis) {
                Ordering::Greater => {}
                Ordering::Equal => return Err(TableError::DuplicateRow { row: index + 1 }),
                Ordering::Less => return Err(TableError::NotNewestFirst { row: index + 1 }),
            }
        }
    }
    for (index, row) in rows.iter().enumerate() {
        let stated = Module::ALL.into_iter().all(|module| {
            let included = row.set.release(module).is_some();
            included != row.not_included.contains(&module)
        });
        if !stated {
            return Err(TableError::ModulesNotStated { row: index });
        }
    }
    Ok(())
}

fn convert(raw: RawRow) -> Option<Row> {
    let status = status(&raw.status, raw.withdrawn_for, raw.move_to)?;
    let set = PlatformSet {
        delivery_contract: ContractVersion::parse(&raw.delivery_contract)?,
        platforms: platforms(&raw.platforms)?,
        modules: modules(&raw.modules)?,
        bundled_provider: match raw.bundled_provider? {
            Some(raw) => Some(provider(raw)?),
            None => None,
        },
    };
    Some(Row {
        ornis: Version::parse(&raw.ornis)?,
        status,
        set,
        not_included: not_included(&raw.not_included)?,
        tested_commit: CommitId::parse(&raw.tested_commit)?,
    })
}

fn status(text: &str, withdrawn_for: Option<Vec<String>>, move_to: Option<Option<String>>) -> Option<Status> {
    match (text, withdrawn_for, move_to) {
        ("current", None, None) => Some(Status::Current),
        ("superseded", None, None) => Some(Status::Superseded),
        ("withdrawn", Some(advisories), Some(move_to)) => {
            let withdrawn_for = advisories.into_iter().map(Text::new).collect::<Option<Vec<_>>>()?;
            if withdrawn_for.is_empty() {
                return None;
            }
            let move_to = match move_to {
                Some(version) => Some(Version::parse(&version)?),
                None => None,
            };
            Some(Status::Withdrawn { withdrawn_for, move_to })
        }
        _ => None,
    }
}

fn platforms(texts: &[String]) -> Option<Vec<Platform>> {
    let platforms = texts
        .iter()
        .map(|text| Platform::parse(text))
        .collect::<Option<Vec<_>>>()?;
    let unique = platforms
        .iter()
        .enumerate()
        .all(|(index, platform)| !platforms[..index].contains(platform));
    (!platforms.is_empty() && unique).then_some(platforms)
}

fn modules(members: &[(String, String)]) -> Option<Vec<(Module, Version)>> {
    let mut modules = members
        .iter()
        .map(|(name, version)| Some((module_of(name)?, Version::parse(version)?)))
        .collect::<Option<Vec<_>>>()?;
    let count = modules.len();
    modules.sort_by(|left, right| left.0.as_str().cmp(right.0.as_str()));
    modules.dedup_by(|left, right| left.0 == right.0);
    (count > 0 && modules.len() == count).then_some(modules)
}

fn not_included(texts: &[String]) -> Option<Vec<Module>> {
    let mut modules = texts.iter().map(|text| module_of(text)).collect::<Option<Vec<_>>>()?;
    let count = modules.len();
    modules.sort_by(|left, right| left.as_str().cmp(right.as_str()));
    modules.dedup();
    (modules.len() == count).then_some(modules)
}

fn provider(raw: RawProvider) -> Option<BundledProvider> {
    Some(BundledProvider {
        name: Text::new(raw.name)?,
        version: Text::new(raw.version)?,
        signer: Text::new(raw.signer)?,
    })
}
