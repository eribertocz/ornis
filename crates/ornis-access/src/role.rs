//! The product roles, what each may do in a module, and the group that carries them (ACS-1).

use ornis_findings::Code;
use serde::{Deserialize, Serialize};
use std::fmt;

/// A role that was asked for and is not one of ACS-1.1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnknownRole;

impl UnknownRole {
    /// Its code.
    pub const fn code(self) -> Code {
        Code::RoleUnknown
    }
}

impl fmt::Display for UnknownRole {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the role does not exist")
    }
}

impl std::error::Error for UnknownRole {}

/// One of the four product roles (ACS-1.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProductRole {
    /// Views dashboards and exports what it may view.
    Reader,
    /// Creates and changes dashboards too.
    Author,
    /// Manages people, roles, folders and the installation too.
    Administrator,
    /// Reads the audit log and verifies receipts, and nothing else.
    Auditor,
}

impl ProductRole {
    /// Every role.
    pub const ALL: [Self; 4] = [Self::Reader, Self::Author, Self::Administrator, Self::Auditor];

    /// The key of the role, such as `reader`.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Reader => "reader",
            Self::Author => "author",
            Self::Administrator => "administrator",
            Self::Auditor => "auditor",
        }
    }

    /// The role whose key is `key`.
    pub fn of_key(key: &str) -> Result<Self, UnknownRole> {
        let found = Self::ALL.into_iter().find(|role| role.key() == key);
        found.ok_or(UnknownRole)
    }

    /// The scopes of Accipiter that the role has (ACS-1.4).
    pub const fn scopes(self) -> &'static [Scope] {
        use Scope::{Admin, Audit, Background, Discover, Export, Operate, Query};
        match self {
            Self::Reader => &[Discover, Query, Export],
            Self::Author => &[Discover, Query, Export, Background],
            Self::Administrator => &[Discover, Query, Export, Background, Operate, Admin],
            Self::Auditor => &[Discover, Audit],
        }
    }
}

/// A scope of Accipiter that a role may have (ACS-1.4), declared in the order in which it is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Scope {
    /// `accipiter:discover`.
    Discover,
    /// `accipiter:query`.
    Query,
    /// `accipiter:export`.
    Export,
    /// `accipiter:background`.
    Background,
    /// `accipiter:operate`.
    Operate,
    /// `accipiter:admin`.
    Admin,
    /// `accipiter:audit`.
    Audit,
}

impl Scope {
    /// Every scope.
    pub const ALL: [Self; 7] = [
        Self::Discover,
        Self::Query,
        Self::Export,
        Self::Background,
        Self::Operate,
        Self::Admin,
        Self::Audit,
    ];

    /// The scope whose name is `name`.
    pub fn of_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|scope| scope.name() == name)
    }

    /// The name of the scope.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Discover => "accipiter:discover",
            Self::Query => "accipiter:query",
            Self::Export => "accipiter:export",
            Self::Background => "accipiter:background",
            Self::Operate => "accipiter:operate",
            Self::Admin => "accipiter:admin",
            Self::Audit => "accipiter:audit",
        }
    }
}

/// The roles that a person holds together, which are one group of the bundled provider (ACS-1.9): one
/// of the first three, Auditor, or one of the first three with Auditor (ACS-1.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Assignment {
    /// Reader.
    Reader,
    /// Author.
    Author,
    /// Administrator.
    Administrator,
    /// Only Auditor.
    Auditor,
    /// Reader and Auditor.
    ReaderAuditor,
    /// Author and Auditor.
    AuthorAuditor,
    /// Administrator and Auditor.
    AdministratorAuditor,
}

impl Assignment {
    /// Every assignment, in the order of its groups.
    pub const ALL: [Self; 7] = [
        Self::Reader,
        Self::Author,
        Self::Administrator,
        Self::Auditor,
        Self::ReaderAuditor,
        Self::AuthorAuditor,
        Self::AdministratorAuditor,
    ];

    /// `role`, with Auditor added when `audits`.
    pub const fn new(role: ProductRole, audits: bool) -> Self {
        match (role, audits) {
            (ProductRole::Reader, false) => Self::Reader,
            (ProductRole::Reader, true) => Self::ReaderAuditor,
            (ProductRole::Author, false) => Self::Author,
            (ProductRole::Author, true) => Self::AuthorAuditor,
            (ProductRole::Administrator, false) => Self::Administrator,
            (ProductRole::Administrator, true) => Self::AdministratorAuditor,
            (ProductRole::Auditor, _) => Self::Auditor,
        }
    }

