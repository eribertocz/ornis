//! What each client of the installation asks for, and so the most that its tokens carry (ACS-1.11).

use crate::role::{Assignment, SCOPES_CLAIM, Scope, written};
use std::collections::{BTreeMap, BTreeSet};

/// The name of the claim of a group that carries its scopes for the client `client`. The claim policy of that client gives it
/// the name [`SCOPES_CLAIM`].
pub fn claim_for(client: &str) -> String {
    format!("{SCOPES_CLAIM}_{client}")
}

/// Whether `claim` is one that may give scopes: that of the tokens, or that of a group for some client.
pub fn is_of_scopes(claim: &str) -> bool {
    let rest = claim.strip_prefix(SCOPES_CLAIM);
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('_'))
}

/// The clients of the installation, each with the scopes that it asks for. One that asks for none, such as that of the
/// console, never has a claim.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Clients(BTreeMap<String, BTreeSet<Scope>>);

impl Clients {
    /// These clients, by their identifiers.
    pub fn new(clients: impl IntoIterator<Item = (String, Vec<Scope>)>) -> Self {
        let clients = clients.into_iter();
        Self(
            clients
                .map(|(client, asked)| (client, asked.into_iter().collect()))
                .collect(),
        )
    }

    /// Their identifiers.
    pub fn identifiers(&self) -> BTreeSet<String> {
        self.0.keys().cloned().collect()
    }

    /// The scopes that a token of `client` carries for whoever has `assignment`: those that are both of its roles and of the
    /// client, as one text; `None` when there is none, and then the token has no claim.
    pub fn scopes(&self, client: &str, assignment: Assignment) -> Option<String> {
        let asked = self.0.get(client)?;
        let mut both = assignment.scopes();
        both.retain(|scope| asked.contains(scope));
        (!both.is_empty()).then(|| written(&both))
    }

    /// The claims of the group of `assignment`: one for each client that has a scope of it, each with its value.
    pub fn claims(&self, assignment: Assignment) -> Vec<(String, String)> {
        let clients = self.0.keys();
        let claim = |client: &String| Some((claim_for(client), self.scopes(client, assignment)?));
        clients.filter_map(claim).collect()
    }
}
