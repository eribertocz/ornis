//! The network of a computer in memory: its firewall, its trust, its names, and an authority that signs.

use ornis_authority::{AuthorityLifetimes, NewAuthority, create_authority};
use ornis_clock::{Clock, FixedClock};
use ornis_firewall::SimulatedFirewall;
use ornis_names::{HostsFile, InstallationName, SimulatedHosts};
use ornis_ports::SimulatedPorts;
use ornis_random::TaskIdentifier;
use ornis_services::Power;
use ornis_trust::SimulatedTrust;
use ornis_updater::{LeafIssuer, NetworkDoors, Refusal};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime};

/// The moment of the tests.
pub const NOW: u64 = 1_800_000_000;
/// The `hosts` file of the computer, whose last line has no end.
pub const HOSTS: &[u8] = b"127.0.0.1 localhost\n192.168.1.9 printer";

/// A clock that a test moves. Its copies are the same.
#[derive(Clone)]
pub struct MovedClock(pub Arc<Mutex<u64>>);

impl Clock for MovedClock {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(*self.0.lock().expect("a clock"))
    }
}

/// The authority of the installation `office`, one for all the tests of a file: keys take time.
pub fn authority() -> &'static NewAuthority {
    static AUTHORITY: OnceLock<NewAuthority> = OnceLock::new();
    AUTHORITY.get_or_init(|| new_authority("office"))
}

/// A new authority of `installation`.
pub fn new_authority(installation: &str) -> NewAuthority {
    let installation = InstallationName::parse(installation).expect("a name");
    let clock = FixedClock::at_unix_seconds(NOW);
    create_authority(&installation, AuthorityLifetimes::INSTALLATION, &clock).expect("created")
}

impl Network {
    /// Let the helper have a new authority of `installation`: its root.
    pub fn new_helper(&self, installation: &str) -> &'static ornis_authority::Certificate {
        let made: &'static NewAuthority = Box::leak(Box::new(new_authority(installation)));
        *self.helper.lock().expect("an authority") = made;
        &made.root
    }
}

/// What an address is prepared with.
pub fn address(root: Option<&str>, ports: &[u16]) -> Value {
    json!({ "kind": "prepare-address", "installation": "office", "root": root,
            "ranges": ["192.168.0.0/16"], "ports": ports, "exposed": false, "address": null })
}

/// The doors in memory. Their copies are the same.
#[derive(Clone)]
pub struct Network {
    pub firewall: SimulatedFirewall,
    pub trust: SimulatedTrust,
    pub hosts: SimulatedHosts,
    pub ports: SimulatedPorts,
    pub clock: MovedClock,
    /// The authority of the helper.
    pub helper: Arc<Mutex<&'static NewAuthority>>,
    /// The word with which the helper refuses, when it does.
    pub refuses: Arc<Mutex<Option<String>>>,
    /// The requests that the helper received.
    pub requests: Arc<Mutex<Vec<String>>>,
}

impl Network {
    pub fn new(power: &Power) -> Self {
        let gate = || {
            let power = power.clone();
            Arc::new(move |change: &mut dyn FnMut()| {
                let done = power.change(|| {
                    change();
                    Ok(())
                });
                done.is_ok()
            })
        };
        let trust = SimulatedTrust::new(gate());
        trust.have(b"the root of another program");
        let firewall = SimulatedFirewall::new(gate());
        firewall.take("Ornis-tcp-9443");
        Self {
            firewall,
            trust,
            hosts: SimulatedHosts::new(HOSTS, gate()),
            ports: SimulatedPorts::default(),
            clock: MovedClock(Arc::new(Mutex::new(NOW))),
            helper: Arc::new(Mutex::new(authority())),
            refuses: Arc::default(),
            requests: Arc::default(),
        }
    }

    pub fn doors(&self) -> NetworkDoors {
        NetworkDoors {
            firewall: Arc::new(self.firewall.clone()),
            trust: Arc::new(self.trust.clone()),
            hosts: Arc::new(self.hosts.clone()),
            ports: Arc::new(self.ports.clone()),
        }
    }

    /// The text of the `hosts` file.
    pub fn hosts_text(&self) -> String {
        String::from_utf8(self.hosts.read().expect("readable")).expect("text")
    }

    /// Whether the firewall, the trust and the names are as before any installation.
    pub fn is_bare(&self) -> bool {
        self.firewall.rules() == ["Ornis-tcp-9443"]
            && self.trust.roots().len() == 1
            && self.hosts.read().is_ok_and(|text| text == HOSTS)
    }

    /// Whether another computer of the internal network reaches `port`.
    pub fn arrives(&self, port: u16) -> Option<bool> {
        let near = "192.168.1.7".parse().expect("an address");
        self.firewall.lets_in(near, ornis_firewall::Transport::Tcp, port)
    }
}

impl LeafIssuer for Network {
    fn root(&self, _task: TaskIdentifier) -> Result<String, Refusal> {
        match self.refuses.lock().expect("a word").clone() {
            Some(reason) => Err(Refusal::NotSigned(reason)),
            None => Ok(self.helper.lock().expect("an authority").root.pem().to_owned()),
        }
    }

    fn sign(&self, _task: TaskIdentifier, request: &str) -> Result<String, Refusal> {
        self.requests.lock().expect("a list").push(request.to_owned());
        if let Some(reason) = self.refuses.lock().expect("a word").clone() {
            return Err(Refusal::NotSigned(reason));
        }
        let helper = self.helper.lock().expect("an authority");
        let signed = helper.intermediate.sign_request(request, &self.clock);
        let (_, chain) = signed.map_err(|_| Refusal::NotSigned("request".into()))?;
        Ok(chain)
    }
}
