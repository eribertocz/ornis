//! Operation 4 and what operation 10 does with the firewall (PRC-5.2, PRC-7.8): the root, the rules and the
//! names of this computer, each through its door, with the record of [`AddressRecord`] ahead of every change.

use crate::message::Address;
use crate::refusal::Refusal;
use crate::updater::Updater;
use ornis_authority::Certificate;
use ornis_firewall::{FirewallError, HostFirewall, Policy, Port, Ranges, Reach, Transport};
use ornis_names::{
    HostsError, HostsFile, InstallationName, NAMES_PORT, ROOT_PORT, Service, ServiceName, hosts_lines, with_names,
    without_lines,
};
use ornis_ports::Ports;
use ornis_random::TaskIdentifier;
use ornis_services::SystemError;
use ornis_trust::{Root, TrustError, TrustStore};
use ornis_updater_files::{AddressRecord, Asked};
use std::io::ErrorKind;
use std::sync::Arc;

/// The doors of the network of this computer.
#[derive(Clone)]
pub struct NetworkDoors {
    /// The firewall.
    pub firewall: Arc<dyn HostFirewall>,
    /// The trust in the root.
    pub trust: Arc<dyn TrustStore>,
    /// The `hosts` file.
    pub hosts: Arc<dyn HostsFile>,
    /// Which program holds a port.
    pub ports: Arc<dyn Ports>,
}

/// A failure of the system in one of the doors.
const fn system(kind: ErrorKind) -> Refusal {
    Refusal::System(SystemError::Failed(kind, None))
}

impl From<FirewallError> for Refusal {
    fn from(error: FirewallError) -> Self {
        match error {
            FirewallError::Taken => system(ErrorKind::AlreadyExists),
            FirewallError::Tool(tool) => Self::System(SystemError::Tool(tool)),
            FirewallError::Failed(kind) => system(kind),
        }
    }
}

impl From<TrustError> for Refusal {
    fn from(error: TrustError) -> Self {
        match error {
            TrustError::NoStore | TrustError::Policy => system(ErrorKind::Unsupported),
            TrustError::Tool(tool) => Self::System(SystemError::Tool(tool)),
            TrustError::Failed(kind) => system(kind),
        }
    }
}

impl From<HostsError> for Refusal {
    fn from(error: HostsError) -> Self {
        match error {
            HostsError::Taken(address) => Self::NameTaken(address),
            HostsError::Failed(kind) => system(kind),
        }
    }
}

/// Who reaches the port of `service` when the installation is open to the internet, or not: the console
/// never leaves the internal network, nor the provider, whose administration has the same port (NET-5.2).
fn reach_of(service: Service, exposed: bool) -> Reach {
    match service {
        Service::Ceyx | Service::Accipiter | Service::Nucifraga if exposed => Reach::Everybody,
        _ => Reach::Internal,
    }
}

/// The policy of `asked`, where the services `closed` are open for `ornis` only.
fn policy_of(asked: &Asked, record: &AddressRecord) -> Result<Policy, Refusal> {
    let ranges = Ranges::parse(asked.ranges.iter().map(String::as_str));
    let ranges = ranges.map_err(|refused| Refusal::RangePublic(refused.0))?;
    let is_closed = |service: Service| record.closed.contains(service.owner());
    let mut ports = Vec::new();
    for number in &asked.ports {
        let service = Service::ALL.into_iter().find(|service| service.port() == *number);
        let (transport, reach) = match (service, *number) {
            (Some(service), _) if is_closed(service) => continue,
            (Some(service), _) => (Transport::Tcp, reach_of(service, asked.exposed)),
            (None, ROOT_PORT) => (Transport::Tcp, Reach::Internal),
            (None, NAMES_PORT) => (Transport::Udp, Reach::Internal),
            // Any other port is not of the installation (NET-4.2, NET-4.5).
            (None, _) => return Err(Refusal::Unknown),
        };
        ports.push(Port {
            transport,
            number: *number,
            reach,
        });
    }
    // Also before any address is prepared, as in a restore at the first start.
    let closed = Service::ALL.into_iter().filter(|service| is_closed(*service));
    ports.extend(closed.map(|service| Port {
        transport: Transport::Tcp,
        number: service.port(),
        reach: Reach::Nobody,
    }));
    ports.sort_by_key(|port| port.number);
    if ports.windows(2).any(|two| two[0].number == two[1].number) {
        return Err(Refusal::Unknown);
    }
    Ok(Policy { ranges, ports })
}

