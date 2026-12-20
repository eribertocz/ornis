//! The findings of the delivery check of C6: the finding codes, a finding and the report
//! (`spec/delivery/check.md`, DLV-14.5 and DLV-14.6).
#![forbid(unsafe_code)]

mod code;
mod finding;
mod json;
mod pointer;
mod report;
mod sheet;

pub use code::Code;
pub use finding::{Finding, ReleaseFileName, Rule};
pub use pointer::JsonPointer;
pub use report::Report;
pub use sheet::{Deliverer, DeliveryContract, Module, Version};
