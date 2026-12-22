//! `start` (PRT-2.3): the five steps, then `practical-test.ready`.

use crate::authority_files::{Authority, authority_of};
use crate::candidate::CandidateName;
use crate::candidate_file::get_candidate;
use crate::catalog::{Key, Message};
use crate::environment::Environment;
use crate::firewall::test_rules;
use crate::layout::{LEAF_FILE, LEAF_KEY_FILE, Layout};
use crate::names::{publish_names, refused_name, unproved_name};
use crate::network::NetworkCategory;
use crate::output::Output;
use crate::permissions::replace_secret;
use crate::steps::{Step, StepFailed, Steps};
use ornis_authority::{Leaf, root_address};
use ornis_names::{InstallationName, Registrations, Responder, ResponderKind, Service, ServiceName};
use std::path::PathBuf;
use tokio::task::JoinHandle;

/// One run of `start`.
pub struct StartRun<'a> {
    /// What the run acts on.
    pub environment: &'a Environment,
    /// The folders of the data.
    pub layout: Layout,
    /// The installation name.
    pub installation: InstallationName,
    /// The candidate.
    pub candidate: CandidateName,
    /// The candidate's program, once step 1 got it.
    pub program: Option<PathBuf>,
    /// The authority, once step 2 made or read it.
    pub authority: Option<Authority>,
    /// The leaf of the test client.
    pub client_leaf: Option<Leaf>,
    /// The responder chosen for step 3.
    pub responder: Option<Box<dyn Responder>>,
    /// The names, kept while the run lives.
    pub registrations: Option<Registrations>,
    /// Whether step 4 started the service.
    pub service_started: bool,
    /// The servers of step 5.
    pub servers: Vec<JoinHandle<()>>,
}

impl<'a> StartRun<'a> {
    /// A run of `start` for `installation` and `candidate`.
    pub const fn new(
        environment: &'a Environment,
        layout: Layout,
        installation: InstallationName,
        candidate: CandidateName,
    ) -> Self {
        Self {
            environment,
            layout,
            installation,
            candidate,
            program: None,
            authority: None,
            client_leaf: None,
            responder: None,
            registrations: None,
            service_started: false,
            servers: Vec::new(),
        }
    }

    /// The host of `service` under the installation.
    pub fn host(&self, service: Service) -> String {
        ServiceName::new(&self.installation, service).host()
    }

    /// Step 1 (PRT-3.1).
    fn candidate_step(&mut self, output: &mut dyn Output) -> Result<(), StepFailed> {
        let pin = self.environment.pins.of(self.candidate).ok_or(StepFailed)?;
        let program = get_candidate(
            pin,
            &self.environment.platform,
            &self.layout,
            self.environment.fetch.as_ref(),
            output,
        )?;
        self.program = Some(program);
        Ok(())
    }

    /// Step 2 (PRT-4.1, PRT-3.5, PRT-3.6): the authority, the leaf of the test client, and the
    /// leaf of the candidate with its key among the candidate's credentials.
    fn authority_step(&mut self) -> Result<(), StepFailed> {
        let clock = self.environment.clock.as_ref();
        let authority = authority_of(&self.layout.authority(), &self.installation, clock).map_err(|_| StepFailed)?;
        let client = authority
            .intermediate
            .issue_leaf(&self.host(Service::Ceyx), clock)
            .map_err(|_| StepFailed)?;
        let provider = authority
            .intermediate
            .issue_leaf(&self.host(Service::BundledProvider), clock)
            .map_err(|_| StepFailed)?;
        let credentials = self.layout.credentials();
        replace_secret(&credentials.join(LEAF_FILE), provider.chain_pem().as_bytes()).map_err(|_| StepFailed)?;
        replace_secret(&credentials.join(LEAF_KEY_FILE), provider.key().expose_pem().as_bytes())
            .map_err(|_| StepFailed)?;
        self.authority = Some(authority);
        self.client_leaf = Some(client);
        Ok(())
    }

    /// Add the three rules of the firewall (PRT-2.10); whether they exist, or none is needed.
    fn open_firewall(&self) -> bool {
        let Some(firewall) = &self.environment.firewall else {
            return true;
        };
        let (Some(candidate_program), Ok(own_program)) = (&self.program, std::env::current_exe()) else {
            return false;
        };
        test_rules(self.candidate, candidate_program, &own_program)
            .iter()
            .all(|rule| firewall.open(rule))
    }

    /// The responder of step 3. The firewall lets the questions of the devices in before the
    /// responder listens; without its rules there is none, and the step fails (PRT-2.10).
    fn choose_responder(&self) -> Option<Box<dyn Responder>> {
        if !self.open_firewall() {
            return None;
        }
        (self.environment.responder)().ok()
    }

    /// Step 3 (PRT-4.2, PRT-4.4): the names, registered and then proved.
    fn names_step(&mut self, output: &mut dyn Output) -> Result<(), StepFailed> {
        let responder = self.responder.as_deref().ok_or(StepFailed)?;
        let addresses = &self.environment.addresses;
        let address = *addresses.first().ok_or(StepFailed)?;
        let question = self.environment.question.as_ref();
        let problem = match publish_names(responder, &self.installation, addresses) {
            Ok(registrations) => {
                self.registrations = Some(registrations);
                unproved_name(question, &self.installation, address)
            }
            Err(error) => Some(refused_name(&error, question, address).ok_or(StepFailed)?),
        };
        problem.map_or(Ok(()), |text| {
            output.line(&text);
            Err(StepFailed)
        })
    }

    /// The notice of a network that is not private, where the rules of PRT-2.10 let no device in
    /// (PRT-2.12).
    fn network_notice(&self) -> Option<Message> {
        let address = *self.environment.addresses.first()?;
        let category = (self.environment.network)(address)?;
        (category != NetworkCategory::Private).then(|| Message::new(Key::Network))
    }
}

impl Steps for StartRun<'_> {
    fn text(&mut self, step: Step) -> Message {
        let message = Message::new(step.key());
        match step {
            Step::Candidate => {
                let version = self.environment.pins.of(self.candidate).map(|pin| pin.version.clone());
                message
                    .with("candidate", self.candidate.as_str())
                    .with("version", version.unwrap_or_default())
            }
            Step::Names => {
                self.responder = self.choose_responder();
                let kind = self
                    .responder
                    .as_ref()
                    .map_or(ResponderKind::Own, |responder| responder.kind());
                message.with("responder", kind.as_str())
            }
            Step::Authority | Step::Service | Step::Client => message,
        }
    }

    fn run(&mut self, step: Step, output: &mut dyn Output) -> Result<(), StepFailed> {
        match step {
            Step::Candidate => self.candidate_step(output),
            Step::Authority => self.authority_step(),
            Step::Names => self.names_step(output),
            Step::Service => self.service_step(output),
            Step::Client => self.client_step(),
        }
    }

    fn ready(&self) -> Vec<Message> {
        let ready = Message::new(Key::Ready)
            .with("root", root_address(&self.installation))
            .with("client", format!("https://{}/", self.host(Service::Ceyx)));
        std::iter::once(ready).chain(self.network_notice()).collect()
    }
}