/// The host of the console of `address`: that of `installation` with a local authority, whatever else is given, and one under
/// the own address without it (NET-4.1). An address of its own beside a root is no request of the list.
fn console_of(installation: &InstallationName, address: &Address) -> Result<String, Refusal> {
    let own = address.address.as_deref();
    let own = own
        .map(|own| ornis_certificates::Address::parse(own).ok_or(Refusal::Unknown))
        .transpose()?;
    match (&address.root, own) {
        (Some(_), Some(_)) => Err(Refusal::Unknown),
        (None, Some(own)) => own.name_of(Service::Console.owner()).ok_or(Refusal::Unknown),
        (_, None) => Ok(ServiceName::new(installation, Service::Console).host()),
    }
}

impl Updater {
    /// The record of the network; an empty one before the first address.
    pub(crate) fn address(&self) -> Result<AddressRecord, Refusal> {
        Ok(self.kept.address()?.unwrap_or_default())
    }

    /// Put `record` on the disk, or delete the file when nothing is left to record.
    fn record(&self, record: &AddressRecord) -> Result<(), Refusal> {
        if record.is_empty() {
            Ok(self.kept.remove_address()?)
        } else {
            Ok(self.kept.write_address(record)?)
        }
    }

    /// Operation 4. Every part is checked before the first change; asked again, it goes on where a failure
    /// or a cut stopped it. Without ports nor root, everything of an address is removed.
    pub(crate) fn prepare(&self, task: TaskIdentifier, address: &Address) -> Result<(), Refusal> {
        let installation = InstallationName::parse(&address.installation).map_err(|_| Refusal::Unknown)?;
        let root = match &address.root {
            Some(pem) => Some(
                Certificate::checked_root(pem, &installation, self.clock.now()).map_err(|_| Refusal::RootRefused)?,
            ),
            None => None,
        };
        // `ornis` may have been taken over: the root is the one that the issuing helper says it has.
        if let Some(root) = &root {
            let own = Certificate::from_pem(&self.issuer.root(task)?).map_err(|_| Refusal::RootRefused)?;
            if own.der() != root.der() {
                return Err(Refusal::RootRefused);
            }
        }
        let console = console_of(&installation, address)?;
        let asked = Asked {
            ranges: address.ranges.clone(),
            ports: address.ports.clone(),
            exposed: address.exposed,
        };
        let mut record = self.address()?;
        policy_of(&asked, &record)?;
        if root.is_none() && asked.ports.is_empty() {
            return self.clear_address(record);
        }
        // The one check that another program may fail, also before the first change.
        with_names(&self.network.hosts.read()?, &installation, &record.hosts)?;
        installation.as_str().clone_into(&mut record.installation);
        // The refusal of the firewall is there before anything listens (NET-5.9).
        self.put_rules(&mut record, &asked)?;
        self.put_trust(&mut record, root.as_ref())?;
        self.put_names(&mut record, &installation)?;
        Ok(self.rows.publish_console(Some(&console))?)
    }

    /// Whether something that a person wrote refuses the devices that the recorded address lets in. What cannot be
    /// read says nothing.
    pub(crate) fn others_refuse(&self) -> Option<bool> {
        let record = self.address().ok()?;
        let asked = record.asked();
        (!asked.ports.is_empty()).then_some(())?;
        let policy = policy_of(&asked, &record).ok()?;
        self.network.firewall.others_refuse(&policy).ok()?
    }

    /// Put the rules for `asked` in force, and those for the closed services of `record`.
    fn put_rules(&self, record: &mut AddressRecord, asked: &Asked) -> Result<(), Refusal> {
        let (policy, before) = (policy_of(asked, record)?, record.made());
        if policy.ports.is_empty() {
            self.network.firewall.remove(&before)?;
            record.set_rules(&Asked::default(), Vec::new());
            return self.record(record);
        }
        let plan = self.network.firewall.plan(&policy, &before)?;
        // Until it is applied, both what was there and what comes are known.
        let mut both = before.clone();
        both.extend(plan.iter().filter(|made| !before.contains(made)).cloned());
        record.set_rules(asked, both);
        self.record(record)?;
        self.network.firewall.apply(&policy, &plan, &before)?;
        record.set_rules(asked, plan);
        self.record(record)
    }

