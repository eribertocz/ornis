//! What an installation gives to each module and to its provider so that persons sign in: decided from the
//! release sheets and the provider in use, never from the name of a module (ACS-1.4, ARC-2.4, IDP-7).

use ornis_access::{
    Clients, GROUPS_CLAIM, Mapping, ProductRole, SCOPES_CLAIM, Scope, company_ceiling, role_mapping, scope_ceiling,
};
use ornis_compatibility::{ClientAddresses, ClientPath, Row};
use ornis_findings::Module;
use ornis_identity::{CONSOLE_CLIENT, Client, Interface, Plan, Secret, console_client, token_minutes};
use ornis_module::{Installation, Issuer, IssuerIdentifier};
use ornis_release_sheet::{Bindings, ReleaseSheet};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// A module of the installation as persons and other modules reach it.
#[derive(Clone, Debug)]
pub struct Reached {
    /// Its address, without a final `/` (IDP-7.4).
    pub address: String,
    /// The paths of its client and what it asks for, as the row in service states them (IDP-7.10).
    pub client: Option<ClientAddresses>,
    /// The secret of its client, for one that takes it.
    pub secret: Option<Secret>,
}

/// The provider in use (IDP-1.1). No module knows which one it is (IDP-1.3).
#[derive(Clone, Debug)]
pub enum ProviderInUse {
    /// The bundled one.
    Bundled,
    /// One of the company, or its bridge: its groups, and the client that it gave to each module.
    Company {
        /// The group of each role.
        mapping: Mapping,
        /// The client identifier of each module.
        clients: HashMap<Module, String>,
    },
}

/// The bindings of `sheet`, when it has a configuration.
fn bindings(sheet: &ReleaseSheet) -> Option<&Bindings> {
    sheet.configuration().map(|configuration| &configuration.bindings)
}

/// Whether `sheet` is of a module that takes the access tokens of persons: it has a ceiling for them.
fn takes_tokens(sheet: &ReleaseSheet) -> bool {
    let keys = bindings(sheet).and_then(|bindings| bindings.issuer_keys.as_ref());
    keys.is_some_and(|keys| keys.scope_ceiling.is_some())
}

/// Whether `sheet` is of a module where persons sign in: it takes a client.
fn has_client(sheet: &ReleaseSheet) -> bool {
    let keys = bindings(sheet).and_then(|bindings| bindings.issuer_keys.as_ref());
    keys.is_some_and(|keys| keys.client_id.is_some())
}

/// The scopes that `client` asks for (ACS-1.11).
fn scopes_of(client: &ClientAddresses) -> Vec<Scope> {
    let names = client.scopes.iter().map(|scope| scope.as_str());
    names.filter_map(Scope::of_name).collect()
}

/// The entry of `provider`, whose issuer is `issuer`, in the configuration of `module` (DLV-12.2), where the clients are those
/// of `row`: no token is taken for more than they ask (ACS-1.11). A module that is not in the row, or whose client the
/// company did not make yet, has none.
pub fn issuer_of(
    (installation, row): (&Installation, &Row),
    module: Module,
    issuer: (&IssuerIdentifier, &str),
    provider: &ProviderInUse,
) -> Option<Issuer> {
    let sheet = installation.sheet(module)?;
    let keys = bindings(sheet)?.issuer_keys.as_ref();
    let reads_the_claim = keys.is_some_and(|keys| keys.scope_claim.is_some());
    let asked: Vec<Scope> = row.clients.iter().flat_map(|(_, client)| scopes_of(client)).collect();
    let (client, ceiling, scope_claim) = match provider {
        ProviderInUse::Bundled => {
            let claim = reads_the_claim.then(|| SCOPES_CLAIM.to_owned());
            (
                module.as_str().to_owned(),
                scope_ceiling(reads_the_claim, &asked),
                claim,
            )
        }
        // The company decides the scopes of a person in its own claim: here is only the most of them.
        ProviderInUse::Company { clients, .. } => {
            let client = match clients.get(&module) {
                Some(client) => client.clone(),
                None if has_client(sheet) => return None,
                None => String::new(),
            };
            (client, company_ceiling(&asked), None)
        }
    };
    Some(Issuer {
        identifier: issuer.0.clone(),
        issuer: issuer.1.to_owned(),
        client,
        groups_claim: GROUPS_CLAIM.to_owned(),
        scope_ceiling: ceiling.iter().map(|scope| scope.name().to_owned()).collect(),
        scope_claim,
    })
}

