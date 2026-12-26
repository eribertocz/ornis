//! What the updater did to the network of the computer: `address.json` (PRC-5.8, 4). It is written before each
//! change, so a power cut leaves nothing that it does not know, and only what it names is ever removed.

use ornis_durable::Version;
use ornis_firewall::Made;
use ornis_trust::Kept;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// What `ornis` asked of the firewall, by which the rules are put in force again at each start.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Asked {
    /// The ranges that the administrator added, already checked.
    pub ranges: Vec<String>,
    /// The ports.
    pub ports: Vec<u16>,
    /// Whether the installation is open to the internet (NET-5.2).
    pub exposed: bool,
}

/// One entry of `rules`: what was asked, or what was made for it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Rule {
    /// What was asked.
    Asked {
        /// It.
        asked: Asked,
    },
    /// Something made in a firewall.
    Made(Made),
}

/// The document of `address.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddressRecord {
    /// The version of the document.
    pub version: Version<1>,
    /// The label of the installation, once an address was prepared.
    pub installation: String,
    /// The SHA-256 of the root that it trusted.
    pub root: Option<String>,
    /// What it changed so that the root is trusted.
    pub trust: Vec<Kept>,
    /// What was asked of the firewall, and every rule made for it.
    pub rules: Vec<Rule>,
    /// The modules whose ports are closed to every other computer (PRC-7.8).
    pub closed: BTreeSet<String>,
    /// The lines written in the `hosts` file (NET-2.10).
    pub hosts: Vec<String>,
}

impl AddressRecord {
    /// What was asked of the firewall.
    pub fn asked(&self) -> Asked {
        let asked = self.rules.iter().find_map(|rule| match rule {
            Rule::Asked { asked } => Some(asked.clone()),
            Rule::Made(_) => None,
        });
        asked.unwrap_or_default()
    }

    /// What was made in the firewalls.
    pub fn made(&self) -> Vec<Made> {
        let made = self.rules.iter().filter_map(|rule| match rule {
            Rule::Made(made) => Some(made.clone()),
            Rule::Asked { .. } => None,
        });
        made.collect()
    }

    /// Record what was asked and what is made for it.
    pub fn set_rules(&mut self, asked: &Asked, made: Vec<Made>) {
        let asked = (*asked != Asked::default()).then(|| Rule::Asked { asked: asked.clone() });
        self.rules = asked.into_iter().chain(made.into_iter().map(Rule::Made)).collect();
    }

    /// Whether nothing is left of an address.
    pub fn is_empty(&self) -> bool {
        self.root.is_none()
            && self.trust.is_empty()
            && self.rules.is_empty()
            && self.closed.is_empty()
            && self.hosts.is_empty()
    }
}
