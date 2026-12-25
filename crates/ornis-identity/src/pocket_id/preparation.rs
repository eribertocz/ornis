//! A preparation of Pocket ID (IDP-4.4, IDP-4.10), with the administration key that lives as long as it.

use super::answers::User;
use super::way::{Caller, Way, every_page, read};
use super::{GROUPS, USERS, of_user};
use crate::door::{Answered, Preparation, ProviderError};
use crate::encoding::percent_encode;
use crate::exchange::Answer;
use crate::plan::{ADMINISTRATION_CLIENT, ADMINISTRATION_PERMISSIONS, Client, Plan, SETUP_PERSON, TOKEN_MINUTES};
use crate::secret::Secret;
use ornis_access::{Assignment, GROUPS_CLAIM, SCOPES_CLAIM};
use serde::Deserialize;
use serde_json::{Value, json};

const CLIENTS: &str = "/api/admin/clients";
const INTERFACES: &str = "/api/admin/apis";
const POLICIES: &str = "/api/admin/claim-mapping-policies";
/// The policy that ties the claims of `ornis` to `openid` (IDP-7.7). It is never the default one.
const POLICY: &str = "ornis";

/// Something with a name.
#[derive(Deserialize)]
struct Named {
    id: String,
    name: String,
}

/// A module that receives tokens, with its permissions.
#[derive(Deserialize)]
struct Resource {
    id: String,
    resource: String,
    #[serde(default)]
    permissions: Vec<Permission>,
}

#[derive(Deserialize)]
struct Permission {
    id: String,
    key: String,
}

/// A secret of a client, without its value.
#[derive(Deserialize)]
struct KeptSecret {
    id: String,
}

/// What a client may ask of one interface: the access of a person, or its own.
struct Grant<'a> {
    client: &'a str,
    is_own: bool,
    permissions: Vec<String>,
}

/// Pocket ID while a preparation runs.
pub struct PocketIdPreparation {
    way: Way,
    key: Secret,
}

impl PocketIdPreparation {
    /// The provider that `way` reaches, started with the administration key `key`.
    pub const fn new(way: Way, key: Secret) -> Self {
        Self { way, key }
    }

    fn call(&self, method: &str, target: &str, body: Option<&Value>) -> Answered<Answer> {
        self.way.call(Caller::Key(&self.key), method, target, body)
    }

    fn write<T: serde::de::DeserializeOwned>(&self, method: &str, target: &str, body: &Value) -> Answered<T> {
        read(&self.call(method, target, Some(body))?)
    }

    fn every<T: serde::de::DeserializeOwned>(&self, path: &str) -> Answered<Vec<T>> {
        every_page(path, "", |target| self.call("GET", target, None), |_| false)
    }

    /// Have the person that closes the page of the first administrator, deactivated and alone.
    fn have_setup_person(&self) -> Answered<()> {
        let users: Vec<User> = self.every(USERS)?;
        match users.into_iter().find(|user| user.username == SETUP_PERSON) {
            Some(user) if user.disabled && !user.is_admin && user.user_groups.is_empty() => Ok(()),
            Some(user) => {
                let right = json!({ "disabled": true, "isAdmin": false, "userGroupIds": [] });
                self.call("PATCH", &of_user(&user.id), Some(&right)).map(drop)
            }
            None => {
                let person = json!({
                    "username": SETUP_PERSON,
                    "firstName": SETUP_PERSON,
                    "isAdmin": false,
                    "disabled": true,
                });
                self.call("POST", USERS, Some(&person)).map(drop)
            }
        }
    }

    /// The groups of `ornis`, each with its one claim (ACS-1.8, ACS-1.9); their identifiers.
    fn groups(&self) -> Answered<Vec<String>> {
        let known: Vec<Named> = self.every(GROUPS)?;
        let mut identifiers = Vec::new();
        for assignment in Assignment::ALL {
            let name = assignment.group();
            let found = known.iter().find(|group| group.name == name);
            let identifier = match found {
                Some(group) => group.id.clone(),
                None => {
                    let group = json!({ "name": name, "friendlyName": name });
                    self.write::<Named>("POST", GROUPS, &group)?.id
                }
            };
            let claims = json!([{ "key": SCOPES_CLAIM, "value": assignment.scopes_claim() }]);
            let target = format!("/api/admin/custom-claims/user-group/{}", percent_encode(&identifier));
            self.call("PUT", &target, Some(&claims))?;
            identifiers.push(identifier);
        }
        Ok(identifiers)
    }

