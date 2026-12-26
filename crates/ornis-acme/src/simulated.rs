//! An authority of the tests (ARC-2.2), in memory: it gives certificates of its own root, looks at the records that a
//! test gives it, and fails when it is told to.

use crate::authority::{Account, AcmeAuthority, AcmeError, OrderStep, Window};
use ornis_clock::Clock;
use rcgen::{
    BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, Issuer, KeyPair, KeyUsagePurpose,
    PublicKeyData, SerialNumber,
};
use rustls_pki_types::CertificateSigningRequestDer;
use rustls_pki_types::pem::PemObject;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use x509_cert::der::Decode;
use zeroize::Zeroizing;

/// What an authority of the tests does wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SimulatedFault {
    /// Every call fails so, until it is told otherwise.
    Every(AcmeError),
    /// It does what the call number `n` from now asks, from 0, and its answer is lost.
    Lost(usize),
}

/// The values of the records of a name.
type Records = Arc<dyn Fn(&str) -> Vec<String> + Send + Sync>;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Order {
    name: String,
    step: OrderStep,
    replaces: Option<String>,
    chain: String,
}

struct State {
    terms: Option<String>,
    accepted: BTreeMap<String, Option<String>>,
    orders: BTreeMap<String, Order>,
    window: Option<Window>,
    lifetime: Duration,
    fault: Option<SimulatedFault>,
    calls: Vec<String>,
    given: u64,
}

/// The authority of the tests.
pub struct SimulatedAuthority {
    clock: Arc<dyn Clock + Send + Sync>,
    records: Records,
    issuer: Issuer<'static, KeyPair>,
    root: String,
    state: Mutex<State>,
}

/// The public key of a request, of P-256 as `ornis` makes it.
struct Requested(Vec<u8>);

impl PublicKeyData for Requested {
    fn der_bytes(&self) -> &[u8] {
        &self.0
    }

    fn algorithm(&self) -> &'static rcgen::SignatureAlgorithm {
        &rcgen::PKCS_ECDSA_P256_SHA256
    }
}

fn requested(request: &str) -> Option<Requested> {
    let der = CertificateSigningRequestDer::from_pem_slice(request.as_bytes()).ok()?;
    let request = x509_cert::request::CertReq::from_der(&der).ok()?;
    Some(Requested(
        request.info.public_key.subject_public_key.as_bytes()?.to_vec(),
    ))
}

/// How long a certificate is before the moment when it is given, so that a slow clock takes it.
const BEFORE: Duration = Duration::from_secs(60 * 60);

