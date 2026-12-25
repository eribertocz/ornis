//! The real authority, with `instant-acme` (TEC-1), which signs each request and reads each answer. Every request of the
//! library passes through [`Guarded`], which sends none to another host and tells what the library hides.

use crate::authority::{Account, AcmeAuthority, AcmeError, OrderStep, Window};
use crate::directory::{Directory, has_own_addresses, own_address};
use crate::exchange::{Answer, Request, Transport};
use crate::mark::identifier;
use crate::wait::wait_until;
use bytes::Bytes;
use instant_acme::{
    AuthorizationStatus, BodyWrapper, BytesBody, BytesResponse, ChallengeStatus, ChallengeType, Error, HttpClient,
    Identifier, Key, NewOrder, Order, OrderStatus, RenewalInfo,
};
use ornis_clock::Clock;
use ornis_configuration::HttpsAddress;
use rcgen::{KeyPair, PKCS_ECDSA_P256_SHA256};
use rustls_pki_types::pem::PemObject;
use rustls_pki_types::{CertificateSigningRequestDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};
use zeroize::Zeroizing;

/// The way to the authority `directory`, as the library uses it.
#[derive(Clone)]
struct Guarded {
    directory: HttpsAddress,
    transport: Arc<dyn Transport>,
    clock: Arc<dyn Clock + Send + Sync>,
    /// Why the last request had no answer that the library may read.
    failure: Arc<Mutex<Option<AcmeError>>>,
}

