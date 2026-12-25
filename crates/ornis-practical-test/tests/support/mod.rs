//! What the tests of the program share.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "a test file: a failed expectation is a failed test"
)]

use ornis_practical_test::catalog::{Catalog, Language, Message};
use ornis_practical_test::output::Output;

/// The English catalog.
pub fn english() -> Catalog {
    Catalog::of(Language::English).expect("the English catalog")
}

/// An output that keeps every text, and renders them in English.
#[derive(Default)]
pub struct Recorder {
    pub messages: Vec<Message>,
}

impl Recorder {
    /// Every text, rendered in English.
    pub fn lines(&self) -> Vec<String> {
        let catalog = english();
        self.messages.iter().map(|message| catalog.render(message)).collect()
    }
}

impl Output for Recorder {
    fn line(&mut self, message: &Message) {
        self.messages.push(message.clone());
    }

    fn render(&self, message: &Message) -> String {
        english().render(message)
    }
}

/// A folder of its own for one test, removed when the test ends.
pub struct TemporaryFolder(std::path::PathBuf);

impl TemporaryFolder {
    /// A new, empty folder named after `name`.
    pub fn new(name: &str) -> Self {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let number = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!("ornis-practical-test-{name}-{}-{number}", std::process::id()));
        let _removed = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("a temporary folder");
        Self(path)
    }

    /// The folder.
    pub fn path(&self) -> &std::path::Path {
        &self.0
    }

    /// Every file under the folder, with its bytes.
    pub fn files(&self) -> Vec<(std::path::PathBuf, Vec<u8>)> {
        let mut found = Vec::new();
        let mut folders = vec![self.0.clone()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(&folder).expect("a readable folder") {
                let path = entry.expect("an entry").path();
                if path.is_dir() {
                    folders.push(path);
                } else {
                    let bytes = std::fs::read(&path).expect("a readable file");
                    found.push((path, bytes));
                }
            }
        }
        found.sort();
        found
    }
}

impl Drop for TemporaryFolder {
    fn drop(&mut self) {
        let _removed = std::fs::remove_dir_all(&self.0);
    }
}

/// The one-time token the invented candidate gives.
pub const ONE_TIME_TOKEN: &str = "invented-one-time-token-5f2c";

/// An invented static administration key.
pub fn administration_key() -> ornis_practical_test::secrets::AdministrationKey {
    let folder = TemporaryFolder::new("administration-key");
    ornis_practical_test::secrets::ensure_secrets(folder.path(), &ornis_practical_test::randomness::FixedRandomness(7))
        .expect("the secrets")
}

/// An invented candidate that answers the calls of the pinned administration interface.
#[derive(Default)]
pub struct FakeCandidate {
    /// The origin the discovery document gives, `https://office-id.local:8443` when empty.
    pub origin: std::sync::Mutex<String>,
    administrator: std::sync::atomic::AtomicBool,
    client: std::sync::atomic::AtomicBool,
    /// The status an update of the client answers instead of its own, 0 for none.
    pub update_status: std::sync::atomic::AtomicU16,
    unready: std::sync::atomic::AtomicUsize,
    requests: std::sync::Mutex<Vec<ornis_practical_test::http::Request>>,
}

impl FakeCandidate {
    /// A candidate whose administrator exists, as does its client when `client` says so.
    pub fn with_administrator(client: bool) -> Self {
        let candidate = Self::default();
        candidate.administrator.store(true, std::sync::atomic::Ordering::SeqCst);
        candidate.client.store(client, std::sync::atomic::Ordering::SeqCst);
        candidate
    }

    /// A candidate whose discovery document fails `times` times first.
    pub fn ready_after(times: usize) -> Self {
        let candidate = Self::default();
        candidate.unready.store(times, std::sync::atomic::Ordering::SeqCst);
        candidate
    }

    /// Every request, as `METHOD target`.
    pub fn calls(&self) -> Vec<String> {
        let requests = self.requests.lock().expect("the requests");
        requests
            .iter()
            .map(|request| format!("{} {}", request.method, request.target))
            .collect()
    }

    /// The body of the first request `call`, as JSON.
    pub fn body_of(&self, call: &str) -> serde_json::Value {
        let requests = self.requests.lock().expect("the requests");
        let request = requests
            .iter()
            .find(|request| format!("{} {}", request.method, request.target) == call)
            .expect("the call was made");
        serde_json::from_slice(&request.body).expect("a JSON body")
    }

    /// The answer to `request`.
    pub fn answer(&self, request: &ornis_practical_test::http::Request) -> (u16, serde_json::Value) {
        use std::sync::atomic::Ordering;
        self.requests.lock().expect("the requests").push(request.clone());
        let administrator = self.administrator.load(Ordering::SeqCst);
        match (request.method.as_str(), request.target.as_str()) {
            ("GET", "/.well-known/openid-configuration") => {
                let left = self.unready.load(Ordering::SeqCst);
                if left > 0 {
                    self.unready.store(left.saturating_sub(1), Ordering::SeqCst);
                    return (503, serde_json::Value::Null);
                }
                let origin = self.origin.lock().expect("the origin").clone();
                let origin = if origin.is_empty() {
                    "https://office-id.local:8443".to_owned()
                } else {
                    origin
                };
                (
                    200,
                    serde_json::json!({
                        "issuer": origin,
                        "authorization_endpoint": format!("{origin}/authorize"),
                        "token_endpoint": format!("{origin}/api/oidc/token"),
                    }),
                )
            }
            ("GET", "/api/admin/users?search=admin") if administrator => (
                200,
                serde_json::json!({"data": [{"id": "user-0", "username": "admin-2"}, {"id": "user-1", "username": "admin"}]}),
            ),
            ("GET", "/api/admin/users?search=admin") => (200, serde_json::json!({"data": []})),
            ("POST", "/api/admin/users") => {
                self.administrator.store(true, Ordering::SeqCst);
                (201, serde_json::json!({"id": "user-1"}))
            }
            ("POST", "/api/admin/users/user-1/one-time-access-token") => {
                (201, serde_json::json!({"token": ONE_TIME_TOKEN}))
            }
            ("POST", "/api/admin/clients") => {
                self.client.store(true, Ordering::SeqCst);
                (201, serde_json::json!({"id": "ornis-practical-test"}))
            }
            ("PUT", "/api/admin/clients/ornis-practical-test") if self.update_status.load(Ordering::SeqCst) != 0 => {
                (self.update_status.load(Ordering::SeqCst), serde_json::Value::Null)
            }
            ("PUT", "/api/admin/clients/ornis-practical-test") if self.client.load(Ordering::SeqCst) => {
                (200, serde_json::json!({"id": "ornis-practical-test"}))
            }
            _ => (404, serde_json::Value::Null),
        }
    }
}

impl ornis_practical_test::connection::CandidateApi for FakeCandidate {
    fn send(
        &self,
        request: &ornis_practical_test::http::Request,
    ) -> std::io::Result<ornis_practical_test::http::Answer> {
        let (status, body) = self.answer(request);
        Ok(ornis_practical_test::http::Answer {
            status,
            headers: Vec::new(),
            body: body.to_string().into_bytes(),
        })
    }
}