impl SimulatedAuthority {
    /// An authority that finds in `records` the values of the records of a name.
    pub fn new(
        clock: Arc<dyn Clock + Send + Sync>,
        records: impl Fn(&str) -> Vec<String> + Send + Sync + 'static,
    ) -> Result<Self, rcgen::Error> {
        let mut params = CertificateParams::new(Vec::new())?;
        params
            .distinguished_name
            .push(DnType::CommonName, "An invented authority");
        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        params.key_usages = vec![KeyUsagePurpose::KeyCertSign];
        let day = Duration::from_secs(24 * 60 * 60);
        (params.not_before, params.not_after) = ((clock.now() - day).into(), (clock.now() + day * 3650).into());
        let key = KeyPair::generate()?;
        let root = params.self_signed(&key)?.pem();
        let state = State {
            terms: Some("https://authority.example/terms/1".to_owned()),
            accepted: BTreeMap::new(),
            orders: BTreeMap::new(),
            window: None,
            lifetime: day * 90,
            fault: None,
            calls: Vec::new(),
            given: 0,
        };
        Ok(Self {
            clock,
            records: Arc::new(records),
            issuer: Issuer::new(params, key),
            root,
            state: Mutex::new(state),
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Its root, in PEM.
    pub fn root(&self) -> &str {
        &self.root
    }

    /// Fail so from now on, or not.
    pub fn set_fault(&self, fault: Option<SimulatedFault>) {
        self.state().fault = fault;
    }

    /// Have these terms from now on: an account that accepted others orders nothing.
    pub fn set_terms(&self, terms: Option<&str>) {
        self.state().terms = terms.map(str::to_owned);
    }

    /// Forget every account: its directory answers as before, and whoever orders is told that the account does not exist.
    pub fn forget_accounts(&self) {
        self.state().accepted.clear();
    }

    /// End every order that is open, as after the week that an authority keeps one.
    pub fn expire_orders(&self) {
        let mut state = self.state();
        let open = state
            .orders
            .values_mut()
            .filter(|order| order.step != OrderStep::Issued);
        open.for_each(|order| order.step = OrderStep::Failed);
    }

    /// Give this window for every certificate.
    pub fn set_window(&self, window: Option<Window>) {
        self.state().window = window;
    }

    /// Give certificates that last so much.
    pub fn set_lifetime(&self, lifetime: Duration) {
        self.state().lifetime = lifetime;
    }

    /// What was asked, in order, and forget it.
    pub fn take_calls(&self) -> Vec<String> {
        std::mem::take(&mut self.state().calls)
    }

    /// The mark of the certificate that each order replaces, in the order of their addresses.
    pub fn replaced(&self) -> Vec<Option<String>> {
        self.state()
            .orders
            .values()
            .map(|order| order.replaces.clone())
            .collect()
    }

    /// Sign a certificate for `name` with the key of `request`: the leaf and this authority.
    pub fn sign(&self, name: &str, request: &str) -> Option<String> {
        let mut params = CertificateParams::new(vec![name.to_owned()]).ok()?;
        params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        params.use_authority_key_identifier_extension = true;
        let (serial, lifetime) = {
            let mut state = self.state();
            state.given += 1;
            (state.given, state.lifetime)
        };
        params.serial_number = Some(SerialNumber::from(serial));
        let now = self.clock.now();
        (params.not_before, params.not_after) = ((now - BEFORE).into(), (now - BEFORE + lifetime).into());
        let leaf = params.signed_by(&requested(request)?, &self.issuer).ok()?;
        Some(format!("{}{}", leaf.pem(), self.root))
    }

    /// Do `act` as the call `named`, unless there is a fault.
    fn call<T>(&self, named: &str, act: impl FnOnce(&mut State) -> Result<T, AcmeError>) -> Result<T, AcmeError> {
        let mut state = self.state();
        state.calls.push(named.to_owned());
        match state.fault {
            Some(SimulatedFault::Every(error)) => Err(error),
            Some(SimulatedFault::Lost(0)) => {
                state.fault = None;
                act(&mut state).and(Err(AcmeError::Unreachable))
            }
            Some(SimulatedFault::Lost(left)) => {
                state.fault = Some(SimulatedFault::Lost(left - 1));
                act(&mut state)
            }
            None => act(&mut state),
        }
    }

    fn order_call<T>(
        &self,
        named: &str,
        (account, address): (&Account, &str),
        act: impl FnOnce(&mut Order) -> Result<T, AcmeError>,
    ) -> Result<T, AcmeError> {
        self.call(named, |state| {
            if !state.accepted.contains_key(&account.address) {
                return Err(AcmeError::Terms);
            }
            act(state.orders.get_mut(address).ok_or(AcmeError::Gone)?)
        })
    }
}

impl AcmeAuthority for SimulatedAuthority {
    fn terms(&self) -> Result<Option<String>, AcmeError> {
        self.call("terms", |state| Ok(state.terms.clone()))
    }

    fn register(&self, known: Option<&Account>) -> Result<Account, AcmeError> {
        self.call("register", |state| {
            let account = match known {
                Some(known) => known.clone(),
                None => Account {
                    address: format!("https://authority.example/account/{}", state.accepted.len() + 1),
                    key: Zeroizing::new(KeyPair::generate().map_err(|_| AcmeError::Refused)?.serialize_pem()),
                },
            };
            state.accepted.insert(account.address.clone(), state.terms.clone());
            Ok(account)
        })
    }

    fn order(&self, account: &Account, name: &str, replaces: Option<&str>) -> Result<String, AcmeError> {
        self.call(&format!("order {name}"), |state| {
            let accepted = state.accepted.get(&account.address).ok_or(AcmeError::Terms)?;
            if *accepted != state.terms {
                return Err(AcmeError::Terms);
            }
            let number = state.orders.len() + 1;
            let order = Order {
                name: name.to_owned(),
                step: OrderStep::Challenge {
                    value: format!("{number:0>43}"),
                },
                replaces: replaces.and_then(crate::mark_of),
                chain: String::new(),
            };
            let address = format!("https://authority.example/order/{number}");
            state.orders.insert(address.clone(), order);
            Ok(address)
        })
    }

    fn look(&self, account: &Account, order: &str) -> Result<OrderStep, AcmeError> {
        self.order_call("look", (account, order), |order| {
            let next = match &order.step {
                OrderStep::Checking => OrderStep::Ready,
                OrderStep::Issuing => OrderStep::Issued,
                step => step.clone(),
            };
            Ok(std::mem::replace(&mut order.step, next))
        })
    }

    fn answer(&self, account: &Account, order: &str) -> Result<(), AcmeError> {
        self.order_call("answer", (account, order), |order| {
            if let OrderStep::Challenge { value } = &order.step {
                let is_there = (self.records)(&order.name).contains(value);
                order.step = if is_there {
                    OrderStep::Checking
                } else {
                    OrderStep::Failed
                };
            }
            Ok(())
        })
    }

    fn finalize(&self, account: &Account, order: &str, request: &str) -> Result<(), AcmeError> {
        let name = self.state().orders.get(order).map(|order| order.name.clone());
        let chain = name.and_then(|name| self.sign(&name, request));
        self.order_call("finalize", (account, order), |order| {
            if order.step != OrderStep::Ready {
                return Err(AcmeError::Refused);
            }
            (order.chain, order.step) = (chain.ok_or(AcmeError::Refused)?, OrderStep::Issuing);
            Ok(())
        })
    }

    fn certificate(&self, account: &Account, order: &str) -> Result<String, AcmeError> {
        self.order_call("certificate", (account, order), |order| {
            let is_there = order.step == OrderStep::Issued;
            is_there.then(|| order.chain.clone()).ok_or(AcmeError::Unreachable)
        })
    }

    fn window(&self, certificate: &str) -> Result<Option<Window>, AcmeError> {
        self.call("window", |state| Ok(crate::mark_of(certificate).and(state.window)))
    }
}
