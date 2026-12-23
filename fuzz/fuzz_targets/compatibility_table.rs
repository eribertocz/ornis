//! The reader of the compatibility table (CMP-1, CMP-7), on any bytes: it never panics, a table
//! it accepts is written again as JSON that both the reader and the writer read back to the same
//! rows, and the writer reads nothing that the reader refuses (CMP-7.4).
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_compatibility::{Table, table_json};

fuzz_target!(|data: &[u8]| {
    let read = Table::read(data);
    if let Ok(source) = Table::read_source(data) {
        assert_eq!(read.as_ref(), Ok(&source));
    }
    if let Ok(table) = read
        && let Ok(json) = table_json(&table)
    {
        assert_eq!(Table::read(json.as_bytes()).as_ref(), Ok(&table));
        assert_eq!(Table::read_source(json.as_bytes()), Ok(table));
    }
});
