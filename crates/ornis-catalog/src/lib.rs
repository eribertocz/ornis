//! The texts a person reads (ENG-1.9, EXP-4): keys of a catalog in every language, never
//! literals in code. The texts are those of `spec/reference/texts.md`.
#![forbid(unsafe_code)]

mod catalog;
mod key;
mod language;
mod message;

pub use catalog::{Catalog, CatalogError, Catalogs, log_message};
pub use key::{ErrorKey, Key, LogKey};
pub use language::Language;
pub use message::{ErrorMessage, ErrorText, Message};
