//! The reader of the compatibility table (CMP-1, CMP-7), on any bytes: it never panics, a table
//! it accepts is written again as JSON that the reader and the writer read back to the same rows. The
//! writer refuses only a field that it does not know, and what the reader refuses (CMP-7.4).
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_compatibility::{SourceTable, Table, TableError, table_json};

fuzz_target!(|data: &[u8]| {
    let read = Table::read(data);
    let source = SourceTable::read(data);
    match &source {
        Ok(source) => assert_eq!(read.as_ref(), Ok(source.table())),
        Err(TableError::UnknownField { .. }) => {}
        Err(error) => assert_eq!(read.as_ref(), Err(error)),
    }
    if let Ok(table) = read
        && let Ok(json) = table_json(&table)
    {
        assert_eq!(Table::read(json.as_bytes()).as_ref(), Ok(&table));
        let again = SourceTable::read(json.as_bytes());
        assert_eq!(again.as_ref().map(SourceTable::table), Ok(&table));
    }
});
