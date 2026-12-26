//! What this door needs of the network: one exchange over HTTPS, through the one door of the outbound connections
//! (ENG-1.14).

use ornis_configuration::HttpsAddress;
use std::fmt;
use std::pin::Pin;

/// A request to send.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Request {
    /// The method, such as `GET`.
    pub method: String,
    /// The path and the query.
    pub target: String,
    /// The headers, but `Host`.
    pub headers: Vec<(String, String)>,
    /// The body.
    pub body: Vec<u8>,
}

impl fmt::Debug for Request {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} {}", self.method, self.target)
    }
}

/// The answer to a request, whatever its status.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Answer {
    /// The status of HTTP.
    pub status: u16,
    /// The headers, their names in lower case.
    pub headers: Vec<(String, String)>,
    /// The body.
    pub body: Vec<u8>,
}

impl fmt::Debug for Answer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Answer({})", self.status)
    }
}

impl Answer {
    /// The value of the first header `name`, written in lower case.
    pub fn header(&self, name: &str) -> Option<&str> {
        let found = self.headers.iter().find(|(known, _)| known == name);
        found.map(|(_, value)| value.as_str())
    }
}

/// The other end did not answer in time, did not prove its name, ended the connection or answered too much.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoAnswer;

/// An exchange that goes on.
pub type Exchanging = Pin<Box<dyn Future<Output = Result<Answer, NoAnswer>> + Send>>;

/// The way to the authority.
pub trait Transport: Send + Sync {
    /// Send `request` to the host of `authority`, which proves its name, and give its answer within a limit of time and of
    /// size. No redirect is followed.
    fn exchange(&self, authority: &HttpsAddress, request: Request) -> Exchanging;
}