    /// Trust `root` alone (PRC-5.2): the one of before is forgotten first.
    fn put_trust(&self, record: &mut AddressRecord, root: Option<&Certificate>) -> Result<(), Refusal> {
        let trust = &self.network.trust;
        let root = root.map(|root| Root {
            der: root.der(),
            pem: root.pem(),
        });
        let fingerprint = root.map(|root| root.fingerprint().as_str().to_owned());
        let is_same = fingerprint == record.root;
        if is_same && (root.is_none() || record.trust.is_empty() || trust.is_trusted(&record.trust)?) {
            return Ok(());
        }
        trust.forget(&record.trust)?;
        (record.root, record.trust) = (None, Vec::new());
        self.record(record)?;
        let Some(root) = root else { return Ok(()) };
        let plan = trust.plan(root)?;
        (record.root, record.trust) = (fingerprint, plan);
        self.record(record)?;
        Ok(trust.trust(root, &record.trust)?)
    }

    /// Give this computer the names of `installation` (NET-2.10).
    fn put_names(&self, record: &mut AddressRecord, installation: &InstallationName) -> Result<(), Refusal> {
        let (text, lines) = (self.network.hosts.read()?, hosts_lines(installation));
        let wanted = with_names(&text, installation, &record.hosts)?;
        let before = std::mem::take(&mut record.hosts);
        if before != lines {
            // Those of before go first: the record names only the lines that may be there.
            let without = without_lines(&text, &before);
            if without != text {
                record.hosts.clone_from(&before);
                self.network.hosts.write(&without)?;
            }
            record.hosts.clone_from(&lines);
            self.record(record)?;
        }
        record.hosts = lines;
        if wanted != text {
            self.network.hosts.write(&wanted)?;
        }
        Ok(())
    }

    /// Remove everything of `record` but the closed services, which only their hold opens.
    fn clear_address(&self, mut record: AddressRecord) -> Result<(), Refusal> {
        self.rows.publish_console(None)?;
        self.put_trust(&mut record, None)?;
        if !record.hosts.is_empty() {
            let text = self.network.hosts.read()?;
            let without = without_lines(&text, &record.hosts);
            if without != text {
                self.network.hosts.write(&without)?;
            }
            record.hosts.clear();
            self.record(&record)?;
        }
        self.put_rules(&mut record, &Asked::default())
    }

    /// Remove everything that was done to the network, for an uninstallation (NET-5.1, ADM-8.1).
    pub(crate) fn clear_network(&self) -> Result<(), Refusal> {
        let mut record = self.address()?;
        record.closed.clear();
        self.clear_address(record)
    }

    /// Refuse every other computer on the port of the module `service`. One without a port has nothing to
    /// close.
    pub(crate) fn close(&self, service: &str) -> Result<(), Refusal> {
        let mut record = self.address()?;
        if Service::of_owner(service).is_some() && record.closed.insert(service.to_owned()) {
            let asked = record.asked();
            self.put_rules(&mut record, &asked)?;
        }
        Ok(())
    }

    /// Let the devices of the installation arrive again at the module `service`.
    pub(crate) fn open(&self, service: &str) -> Result<(), Refusal> {
        let mut record = self.address()?;
        if record.closed.remove(service) {
            let asked = record.asked();
            self.put_rules(&mut record, &asked)?;
        }
        Ok(())
    }

    /// Put the recorded rules in force again when something removed them: a start of the computer, which
    /// empties the tables of Linux, or another program.
    pub(crate) fn keep_rules(&self) -> Result<(), Refusal> {
        let mut record = self.address()?;
        if record.rules.is_empty() {
            return Ok(());
        }
        let (asked, made) = (record.asked(), record.made());
        if self.network.firewall.is_in_force(&policy_of(&asked, &record)?, &made)? {
            return Ok(());
        }
        self.put_rules(&mut record, &asked)
    }
}
