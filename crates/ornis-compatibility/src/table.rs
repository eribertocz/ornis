//! The table: every row ever published, newest first (CMP-7.2).

use crate::error::TableError;
use crate::reader::{self, UnknownFields};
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

    /// The table of these bytes, of the form of `compatibility-table-1.schema.json`: every row once
    /// (CMP-1.2), newest first (CMP-7.2), each stating the modules it does not include (CMP-1.3).
    /// A field that this program does not know is ignored, so that it reads a later table
    /// (CMP-7.4).
    pub fn read(bytes: &[u8]) -> Result<Self, TableError> {
        reader::read(bytes, UnknownFields::Ignored)
    }

    /// The table to publish, read as [`Table::read`] does, except that a field this program does
    /// not know is refused: publishing the table would lose it (CMP-7.4).
    pub fn read_source(bytes: &[u8]) -> Result<Self, TableError> {
        reader::read(bytes, UnknownFields::Refused)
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
