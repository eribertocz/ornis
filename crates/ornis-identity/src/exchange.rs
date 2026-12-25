//! What this door needs of the network: one exchange over HTTPS. The program gives it, through the one door
//! of the outbound connections (ENG-1.14), so that nothing here opens a connection.

use ornis_configuration::HttpsAddress;
use std::fmt;
use std::net::IpAddr;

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
    /// Without its headers, its body and its query, which hold secrets.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let path = self.target.split('?').next().unwrap_or_default();
        write!(formatter, "{} {path}", self.method)
    }
}

impl Request {
    /// The same request with the header `name: value`.
    #[must_use]
    pub fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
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
    /// Only its status: the rest may hold a secret.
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

/// Why there is no answer. It says nothing of what the other end did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoAnswer {
    /// The host has an address that is refused: nothing was sent.
    AddressRefused,
    /// The other end did not answer in time, did not prove its name or ended the connection.
    Silent,
    /// The answer is longer than its limit.
    TooLong,
}

/// The bundled provider of this computer, reached on the loopback with its own name.
pub trait LocalProvider: Send + Sync {
    /// Send `request` and give its answer, within a limit of time and of size. No redirect is followed.
    fn exchange(&self, request: &Request) -> Result<Answer, NoAnswer>;
}

/// Any provider, reached at the address that a person wrote or that its document names.
pub trait AnyProvider: Send + Sync {
    /// Send `request` to the host of `address`, only when every address of that host meets `condition`, and
    /// to one of those that were checked (CFG-3.5). An answer ends within 10 seconds and has at most 1 MiB,
    /// and no redirect is followed (IDP-2.1).
    fn exchange(
        &self,
        address: &HttpsAddress,
        condition: &(dyn Fn(IpAddr) -> bool + Sync),
        request: &Request,
    ) -> Result<Answer, NoAnswer>;
}
