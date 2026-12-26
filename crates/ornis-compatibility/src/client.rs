//! The addresses of the client of a module that signs persons in (IDP-7.10): paths, never whole addresses, so that a
//! client sends nobody to another place than the module.

/// The most characters of a path.
const LONGEST: usize = 200;

/// A path under the address of a module: it begins with one `/`, and has no `..`, query nor fragment.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClientPath(String);

impl ClientPath {
    /// The path of `text`, or `None` when it is not one.
    pub fn parse(text: &str) -> Option<Self> {
        let is_known = |byte: u8| byte.is_ascii_alphanumeric() || b"._~/-".contains(&byte);
        let is_path = text.starts_with('/') && !text.starts_with("//") && !text.contains("..");
        (is_path && text.len() <= LONGEST && text.bytes().all(is_known)).then(|| Self(text.to_owned()))
    }

    /// The path as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The scopes of Accipiter that a client may ask for, as the schema lists them (ACS-1.4).
const SCOPES: [&str; 7] = [
    "accipiter:discover",
    "accipiter:query",
    "accipiter:export",
    "accipiter:background",
    "accipiter:operate",
    "accipiter:admin",
    "accipiter:audit",
];

/// The name of a scope that a client asks for (ACS-1.11).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClientScope(&'static str);

impl ClientScope {
    /// The scope whose name is `text`, or `None` when it is not one.
    pub fn parse(text: &str) -> Option<Self> {
        SCOPES.into_iter().find(|name| *name == text).map(Self)
    }

    /// Its name.
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

/// What the client of one module needs.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ClientAddresses {
    /// Where a person comes back after the sign-in; never empty.
    pub redirect_paths: Vec<ClientPath>,
    /// Where it comes back after the sign-out.
    pub sign_out_paths: Vec<ClientPath>,
    /// Where the provider tells that a session ended (IDP-7.8).
    pub back_channel_logout_path: Option<ClientPath>,
    /// Whether it renews its tokens (M10).
    pub offline_access: bool,
    /// The scopes that it asks for (ACS-1.11), each once; empty in a row that does not state them.
    pub scopes: Vec<ClientScope>,
}
