//! The version of a document of the state folder (ARC-2.5).

use serde::{Deserialize, Serialize};

/// The field `version` of a document whose version is `NUMBER`: any other number is refused.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
pub struct Version<const NUMBER: u32>;

impl<const NUMBER: u32> TryFrom<u32> for Version<NUMBER> {
    type Error = &'static str;

    fn try_from(version: u32) -> Result<Self, Self::Error> {
        if version == NUMBER {
            Ok(Self)
        } else {
            Err("not a known version")
        }
    }
}

impl<const NUMBER: u32> From<Version<NUMBER>> for u32 {
    fn from(_: Version<NUMBER>) -> Self {
        NUMBER
    }
}