/// The role of `module` that each group of `provider` gives, among those that it publishes (ACS-1.4).
pub fn roles_of(installation: &Installation, module: Module, provider: &ProviderInUse) -> BTreeMap<String, String> {
    let mapping = installation.sheet(module).and_then(bindings);
    let Some(published) = mapping.and_then(|bindings| bindings.role_mapping.as_ref()) else {
        return BTreeMap::new();
    };
    let published: Vec<String> = published.roles.iter().map(|role| role.as_str().to_owned()).collect();
    match provider {
        ProviderInUse::Bundled => role_mapping(&published).into_iter().collect(),
        ProviderInUse::Company { mapping, .. } => {
            let role = |role: ProductRole| {
                let known = published.iter().find(|known| known.eq_ignore_ascii_case(role.key()))?;
                Some((mapping.group(role)?.to_owned(), known.clone()))
            };
            // Of two roles that one group gives, the last one here stays.
            let roles = [
                ProductRole::Auditor,
                ProductRole::Reader,
                ProductRole::Author,
                ProductRole::Administrator,
            ];
            roles.into_iter().filter_map(role).collect()
        }
    }
}

/// The client of `module`, which is reached as `reached` says, or `None` when nobody signs in there or the row does
/// not state its addresses.
fn client_of(installation: &Installation, module: Module, reached: &HashMap<Module, Reached>) -> Option<Client> {
    let sheet = installation.sheet(module).filter(|sheet| has_client(sheet))?;
    let own = reached.get(&module)?;
    let addresses = own.client.as_ref()?;
    let under = |path: &ClientPath| format!("{}{}", own.address, path.as_str());
    let peers = &bindings(sheet)?.peers;
    let called = peers.iter().find_map(|peer| {
        let is_called = installation.sheet(peer.module).is_some_and(takes_tokens);
        reached.get(&peer.module).filter(|_| is_called)
    });
    let takes_secret = bindings(sheet)?.issuer_keys.as_ref()?.client_secret.is_some();
    Some(Client {
        identifier: module.as_str().to_owned(),
        returns: addresses.redirect_paths.iter().map(under).collect(),
        sign_out_returns: addresses.sign_out_paths.iter().map(under).collect(),
        sign_out_notice: addresses.back_channel_logout_path.as_ref().map(under),
        secret: own.secret.clone().filter(|_| takes_secret),
        interface: called.map(|peer| peer.address.clone()),
        scopes: scopes_of(addresses),
        offline_access: addresses.offline_access,
    })
}

/// What a preparation writes in the bundled provider for the modules of `installation` and the console at
/// `console` (IDP-7.1, IDP-7.2): a client for each module where persons sign in, and an interface for each
/// one that takes their tokens.
pub fn plan_of(
    installation: &Installation,
    reached: &HashMap<Module, Reached>,
    console: &str,
    administration_secret: Secret,
    token_lifetime_seconds: u32,
) -> Plan {
    let modules = installation.modules().iter().map(|(module, _)| *module);
    let clients = modules.filter_map(|module| client_of(installation, module, reached));
    let interfaces = installation.modules().iter().filter(|(_, sheet)| takes_tokens(sheet));
    let interfaces = interfaces.filter_map(|(module, _)| {
        Some(Interface {
            name: module.as_str().to_owned(),
            resource: reached.get(module)?.address.clone(),
            scopes: Scope::ALL.to_vec(),
        })
    });
    Plan {
        administration_secret,
        token_minutes: token_minutes(token_lifetime_seconds),
        interfaces: interfaces.collect(),
        clients: std::iter::once(console_client(console)).chain(clients).collect(),
    }
}

/// The modules where persons sign in and that get no client, because `row` does not state the addresses of theirs: the
/// console says so (IDP-7.10).
pub fn without_client(installation: &Installation, row: &Row) -> Vec<Module> {
    let modules = installation.modules().iter().filter(|(_, sheet)| has_client(sheet));
    let without = modules.filter(|(module, _)| row.client(*module).is_none());
    without.map(|(module, _)| *module).collect()
}

/// Every client of `installation`, whose row is `row`, in the bundled provider, that of the console among them: the
/// ones that the groups of `ornis` may use (IDP-7.4), with what each asks for (ACS-1.11).
pub fn clients_of(installation: &Installation, row: Option<&Row>) -> Clients {
    let modules = installation.modules().iter().filter(|(_, sheet)| has_client(sheet));
    let modules = modules.filter_map(|(module, _)| {
        let client = row?.client(*module)?;
        Some((module.as_str().to_owned(), scopes_of(client)))
    });
    Clients::new(modules.chain([(CONSOLE_CLIENT.to_owned(), Vec::new())]))
}

/// The hosts that the provider may reach inside the network: those of the sign-out notices of `plan`, and
/// nothing else (IDP-7.8).
pub fn notified_hosts(plan: &Plan) -> BTreeSet<String> {
    let notices = plan
        .clients
        .iter()
        .filter_map(|client| client.sign_out_notice.as_deref());
    let hosts = notices.filter_map(ornis_configuration::HttpsAddress::parse);
    hosts.map(|address| address.host.to_string()).collect()
}
