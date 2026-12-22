//! Steps 4 and 5 of `start` (PRT-2.3), and the end of a run.

use crate::administration::Administration;
use crate::catalog::{Key, Message};
use crate::connection::LocalCandidate;
use crate::firewall::{CLIENT_PORTS, CLIENT_RULE};
use crate::output::Output;
use crate::pins::settings;
use crate::provider::{prepare_accounts, wait_ready};
use crate::root_pages::root_handler;
use crate::secrets::ensure_secrets;
use crate::server::serve;
use crate::service::{ServiceSpec, credentials_folder, state_folder};
use crate::start::StartRun;
use crate::steps::StepFailed;
use crate::test_client::{TestClient, client_handler};
use ornis_authority::root_qr_code_svg;
use ornis_names::Service;
use rustls::ServerConfig;
use rustls_pki_types::pem::PemObject;
use rustls_pki_types::{CertificateDer, PrivateKeyDer};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

impl StartRun<'_> {
    /// The connection to the candidate of this run.
    fn local_candidate(&self) -> Result<LocalCandidate, StepFailed> {
        let authority = self.authority.as_ref().ok_or(StepFailed)?;
        let host = self.host(Service::BundledProvider);
        LocalCandidate::new(
            self.environment.runtime.clone(),
            &authority.root,
            host,
            self.environment.ports.candidate,
        )
        .map_err(|_| StepFailed)
    }

    /// The service of the candidate of this run.
    fn service_spec(&self) -> Result<ServiceSpec, StepFailed> {
        let pin = self.environment.pins.of(self.candidate).ok_or(StepFailed)?;
        let program = self.program.clone().ok_or(StepFailed)?;
        let program_name = program.file_name().ok_or(StepFailed)?.to_string_lossy().into_owned();
        let state = state_folder(self.candidate, &self.layout);
        let credentials = credentials_folder(self.candidate, &self.layout);
        Ok(ServiceSpec {
            candidate: self.candidate,
            program,
            program_name,
            settings: settings(pin, self.installation.as_str(), &state, &credentials),
            layout: self.layout.clone(),
        })
    }

    /// Step 4 (PRT-2.7, PRT-3.2 to PRT-3.4): the secrets, the service, its readiness, the first
    /// administrator and the client.
    pub(crate) fn service_step(&mut self, output: &mut dyn Output) -> Result<(), StepFailed> {
        let key =
            ensure_secrets(&self.layout.credentials(), self.environment.randomness.as_ref()).map_err(|_| StepFailed)?;
        let spec = self.service_spec()?;
        self.environment.services.start(&spec).map_err(|_| StepFailed)?;
        self.service_started = true;
        let candidate = self.local_candidate()?;
        let (pause, limit) = self.environment.readiness;
        if !wait_ready(&candidate, pause, limit) {
            return Err(StepFailed);
        }
        let pin = self.environment.pins.of(self.candidate).ok_or(StepFailed)?;
        let administration = Administration {
            pin,
            api: &candidate,
            key: &key,
        };
        let changed = self
            .authority
            .as_ref()
            .is_some_and(|authority| authority.changed_address);
        prepare_accounts(&administration, self.installation.as_str(), changed, output).map_err(|_| StepFailed)?;
        Ok(())
    }

    /// The TLS of the test client, with its leaf.
    fn client_tls(&self) -> Result<TlsAcceptor, StepFailed> {
        let leaf = self.client_leaf.as_ref().ok_or(StepFailed)?;
        let chain: Vec<CertificateDer<'static>> = CertificateDer::pem_slice_iter(leaf.chain_pem().as_bytes())
            .collect::<Result<_, _>>()
            .map_err(|_| StepFailed)?;
        let key = PrivateKeyDer::from_pem_slice(leaf.key().expose_pem().as_bytes()).map_err(|_| StepFailed)?;
        let config = ServerConfig::builder_with_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
            .with_safe_default_protocol_versions()
            .map_err(|_| StepFailed)?
            .with_no_client_auth()
            .with_single_cert(chain, key)
            .map_err(|_| StepFailed)?;
        Ok(TlsAcceptor::from(Arc::new(config)))
    }

    /// Step 5 (PRT-3.4, PRT-4.1): the test client on 443 and the root pages on 80.
    pub(crate) fn client_step(&mut self) -> Result<(), StepFailed> {
        let authority = self.authority.as_ref().ok_or(StepFailed)?;
        let redirect = format!("https://{}/callback", self.host(Service::Ceyx));
        let randomness = Box::new(SharedRandomness(Arc::clone(&self.environment.randomness)));
        let client = TestClient::new(self.local_candidate()?, redirect, randomness).map_err(|_| StepFailed)?;
        let qr_code = root_qr_code_svg(&self.installation).map_err(|_| StepFailed)?;
        let root = root_handler(&authority.root, &qr_code);
        let tls = self.client_tls()?;
        let ports = self.environment.ports;
        let runtime = &self.environment.runtime;
        let http = runtime
            .block_on(TcpListener::bind(SocketAddr::new(ports.listen, ports.http)))
            .map_err(|_| StepFailed)?;
        let https = runtime
            .block_on(TcpListener::bind(SocketAddr::new(ports.listen, ports.https)))
            .map_err(|_| StepFailed)?;
        if let Some(firewall) = &self.environment.firewall {
            let program = std::env::current_exe().map_err(|_| StepFailed)?;
            if !firewall.open(CLIENT_RULE, CLIENT_PORTS, &program) {
                return Err(StepFailed);
            }
        }
        self.servers.push(runtime.spawn(serve(http, None, root)));
        self.servers
            .push(runtime.spawn(serve(https, Some(tls), client_handler(Arc::new(client)))));
        Ok(())
    }

    /// End what the run started: the servers, the service, the names and the firewall rules.
    pub fn end(&mut self) {
        for server in self.servers.drain(..) {
            server.abort();
        }
        if self.service_started {
            let _stopped = self.environment.services.stop(self.candidate, &self.layout);
            self.service_started = false;
        }
        if let Some(registrations) = self.registrations.take() {
            registrations.unregister();
        }
        if let Some(firewall) = &self.environment.firewall {
            firewall.close(CLIENT_RULE);
        }
    }

    /// End the run after an interrupt, and print `practical-test.stopped` (PRT-2.4).
    pub fn stop(&mut self, output: &mut dyn Output) {
        self.end();
        output.line(&Message::new(Key::Stopped).with("data", self.layout.data().display().to_string()));
    }
}

/// The randomness of the environment, shared with the test client.
struct SharedRandomness(Arc<dyn crate::randomness::Randomness + Send + Sync>);

impl crate::randomness::Randomness for SharedRandomness {
    fn fill(&self, bytes: &mut [u8]) -> bool {
        self.0.fill(bytes)
    }
}