impl Guarded {
    /// Send `request` to `address`, when it is of the authority.
    async fn send(self, address: String, mut request: Request) -> Result<Answer, AcmeError> {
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
    fn told(&self, error: &Error) -> AcmeError {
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

/// The instant so many `seconds` after 1970; before it, 1970. Windows knows no date before 1601 and stops at one.
fn instant(seconds: i64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(u64::try_from(seconds).unwrap_or(0))
}

/// `error` where no order was named: a page that is not there is none of an authority.
const fn without_order(error: AcmeError) -> AcmeError {
    match error {
        AcmeError::Gone => AcmeError::Unreachable,
        error => error,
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

/// The authority whose directory is at an address.
pub struct AcmeClient {
    way: Guarded,
    /// The account that is in use, so that the directory is not asked again before each request.
    known: Mutex<Option<(Account, instant_acme::Account)>>,
}

/// The longest that one call may take, whatever its exchanges: an authority that answers each of them late holds nobody.
const LONGEST_CALL: Duration = Duration::from_secs(60);

/// Run `future` to its end, or to that of its time.
fn block_on<T>(future: impl Future<Output = Result<T, AcmeError>>) -> Result<T, AcmeError> {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
    let runtime = runtime.map_err(|_| AcmeError::Unreachable)?;
    let ended = runtime.block_on(async { tokio::time::timeout(LONGEST_CALL, future).await });
    ended.unwrap_or(Err(AcmeError::Unreachable))
}

/// The challenge of the one name of `order`, by DNS-01 alone (NET-3.2): its state and its value.
async fn dns_challenge(order: &mut Order) -> Result<Option<(ChallengeStatus, String)>, Error> {
    let mut authorizations = order.authorizations();
    let Some(authorization) = authorizations.next().await else {
        return Ok(None);
    };
    let mut authorization = authorization?;
    if matches!(authorization.status, AuthorizationStatus::Valid) {
        return Ok(Some((ChallengeStatus::Valid, String::new())));
    }
    let Some(challenge) = authorization.challenge(ChallengeType::Dns01) else {
        return Ok(None);
    };
    Ok(Some((challenge.status, challenge.key_authorization().dns_value())))
}

impl AcmeClient {
    /// The authority of `directory`, reached through `transport`.
    pub fn new(directory: HttpsAddress, transport: Arc<dyn Transport>, clock: Arc<dyn Clock + Send + Sync>) -> Self {
        let failure = Arc::default();
        Self {
            way: Guarded {
                directory,
                transport,
                clock,
                failure,
            },
            known: Mutex::default(),
        }
    }

    /// Ask for the document at `address`, without an account.
    async fn get(&self, address: &str) -> Result<Answer, AcmeError> {
        let request = Request {
            method: "GET".to_owned(),
            ..Request::default()
        };
        self.way.clone().send(address.to_owned(), request).await
    }

    async fn directory(&self) -> Result<Directory, AcmeError> {
        let answer = self.get(self.way.directory.as_str()).await.map_err(without_order)?;
        if answer.status != 200 {
            return Err(AcmeError::Unreachable);
        }
        Directory::read(&self.way.directory, &answer.body)
    }

    fn builder(&self) -> instant_acme::AccountBuilder {
        instant_acme::Account::builder_with_http(Box::new(self.way.clone()))
    }

    /// `account` in the library, whose directory was read and may be asked.
    async fn account(&self, account: &Account) -> Result<instant_acme::Account, AcmeError> {
        let known = self.known.lock().unwrap_or_else(PoisonError::into_inner).clone();
        if let Some((_, known)) = known.filter(|(of, _)| of == account) {
            return Ok(known);
        }
        self.directory().await?;
        let key = PrivatePkcs8KeyDer::from_pem_slice(account.key.as_bytes()).map_err(|_| AcmeError::Refused)?;
        let directory = self.way.directory.as_str().to_owned();
        let made = self.builder().from_parts(account.address.clone(), key, directory).await;
        let made = made.map_err(|error| self.way.told(&error))?;
        *self.known.lock().unwrap_or_else(PoisonError::into_inner) = Some((account.clone(), made.clone()));
        Ok(made)
    }

    /// The order at `address`, as the authority has it now.
    async fn with_order(&self, account: &Account, address: &str) -> Result<Order, AcmeError> {
        let account = self.account(account).await?;
        // It comes from a file.
        own_address(&self.way.directory, address).ok_or(AcmeError::Refused)?;
        let order = account.order(address.to_owned()).await;
        order.map_err(|error| self.way.told(&error))
    }

    async fn new_order(
        &self,
        account: &instant_acme::Account,
        name: &str,
        replaces: Option<&str>,
    ) -> Result<String, AcmeError> {
        let names = [Identifier::Dns(name.to_owned())];
        let new = NewOrder::new(&names);
        let new = match replaces.and_then(identifier) {
            Some(replaced) => new.replaces(replaced),
            None => new,
        };
        let order = account.new_order(&new).await;
        let order = order.map_err(|error| without_order(self.way.told(&error)))?;
        let own = own_address(&self.way.directory, order.url()).ok_or(AcmeError::Refused)?;
        Ok(own.as_str().to_owned())
    }
}

impl AcmeAuthority for AcmeClient {
    fn terms(&self) -> Result<Option<String>, AcmeError> {
        block_on(async { Ok(self.directory().await?.terms) })
    }

    fn register(&self, known: Option<&Account>) -> Result<Account, AcmeError> {
        let pem = match known {
            Some(known) => known.key.clone(),
            None => {
                let key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).map_err(|_| AcmeError::Refused)?;
                Zeroizing::new(key.serialize_pem())
            }
        };
        let pair = PrivatePkcs8KeyDer::from_pem_slice(pem.as_bytes()).map_err(|_| AcmeError::Refused)?;
        block_on(async {
            self.directory().await?;
            let own = Key::from_pkcs8_der(pair.clone_key()).map_err(|_| AcmeError::Refused)?;
            let directory = self.way.directory.as_str().to_owned();
            let made = self
                .builder()
                .create_from_key((own, PrivateKeyDer::Pkcs8(pair)), directory)
                .await;
            let (made, _) = made.map_err(|error| without_order(self.way.told(&error)))?;
            own_address(&self.way.directory, made.id()).ok_or(AcmeError::Refused)?;
            Ok(Account {
                address: made.id().to_owned(),
                key: pem,
            })
        })
    }

    fn order(&self, account: &Account, name: &str, replaces: Option<&str>) -> Result<String, AcmeError> {
        block_on(async {
            let account = self.account(account).await?;
            let first = self.new_order(&account, name, replaces).await;
            match first {
                // The member only helps the authority. One that does not know the certificate in use, because another gave it,
                // or that was told already, answers as it likes: none of its words is about the name.
                Err(AcmeError::Refused | AcmeError::Unreachable) if replaces.is_some() => {
                    self.new_order(&account, name, None).await
                }
                first => first,
            }
        })
    }

    fn look(&self, account: &Account, order: &str) -> Result<OrderStep, AcmeError> {
        block_on(async {
            let mut order = self.with_order(account, order).await?;
            Ok(match order.state().status {
                OrderStatus::Ready => OrderStep::Ready,
                OrderStatus::Processing => OrderStep::Issuing,
                OrderStatus::Valid => OrderStep::Issued,
                OrderStatus::Invalid => OrderStep::Failed,
                OrderStatus::Pending => {
                    let challenge = dns_challenge(&mut order).await;
                    match challenge.map_err(|error| self.way.told(&error))? {
                        Some((ChallengeStatus::Pending, value)) => OrderStep::Challenge { value },
                        Some((ChallengeStatus::Invalid, _)) => OrderStep::Failed,
                        // Its name is proved, or about to be: the order says it at the next look.
                        Some(_) => OrderStep::Checking,
                        None => OrderStep::Failed,
                    }
                }
            })
        })
    }

    fn answer(&self, account: &Account, order: &str) -> Result<(), AcmeError> {
        block_on(async {
            let mut order = self.with_order(account, order).await?;
            let answered = async {
                let mut authorizations = order.authorizations();
                let authorization = authorizations.next().await;
                let mut authorization = authorization.ok_or(Error::Str("no authorization"))??;
                let challenge = authorization.challenge(ChallengeType::Dns01);
                challenge.ok_or(Error::Str("no challenge"))?.set_ready().await
            };
            answered.await.map_err(|error| self.way.told(&error))
        })
    }

    fn finalize(&self, account: &Account, order: &str, request: &str) -> Result<(), AcmeError> {
        let request =
            CertificateSigningRequestDer::from_pem_slice(request.as_bytes()).map_err(|_| AcmeError::Refused)?;
        block_on(async {
            let mut order = self.with_order(account, order).await?;
            let given = order.finalize_csr(request.as_ref()).await;
            given.map_err(|error| self.way.told(&error))
        })
    }

    fn certificate(&self, account: &Account, order: &str) -> Result<String, AcmeError> {
        block_on(async {
            let mut order = self.with_order(account, order).await?;
            let given = order.certificate().await.map_err(|error| self.way.told(&error))?;
            given.ok_or(AcmeError::Unreachable)
        })
    }

    fn window(&self, certificate: &str) -> Result<Option<Window>, AcmeError> {
        let Some(mark) = crate::mark_of(certificate) else {
            return Ok(None);
        };
        block_on(async {
            let Some(renewal) = self.directory().await?.renewal else {
                return Ok(None);
            };
            let address = format!("{}/{mark}", renewal.as_str());
            let own = own_address(&self.way.directory, &address).ok_or(AcmeError::Refused)?;
            let request = Request {
                method: "GET".to_owned(),
                target: own.path.clone(),
                ..Request::default()
            };
            let answer = self.way.transport.exchange(&self.way.directory, request).await;
            let answer = answer.map_err(|_| AcmeError::Unreachable)?;
            let now = self.way.clock.now();
            let wait = answer.header("retry-after").and_then(|text| wait_until(text, now));
            match (answer.status, wait) {
                (429 | 503, Some(until)) => return Err(AcmeError::Limit(until)),
                (200, _) => {}
                _ => return Ok(None),
            }
            let read = serde_json::from_slice::<RenewalInfo>(&answer.body).ok();
            Ok(read.and_then(|read| {
                let window = read.suggested_window;
                let (start, end) = (
                    instant(window.start.unix_timestamp()),
                    instant(window.end.unix_timestamp()),
                );
                let ask_again = wait.and_then(|until| until.duration_since(now).ok());
                (start < end).then_some(Window { start, end, ask_again })
            }))
        })
    }
}
