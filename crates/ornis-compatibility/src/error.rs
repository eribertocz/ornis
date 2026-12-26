//! Why the table could not be read.

/// Why the table could not be read: a defect of the data of `ornis`, never of a module.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TableError {
    /// The text is not a table of `compatibility-table-1.schema.json`; `row` is the index of the
    /// row whose value has not the form of its field, when the rest of the table has it.
    Invalid {
        /// The index of the row, in the order of the table.
        row: Option<usize>,
    },
    /// The table to publish has a field that this program does not know, so it would not write it
    /// (CMP-7.4); `row` is the index of the row that has it, `None` for the table itself.
    UnknownField {
        /// The index of the row, in the order of the table.
        row: Option<usize>,
    },
    /// Two rows give the same version of `ornis`: the version identifies the row (CMP-1.2).
    DuplicateRow {
        /// The index of the second row.
        row: usize,
    },
    /// A row is newer than the row before it: rows are newest first (CMP-7.2).
    NotNewestFirst {
        /// The index of the newer row.
        row: usize,
    },
    /// A row from 0.3.0 on, to publish, does not name the release sheet of each module that it includes, and of no other
    /// (CMP-1.5).
    SheetsNotStated {
        /// The index of the row.
        row: usize,
    },
    /// A row to publish has a client without the scopes that it asks for (ACS-1.11).
    ScopesNotStated {
        /// The index of the row.
        row: usize,
    },
    /// A row neither includes a module nor states it does not include it, or does both (CMP-1.3).
    ModulesNotStated {
        /// The index of the row.
        row: usize,
    },
}
