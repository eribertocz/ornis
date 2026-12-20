//! The table: every row ever published, newest first (CMP-7.2).

use crate::error::TableError;
use crate::reader;
use crate::row::Row;
use ornis_findings::Version;

/// The platform compatibility table, read and validated.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Table {
    rows: Vec<Row>,
}

impl Table {
    pub(crate) fn new(rows: Vec<Row>) -> Self {
        Self { rows }
    }

    /// The table of these bytes: valid against `compatibility-table-1.schema.json`, every row once
    /// (CMP-1.2), newest first (CMP-7.2), each stating the modules it does not include (CMP-1.3).
    pub fn read(bytes: &[u8]) -> Result<Self, TableError> {
        reader::read(bytes)
    }

    /// Every row, newest first.
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// The row of a release of `ornis` (CMP-1.2).
    pub fn row(&self, ornis: &Version) -> Option<&Row> {
        self.rows.iter().find(|row| row.ornis == *ornis)
    }
}