    /// The policy of the claims: `groups` only in the ID token and the scopes only in the access token.
    fn policy(&self) -> Answered<String> {
        let mapping = |name: &str, source: &str, in_access: bool| {
            json!({
                "claimName": name,
                "sourceType": source,
                "sourceValue": name,
                "scope": ["openid"],
                "accessToken": in_access,
                "idToken": !in_access,
                "userInfo": false,
            })
        };
        let mappings = [
            mapping(GROUPS_CLAIM, "user_field", false),
            mapping(SCOPES_CLAIM, "custom_claim", true),
        ];
        let policy = json!({ "name": POLICY, "claimMappings": mappings });
        let known: Vec<Named> = self.every(POLICIES)?;
        match known.into_iter().find(|known| known.name == POLICY) {
            Some(known) => {
                self.call(
                    "PUT",
                    &format!("{POLICIES}/{}", percent_encode(&known.id)),
                    Some(&policy),
                )?;
                Ok(known.id)
            }
            None => Ok(self.write::<Named>("POST", POLICIES, &policy)?.id),
        }
    }

    /// The interfaces of the modules of `plan`, with their permissions, and that of the provider itself.
    fn interfaces(&self, plan: &Plan) -> Answered<Vec<Resource>> {
        let mut known: Vec<Resource> = self.every(INTERFACES)?;
        for interface in &plan.interfaces {
            let position = known.iter().position(|known| known.resource == interface.resource);
            let identifier = match position {
                Some(position) => known.remove(position).id,
                None => {
                    let made = json!({ "name": interface.name, "resource": interface.resource });
                    self.write::<Resource>("POST", INTERFACES, &made)?.id
                }
            };
            let names = interface.scopes.iter().map(|scope| scope.name());
            let permissions: Vec<Value> = names.map(|name| json!({ "key": name, "name": name })).collect();
            let target = format!("{INTERFACES}/{}/permissions", percent_encode(&identifier));
            known.push(self.write("PUT", &target, &json!({ "permissions": permissions }))?);
        }
        Ok(known)
    }

    /// Write the client `identifier` with `fields`, whether a run before this one left it or not.
    fn client(&self, identifier: &str, fields: &Value) -> Answered<()> {
        let target = format!("{CLIENTS}/{}", percent_encode(identifier));
        match self.call("PATCH", &target, Some(fields)) {
            Err(ProviderError::Missing) => {}
            answered => return answered.map(drop),
        }
        let mut made = fields.clone();
        if let Some(made) = made.as_object_mut() {
            made.insert("id".to_owned(), json!(identifier));
        }
        self.call("POST", CLIENTS, Some(&made)).map(drop)
    }

    /// Give the client `identifier` exactly the secret `secret`. The new one is there before the others go.
    fn secret(&self, identifier: &str, secret: &Secret) -> Answered<()> {
        let target = format!("{CLIENTS}/{}/secrets", percent_encode(identifier));
        let before: Vec<KeptSecret> = read(&self.call("GET", &target, None)?)?;
        // A client may have only a few: all but the last go first, and with them what cuts left.
        let (last, others) = before
            .split_last()
            .map_or((None, &[][..]), |(last, others)| (Some(last), others));
        let remove = |kept: &KeptSecret| self.call("DELETE", &format!("{target}/{}", percent_encode(&kept.id)), None);
        for kept in others {
            remove(kept)?;
        }
        self.call("POST", &target, Some(&json!({ "secret": secret.expose() })))?;
        last.map_or(Ok(()), |kept| remove(kept).map(drop))
    }

