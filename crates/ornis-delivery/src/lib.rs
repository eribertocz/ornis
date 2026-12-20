//! The program `ornis-delivery` (DLV-14): `check <directory>` and `check --release <module>
//! <version>`, `--report <file>`, `--version` (DLV-14.16), one line per rule group on standard output and the exit codes
//! of DLV-14.7. Only `--release` opens connections, to the hosts of DLV-14.2 only (ENG-1.14).
#![forbid(unsafe_code)]

pub mod arguments;
pub mod download;
pub mod https;
pub mod run;
pub mod sigstore;
pub mod transport;
