//! The reader of the compatibility table (CMP-1, CMP-7), on any bytes: it never panics, a table
//! it accepts is written again as JSON that the reader reads back to the same rows, and the writer
//! too, unless a row lacks its sheets or the scopes of its clients (CMP-1.5): then the writer had
//! refused the first bytes also. The writer reads nothing that the reader refuses (CMP-7.4).
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_compatibility::{SourceTable, Table, TableError, table_json};

fuzz_target!(|data: &[u8]| {
    let read = Table::read(data);
    let source = SourceTable::read(data);
    if let Ok(source) = &source {
        assert_eq!(read.as_ref(), Ok(source.table()));
    }
    if let Ok(table) = read
        && let Ok(json) = table_json(&table)
    {
        assert_eq!(Table::read(json.as_bytes()).as_ref(), Ok(&table));
        let again = SourceTable::read(json.as_bytes());
        let lacks_a_statement = matches!(
            again,
            Err(TableError::SheetsNotStated { .. } | TableError::ScopesNotStated { .. })
        );
        if lacks_a_statement {
            assert!(source.is_err());
        } else {
            assert_eq!(again.as_ref().map(SourceTable::table), Ok(&table));
        }
    }
});