    /// Give a client exactly the permissions of `grant` on `interface`.
    fn grant(&self, interface: &Resource, grant: &Grant<'_>) -> Answered<()> {
        let chosen = interface.permissions.iter();
        let chosen = chosen.filter(|permission| grant.permissions.contains(&permission.key));
        let identifiers: Vec<&str> = chosen.map(|permission| permission.id.as_str()).collect();
        if identifiers.len() != grant.permissions.len() {
            return Err(ProviderError::Missing);
        }
        let (own, delegated) = if grant.is_own {
            (identifiers, Vec::new())
        } else {
            (Vec::new(), identifiers)
        };
        let access = json!({
            "userDelegatedAccess": !grant.is_own,
            "clientAccess": grant.is_own,
            "userDelegatedPermissionIds": delegated,
            "clientPermissionIds": own,
        });
        let interface = percent_encode(&interface.id);
        let target = format!("{INTERFACES}/{interface}/clients/{}", percent_encode(grant.client));
        self.call("PUT", &target, Some(&access)).map(drop)
    }

    /// The client of `ornis` (IDP-4.8): no person, no redirect address, and its five permissions.
    fn administration(&self, plan: &Plan, interfaces: &[Resource]) -> Answered<()> {
        let fields = json!({
            "name": ADMINISTRATION_CLIENT,
            "callbackURLs": [],
            "logoutCallbackURLs": [],
            "isPublic": false,
            "pkceEnabled": true,
            "deviceCodeEnabled": false,
            "isGroupRestricted": true,
            "accessTokenDurationMinutes": TOKEN_MINUTES,
        });
        self.client(ADMINISTRATION_CLIENT, &fields)?;
        self.secret(ADMINISTRATION_CLIENT, &plan.administration_secret)?;
        let own = format!("{}/api", self.way.issuer());
        let own = interfaces.iter().find(|interface| interface.resource == own);
        let grant = Grant {
            client: ADMINISTRATION_CLIENT,
            is_own: true,
            permissions: ADMINISTRATION_PERMISSIONS.map(str::to_owned).to_vec(),
        };
        self.grant(own.ok_or(ProviderError::Missing)?, &grant)
    }

    /// One client of the installation (IDP-7.4), that only `groups` may use from its first instant.
    fn module(&self, (client, minutes): (&Client, u64), policy: &str, groups: &[String]) -> Answered<()> {
        let fields = json!({
            "name": client.identifier,
            "callbackURLs": client.returns,
            "logoutCallbackURLs": client.sign_out_returns,
            "backchannelLogoutURL": client.sign_out_notice.as_deref().unwrap_or_default(),
            "isPublic": client.secret.is_none(),
            "pkceEnabled": true,
            "skipConsent": true,
            "deviceCodeEnabled": false,
            "isGroupRestricted": true,
            "accessTokenDurationMinutes": minutes,
            "claimMappingPolicyId": policy,
        });
        self.client(&client.identifier, &fields)?;
        if let Some(secret) = &client.secret {
            self.secret(&client.identifier, secret)?;
        }
        let target = format!("{CLIENTS}/{}/allowed-user-groups", percent_encode(&client.identifier));
        self.call("PUT", &target, Some(&json!({ "userGroupIds": groups })))
            .map(drop)
    }
}

impl Preparation for PocketIdPreparation {
    fn close(&self) -> Answered<()> {
        self.have_setup_person()
    }

    fn prepare(&self, plan: &Plan) -> Answered<()> {
        // First, because until then the first visitor would own the provider (IDP-4.10).
        self.have_setup_person()?;
        let groups = self.groups()?;
        let policy = self.policy()?;
        let interfaces = self.interfaces(plan)?;
        for client in &plan.clients {
            self.module((client, plan.token_minutes), &policy, &groups)?;
            let Some(address) = &client.interface else { continue };
            let asked = plan.interfaces.iter().find(|interface| interface.resource == *address);
            let known = interfaces.iter().find(|interface| interface.resource == *address);
            let (asked, known) = asked.zip(known).ok_or(ProviderError::Missing)?;
            let grant = Grant {
                client: &client.identifier,
                is_own: false,
                permissions: asked.scopes.iter().map(|scope| scope.name().to_owned()).collect(),
            };
            self.grant(known, &grant)?;
        }
        self.administration(plan, &interfaces)
    }
}
