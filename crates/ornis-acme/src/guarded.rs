//! The way of `instant-acme` (TEC-1) to its authority: every request of the library passes through [`Guarded`], which sends
//! none to another host and tells what the library hides.

use crate::authority::AcmeError;
use crate::directory::{has_own_addresses, own_address};
use crate::exchange::{Answer, Request, Transport};
use crate::wait::wait_until;
use bytes::Bytes;
use instant_acme::{BodyWrapper, BytesBody, BytesResponse, Error, HttpClient};
use ornis_clock::Clock;
use ornis_configuration::HttpsAddress;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// The way to the authority `directory`, as the library uses it.
#[derive(Clone)]
pub struct Guarded {
    /// The address of its directory.
    pub directory: HttpsAddress,
    /// What carries each request.
    pub transport: Arc<dyn Transport>,
    /// The clock.
    pub clock: Arc<dyn Clock + Send + Sync>,
    /// Why the last request had no answer that the library may read.
    pub failure: Arc<Mutex<Option<AcmeError>>>,
}

impl Guarded {
    /// Send `request` to `address`, when it is of the authority.
    pub async fn send(self, address: String, mut request: Request) -> Result<Answer, AcmeError> {
        let own = own_address(&self.directory, &address).ok_or(AcmeError::Refused)?;
        request.target = if own.path.is_empty() {
            "/".to_owned()
        } else {
            own.path.clone()
        };
        let answer = self.transport.exchange(&self.directory, request).await;
        let mut answer = answer.map_err(|_| AcmeError::Unreachable)?;
        let now = self.clock.now();
        let wait = answer.header("retry-after").and_then(|text| wait_until(text, now));
        if let Some(until) = wait.filter(|_| answer.status >= 400) {
            return Err(AcmeError::Limit(until));
        }
        // The library adds whatever number comes to the time, which one that is too great would stop.
        answer.headers.retain(|(name, _)| name != "retry-after");
        // Some say nothing more of what they do not have.
        if answer.status == 404 && serde_json::from_slice::<serde_json::Value>(&answer.body).is_err() {
            return Err(AcmeError::Gone);
        }
        if answer.status >= 500 || (300..400).contains(&answer.status) {
            return Err(AcmeError::Unreachable);
        }
        let location = answer.header("location");
        let is_own = location.is_none_or(|address| own_address(&self.directory, address).is_some());
        if !is_own || !has_own_addresses(&self.directory, &answer.body) {
            return Err(AcmeError::Refused);
        }
        Ok(answer)
    }

    /// Keep why the last request failed, or that it did not: the library may ask twice.
    fn keep(&self, failure: Option<AcmeError>) {
        *self.failure.lock().unwrap_or_else(PoisonError::into_inner) = failure;
    }

    /// What `error` of the library means.
    pub fn told(&self, error: &Error) -> AcmeError {
        let failure = self.failure.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(failure) = failure {
            return failure;
        }
        let problem = match error {
            Error::Api(problem) => problem,
            // It has no windows of renewal, or does not say back which certificate the new one replaces.
            Error::Unsupported(_) | Error::Other(_) => return AcmeError::Refused,
            // An answer that is none of an authority.
            _ => return AcmeError::Unreachable,
        };
        let kind = problem.r#type.as_deref().unwrap_or_default();
        match kind.strip_prefix("urn:ietf:params:acme:error:") {
            // An account that it lost is made again with the same key, when a person accepts the terms once more.
            Some("userActionRequired" | "accountDoesNotExist") => AcmeError::Terms,
            Some("rateLimited") => AcmeError::Limit(self.clock.now() + UNSAID_WAIT),
            Some("serverInternal" | "badNonce") => AcmeError::Unreachable,
            _ if problem.status == Some(404) => AcmeError::Gone,
            _ => AcmeError::Refused,
        }
    }
}

/// How long it waits when the authority says that there is a limit, and not until when.
const UNSAID_WAIT: Duration = Duration::from_secs(60 * 60);

type Responding = Pin<Box<dyn Future<Output = Result<BytesResponse, Error>> + Send>>;

impl HttpClient for Guarded {
    fn request(&self, request: http::Request<BodyWrapper<Bytes>>) -> Responding {
        let guarded = self.clone();
        Box::pin(async move {
            let (parts, body) = request.into_parts();
            // The one way that the library has to read a body of its own.
            let mut body = BytesResponse::from(http::Response::new(body)).body;
            let text = |value: &http::HeaderValue| value.to_str().unwrap_or_default().to_owned();
            let headers = parts
                .headers
                .iter()
                .map(|(name, value)| (name.to_string(), text(value)));
            let sent = Request {
                method: parts.method.to_string(),
                target: String::new(),
                headers: headers.collect(),
                body: body.into_bytes().await.map_err(Error::Other)?.to_vec(),
            };
            let answer = guarded.clone().send(parts.uri.to_string(), sent).await;
            guarded.keep(answer.as_ref().err().copied());
            let answer = answer.map_err(|_| Error::Str("no answer"))?;
            let mut response = http::Response::builder().status(answer.status);
            for (name, value) in &answer.headers {
                response = response.header(name, value);
            }
            let (parts, ()) = response.body(())?.into_parts();
            let body: Box<dyn BytesBody> = Box::new(Bytes::from(answer.body));
            Ok(BytesResponse { parts, body })
        })
    }
}
