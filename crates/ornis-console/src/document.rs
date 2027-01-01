//! The document of the interface (ARC-3.2), `openapi.json`: every operation with its method, its path and its permission.
//! The server has no other list of them, so one that is not in the document does not exist.

use ornis_access::ProductRole;
use serde_json::Value;
use std::collections::BTreeMap;

const DOCUMENT: &str = include_str!("../openapi.json");
const METHODS: [(&str, &str); 4] = [("get", "GET"), ("put", "PUT"), ("post", "POST"), ("delete", "DELETE")];

/// Who may ask for an operation, whatever else is needed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Allowed {
    /// Everybody, without a session.
    Anyone,
    /// Whoever has a session, with a role or without one (ADM-1.1).
    SignedIn,
    /// Who has one of these roles.
    Roles(Vec<ProductRole>),
}

impl Allowed {
    /// Whether who has a session and `roles` may ask.
    pub fn has(&self, roles: &[ProductRole]) -> bool {
        match self {
            Self::Anyone | Self::SignedIn => true,
            Self::Roles(own) => own.iter().any(|role| roles.contains(role)),
        }
    }
}

/// What an operation answers when it is done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// Another address, for the browser itself.
    Address,
    /// A small page of the server, for the browser itself.
    Page,
    /// The events of a task.
    Events,
    /// JSON, or nothing, with this status.
    Json(u16),
}

/// One operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Operation {
    /// Its name.
    pub name: String,
    /// Its method.
    pub method: &'static str,
    /// Its path, with its values between braces.
    pub path: String,
    /// Who may ask for it.
    pub allowed: Allowed,
    /// Whether it needs a fresh sign-in (ACS-3.5), always or in some cases.
    pub confirmation: bool,
    /// The page where the return of that sign-in goes when no task began.
    pub page: Option<String>,
    /// What it answers.
    pub form: Form,
    /// Whether it takes a body.
    pub has_body: bool,
    /// The names of what its address may say after `?`.
    pub query: Vec<String>,
}

impl Operation {
    /// Whether it changes something.
    pub fn is_order(&self) -> bool {
        self.method != "GET"
    }

    /// The values of `path`, when it is of this operation.
    fn values(&self, path: &str) -> Option<BTreeMap<String, String>> {
        let (mut own, mut given) = (self.path.split('/'), path.split('/'));
        let mut values = BTreeMap::new();
        loop {
            match (own.next(), given.next()) {
                (None, None) => return Some(values),
                (Some(part), Some(value)) => match name_of(part) {
                    Some(name) if is_value(name, value) => {
                        values.insert(name.to_owned(), value.to_owned());
                    }
                    None if part == value => {}
                    _ => return None,
                },
                _ => return None,
            }
        }
    }
}

/// The name of the value that the part `part` of a path has.
fn name_of(part: &str) -> Option<&str> {
    part.strip_prefix('{')?.strip_suffix('}')
}

