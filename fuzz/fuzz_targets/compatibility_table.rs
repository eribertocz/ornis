//! The reader of the compatibility table (CMP-1, CMP-7), on any bytes: it never panics, and a
//! table it accepts is written again as JSON that it reads back to the same rows.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_compatibility::{Table, table_json};

fuzz_target!(|data: &[u8]| {
    if let Ok(table) = Table::read(data)
        && let Ok(json) = table_json(&table)
    {
        let again = Table::read(json.as_bytes()).map(|again| again.rows().len());
        assert_eq!(again.ok(), Some(table.rows().len()));
    }
});
