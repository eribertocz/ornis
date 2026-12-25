//! The document of `links.json`: what is kept of each link, never the link.

use crate::link::Digest;
use ornis_durable::Version;
use serde::{Deserialize, Serialize};
use std::time::{Duration, SystemTime};

/// The file of the links.
pub const LINKS_FILE: &str = "links.json";
/// How long what is left of an ended link is kept, so that who opens it late reads why it does not work.
const KEPT: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// What a link is for, which decides how long it lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Purpose {
    /// The first administrator (INS-6.2).
    FirstStart,
    /// An invited person (ACS-6.2).
    Invitation,
    /// A new passkey of a person who exists (ACS-6.5).
    Registration,
    /// The rescue (ADM-5.3).
    Rescue,
}

impl Purpose {
    /// How long a link lives [Default].
    pub const fn length(self) -> Duration {
        const HOUR: u64 = 60 * 60;
        Duration::from_secs(match self {
            Self::FirstStart => HOUR,
            Self::Invitation => 7 * 24 * HOUR,
            Self::Registration => 24 * HOUR,
            Self::Rescue => HOUR / 4,
        })
    }
}

/// What happened with a link.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "lowercase", deny_unknown_fields)]
pub enum Phase {
    /// Nobody used it yet.
    Open,
    /// One browser used it, and may ask again until its end (IDP-8.5).
    Used {
        /// The digest of the cookie of that browser.
        cookie: Digest,
    },
    /// What it was for is done.
    Done,
    /// Its time ended, a newer one took its place, or somebody cancelled it.
    Ended,
}

/// What is kept of one link.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kept {
    /// The digest of the link.
    pub digest: Digest,
    /// What it is for.
    pub purpose: Purpose,
    /// The subject of the person it is for, once there is one.
    pub subject: Option<String>,
    /// When it was made.
    #[serde(with = "ornis_clock::instant")]
    pub created: SystemTime,
    /// The instant of the system clock when it ends.
    #[serde(with = "ornis_clock::instant")]
    pub expires: SystemTime,
    /// The seconds of a monotonic clock that it has left, as of the last look.
    pub left: u64,
    /// What happened with it.
    pub phase: Phase,
}

impl Kept {
    /// Whether somebody may still do something with it.
    pub const fn is_alive(&self) -> bool {
        matches!(self.phase, Phase::Open | Phase::Used { .. })
    }
}

/// The document.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Document {
    pub version: Version<1>,
    /// The instant of the system clock at the last look: a clock behind it went back.
    #[serde(with = "ornis_clock::instant")]
    pub seen: SystemTime,
    pub links: Vec<Kept>,
}

impl Document {
    /// Forget the links that ended long ago.
    pub fn forget(&mut self, now: SystemTime) {
        self.links
            .retain(|link| link.is_alive() || now < link.expires.checked_add(KEPT).unwrap_or(now));
    }
}