/// Whether `value` has the form of the value `name` of a path. Nothing of a path is ever decoded.
fn is_value(name: &str, value: &str) -> bool {
    if matches!(name, "task" | "order" | "notice") {
        return is_identifier(value);
    }
    (1..=64).contains(&value.len()) && value.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

/// Whether `text` is an identifier of ARC-4.1.
pub fn is_identifier(text: &str) -> bool {
    text.len() == 32 && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// The operations that the console itself does, whatever program is behind it: those of the session and of the orders. Of
/// `getTask` and `watchTask` it asks its program only for the task.
pub const OWN: [&str; 11] = [
    "signIn",
    "signedIn",
    "confirm",
    "leaveProvider",
    "getSession",
    "signOut",
    "setLanguage",
    "getOrder",
    "takeConfirmed",
    "getTask",
    "watchTask",
];

/// Every operation.
#[derive(Clone, Debug)]
pub struct Document(Vec<Operation>);

impl Document {
    /// The one of this version; `None` when an operation of it states no permission.
    pub fn read() -> Option<Self> {
        Self::of(DOCUMENT)
    }

    fn of(text: &str) -> Option<Self> {
        let document: Value = serde_json::from_str(text).ok()?;
        let mut operations = Vec::new();
        for (path, item) in document.get("paths")?.as_object()? {
            for (key, method) in METHODS {
                if let Some(operation) = item.get(key) {
                    operations.push(operation_of(path, method, operation)?);
                }
            }
        }
        Some(Self(operations))
    }

    /// Every operation, in the order of the document.
    pub fn operations(&self) -> &[Operation] {
        &self.0
    }

    /// The operation of `method` and `path`, with the values of its path.
    pub fn find(&self, method: &str, path: &str) -> Option<(&Operation, BTreeMap<String, String>)> {
        let mut own = self.0.iter().filter(|operation| operation.method == method);
        own.find_map(|operation| Some((operation, operation.values(path)?)))
    }
}

fn operation_of(path: &str, method: &'static str, operation: &Value) -> Option<Operation> {
    let permission = operation.get("x-permission")?;
    let parameters = operation.get("parameters").and_then(Value::as_array);
    let query = parameters.into_iter().flatten().filter(|one| one["in"] == "query");
    Some(Operation {
        name: operation.get("operationId")?.as_str()?.to_owned(),
        method,
        path: path.to_owned(),
        allowed: allowed_of(permission)?,
        confirmation: permission.get("confirmation")?.as_bool()?,
        page: operation.get("x-page").and_then(Value::as_str).map(str::to_owned),
        form: form_of(operation.get("responses")?)?,
        has_body: operation.get("requestBody").is_some(),
        query: query.filter_map(|one| Some(one["name"].as_str()?.to_owned())).collect(),
    })
}

fn allowed_of(permission: &Value) -> Option<Allowed> {
    let roles = permission.get("roles")?.as_array()?;
    let roles: Option<Vec<&str>> = roles.iter().map(Value::as_str).collect();
    match roles?.as_slice() {
        [] => None,
        ["anyone"] => Some(Allowed::Anyone),
        ["signed_in"] => Some(Allowed::SignedIn),
        roles => {
            let roles: Result<Vec<ProductRole>, _> = roles.iter().map(|role| ProductRole::of_key(role)).collect();
            roles.ok().map(Allowed::Roles)
        }
    }
}

fn form_of(responses: &Value) -> Option<Form> {
    let responses = responses.as_object()?;
    let (status, answer) = responses.iter().find(|(status, _)| status.starts_with(['2', '3']))?;
    if status == "303" {
        return Some(Form::Address);
    }
    let is_a = |kind: &str| answer.get("content").is_some_and(|content| content.get(kind).is_some());
    if is_a("text/event-stream") {
        return Some(Form::Events);
    }
    if is_a("text/html") {
        return Some(Form::Page);
    }
    status.parse().ok().map(Form::Json)
}

#[cfg(test)]
mod tests {
    use super::{Allowed, Document};

    #[test]
    fn arc_3_2_case_8_a_document_with_an_operation_without_a_permission_is_none() {
        let with = |permission: &str| {
            Document::of(&format!(
                r#"{{"paths":{{"/a":{{"get":{{"operationId":"a",{permission}"responses":{{"204":{{}}}}}}}}}}}}"#
            ))
        };
        assert!(with("").is_none());
        for wrong in [
            r#"{"roles":[],"confirmation":false}"#,
            r#"{"roles":["owner"],"confirmation":false}"#,
            r#"{"roles":["anyone"]}"#,
        ] {
            assert!(with(&format!(r#""x-permission":{wrong},"#)).is_none(), "{wrong}");
        }
        let right = with(r#""x-permission":{"roles":["signed_in"],"confirmation":false},"#);
        assert_eq!(
            right.map(|document| document.0[0].allowed.clone()),
            Some(Allowed::SignedIn)
        );
    }

    #[test]
    fn arc_3_2_a_path_is_of_one_operation_and_nothing_of_it_is_decoded() {
        let document = Document::read().unwrap_or_else(|| Document(Vec::new()));
        let task = "0".repeat(32);
        let name = |method: &str, path: &str| document.find(method, path).map(|(found, _)| found.name.clone());
        assert_eq!(name("GET", &format!("/api/1/tasks/{task}")).as_deref(), Some("getTask"));
        assert_eq!(
            name("GET", &format!("/api/1/tasks/{task}/events")).as_deref(),
            Some("watchTask")
        );
        assert_eq!(
            name("GET", "/api/1/backups/settings").as_deref(),
            Some("getBackupSettings")
        );
        for path in [
            "/api/1/tasks/1",
            "/api/1/tasks/%30",
            "/api/1/tasks/",
            "/api/1//session",
            "/api/1/session/",
            "/api/1/people/a%2Fb/role",
        ] {
            assert_eq!(name("GET", path), None, "{path}");
        }
        assert_eq!(name("PATCH", "/api/1/session"), None);
    }
}