    /// The roles of it, Auditor last.
    pub const fn roles(self) -> &'static [ProductRole] {
        use ProductRole::{Administrator, Auditor, Author, Reader};
        match self {
            Self::Reader => &[Reader],
            Self::Author => &[Author],
            Self::Administrator => &[Administrator],
            Self::Auditor => &[Auditor],
            Self::ReaderAuditor => &[Reader, Auditor],
            Self::AuthorAuditor => &[Author, Auditor],
            Self::AdministratorAuditor => &[Administrator, Auditor],
        }
    }

    /// Whether it holds `role`. Auditor is never implied by another (ACS-1.2).
    pub fn holds(self, role: ProductRole) -> bool {
        self.roles().contains(&role)
    }

    /// Its key, such as `author-auditor`.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Reader => "reader",
            Self::Author => "author",
            Self::Administrator => "administrator",
            Self::Auditor => "auditor",
            Self::ReaderAuditor => "reader-auditor",
            Self::AuthorAuditor => "author-auditor",
            Self::AdministratorAuditor => "administrator-auditor",
        }
    }

    /// The assignment whose key is `key`.
    pub fn of_key(key: &str) -> Result<Self, UnknownRole> {
        let found = Self::ALL.into_iter().find(|assignment| assignment.key() == key);
        found.ok_or(UnknownRole)
    }

    /// The name of its group in the bundled provider.
    pub fn group(self) -> String {
        format!("{GROUP_PREFIX}{}", self.key())
    }

    /// The assignment of the group `name`; `None` for a group that is not of `ornis` (ACS-1.6).
    pub fn of_group(name: &str) -> Option<Self> {
        Self::of_key(name.strip_prefix(GROUP_PREFIX)?).ok()
    }

    /// The scopes that it has, each once, in the order of [`Scope::ALL`].
    pub fn scopes(self) -> Vec<Scope> {
        let has = |scope: &Scope| self.roles().iter().any(|role| role.scopes().contains(scope));
        Scope::ALL.into_iter().filter(has).collect()
    }

    /// What `self` and `other` give both; `None` when they have nothing in common.
    pub fn in_common(self, other: Self) -> Option<Self> {
        let audits = self.holds(ProductRole::Auditor) && other.holds(ProductRole::Auditor);
        // Each of the first three has everything of the one before it (ACS-1.4).
        let first = |assignment: Self| {
            let roles = assignment.roles().iter();
            roles.copied().find(|role| *role != ProductRole::Auditor)
        };
        match (first(self), first(other)) {
            (Some(one), Some(another)) => Some(Self::new(one.min(another), audits)),
            _ => audits.then_some(Self::Auditor),
        }
    }

    /// Whether the change to `new` only adds rights, so that no session has to end (ACS-1.9, ACS-4.3).
    pub fn only_adds(self, new: Self) -> bool {
        let new_scopes = new.scopes();
        self.scopes().iter().all(|scope| new_scopes.contains(scope))
    }
}

impl fmt::Display for Assignment {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.key())
    }
}

/// The beginning of the name of every group of `ornis`.
const GROUP_PREFIX: &str = "ornis-";
/// The claim that carries the scopes of a person, in the access token alone (ACS-1.8).
pub const SCOPES_CLAIM: &str = "ornis_scopes";
/// The claim that carries the groups of a person, in the ID token, and in the access token for whoever authors the model
/// (IDP-7.7).
pub const GROUPS_CLAIM: &str = "groups";

/// The names of `scopes`, separated by spaces.
pub fn written(scopes: &[Scope]) -> String {
    let names: Vec<&str> = scopes.iter().map(|scope| scope.name()).collect();
    names.join(" ")
}

/// The ceiling of the bundled issuer in Accipiter (ACS-1.11): `asked`, the scopes that the clients of the row ask for, and
/// of them only those of Reader while that module does not declare the claim that carries the scopes of a person (ACS-1.8).
pub fn scope_ceiling(module_reads_the_claim: bool, asked: &[Scope]) -> Vec<Scope> {
    let reader = ProductRole::Reader.scopes();
    ceiling(asked, |scope| module_reads_the_claim || reader.contains(&scope))
}

/// The ceiling of the issuer of a company (ACS-1.11): nobody sees whether it gives a scope to a person or to everybody, so
/// none that changes or watches the installation is ever in it, whoever asks for it.
pub fn company_ceiling(asked: &[Scope]) -> Vec<Scope> {
    ceiling(asked, |scope| {
        !matches!(scope, Scope::Operate | Scope::Admin | Scope::Audit)
    })
}

/// Those of `asked` that `may` be in a ceiling, each once, in the order of [`Scope::ALL`].
fn ceiling(asked: &[Scope], may: impl Fn(Scope) -> bool) -> Vec<Scope> {
    let scopes = Scope::ALL.into_iter();
    scopes.filter(|scope| asked.contains(scope) && may(*scope)).collect()
}

/// The role of a module that each group maps to, among those that it publishes (ACS-1.4, ACS-1.9). A
/// group whose role the module does not have is left out: Ceyx has no Auditor (ACS-1.7).
pub fn role_mapping(published: &[String]) -> Vec<(String, String)> {
    let role = |assignment: Assignment| assignment.roles().first().map(|role| role.key());
    let mapped = Assignment::ALL.into_iter().filter_map(|assignment| {
        let role = role(assignment)?;
        let known = published.iter().find(|known| known.eq_ignore_ascii_case(role))?;
        Some((assignment.group(), known.clone()))
    });
    mapped.collect()
}
