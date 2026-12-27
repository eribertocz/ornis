//! The doors in memory, for tests, which fail or lose their power at a chosen call (ARC-4.4).

use crate::error::SystemError;
use crate::manager::{Phase, ServiceManager, Status};
use ornis_module::{Hosted, Role, Service, ServiceName};
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// What happens at the chosen call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemFault {
    /// This call alone fails, and changes nothing.
    Fail,
    /// This call alone says that it failed, and has done what it does all the same.
    FailAfter,
    /// The power is cut before this call does anything.
    CutBefore,
    /// The power is cut once this call has done what it does.
    CutAfter,
}

#[derive(Debug, Default)]
struct Supply {
    calls: usize,
    fault: Option<(usize, SystemFault)>,
    off: bool,
}

/// The power of a simulated computer, which all its doors share. Its copies are the same.
#[derive(Clone, Debug, Default)]
pub struct Power(Arc<Mutex<Supply>>);

impl Power {
    fn supply(&self) -> MutexGuard<'_, Supply> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Make `fault` happen at the call number `call` from now, the next one being 0.
    pub fn fault_at(&self, call: usize, fault: SystemFault) {
        let mut supply = self.supply();
        supply.fault = Some((supply.calls + call, fault));
    }

    /// The calls that changed something, or tried to, so far.
    pub fn calls(&self) -> usize {
        self.supply().calls
    }

    /// Whether the power was cut.
    pub fn is_off(&self) -> bool {
        self.supply().off
    }

    /// Start the computer again.
    pub fn start_again(&self) {
        let mut supply = self.supply();
        supply.off = false;
        supply.fault = None;
    }

    /// Do one call that changes something, for a door of the same computer.
    pub fn change<T>(&self, change: impl FnOnce() -> Result<T, SystemError>) -> Result<T, SystemError> {
        const FAILED: SystemError = SystemError::Failed(ErrorKind::Other, None);
        let fault = {
            let mut supply = self.supply();
            if supply.off {
                return Err(FAILED);
            }
            let call = supply.calls;
            supply.calls += 1;
            let fault = supply.fault.filter(|(at, _)| *at == call).map(|(_, fault)| fault);
            supply.off = matches!(fault, Some(SystemFault::CutBefore | SystemFault::CutAfter));
            fault
        };
        match fault {
            None => change(),
            Some(SystemFault::Fail | SystemFault::CutBefore) => Err(FAILED),
            Some(SystemFault::CutAfter | SystemFault::FailAfter) => change().and(Err(FAILED)),
        }
    }
}

#[derive(Clone, Debug)]
struct Installed {
    service: Service,
    status: Status,
    is_retired: bool,
}

/// A service manager in memory. Its copies are the same.
#[derive(Clone, Debug, Default)]
pub struct SimulatedServices {
    power: Power,
    services: Arc<Mutex<BTreeMap<ServiceName, Installed>>>,
    folders: Arc<Mutex<BTreeMap<String, PathBuf>>>,
    used: Arc<Mutex<BTreeMap<ServiceName, u64>>>,
    people: Arc<Mutex<Vec<ServiceName>>>,
    settled: Arc<AtomicBool>,
    failing: Arc<Mutex<Vec<ServiceName>>>,
    again: Arc<Mutex<Vec<ServiceName>>>,
    ran: Arc<Mutex<Vec<ServiceName>>>,
    reloaded: Arc<Mutex<Vec<ServiceName>>>,
}

const STOPPED: Status = Status {
    phase: Phase::Stopped,
    exit: None,
};

impl SimulatedServices {
    /// A manager without services, in the computer of `power`.
    pub fn new(power: Power) -> Self {
        Self {
            power,
            ..Self::default()
        }
    }

    fn services(&self) -> MutexGuard<'_, BTreeMap<ServiceName, Installed>> {
        self.services.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The services that it has.
    pub fn installed(&self) -> Vec<Service> {
        let services = self.services();
        services.values().map(|installed| installed.service.clone()).collect()
    }

    /// The folders where `ornis` may write besides its own, by their usage.
    pub fn allowed(&self) -> BTreeMap<String, PathBuf> {
        self.folders.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Let a person have an account called `name`.
    pub fn take(&self, name: ServiceName) {
        let mut people = self.people.lock().unwrap_or_else(PoisonError::into_inner);
        people.push(name);
    }

    /// Let the manager be about to start the services `names`, and no other, again after their failure.
    pub fn starts_again(&self, names: &[ServiceName]) {
        *self.again.lock().unwrap_or_else(PoisonError::into_inner) = names.to_vec();
    }

    /// Whether the updater has settled since the computer started.
    pub fn is_settled(&self) -> bool {
        self.settled.load(Ordering::SeqCst)
    }

    /// Whether the end of the service `name` was prepared: from there on the manager ends it alone.
    pub fn is_retired(&self, name: &ServiceName) -> bool {
        self.services().get(name).is_some_and(|installed| installed.is_retired)
    }

    /// Let the service `name` use so many bytes of memory.
    pub fn uses(&self, name: &ServiceName, bytes: u64) {
        let mut used = self.used.lock().unwrap_or_else(PoisonError::into_inner);
        used.insert(name.clone(), bytes);
    }

    /// Let the service `name` be in this state.
    pub fn becomes(&self, name: &ServiceName, status: Status) {
        if let Some(installed) = self.services().get_mut(name) {
            installed.status = status;
        }
    }

    /// Let the service `name` end with a failure each time that it starts, or not any more.
    pub fn fail(&self, name: &ServiceName, fails: bool) {
        let mut failing = self.failing.lock().unwrap_or_else(PoisonError::into_inner);
        failing.retain(|known| known != name);
        if fails {
            failing.push(name.clone());
        }
    }

    fn fails(&self, name: &ServiceName) -> bool {
        let failing = self.failing.lock().unwrap_or_else(PoisonError::into_inner);
        failing.contains(name)
    }

    /// The commands that ran to their end since the last call, in order.
    pub fn ran(&self) -> Vec<ServiceName> {
        std::mem::take(&mut self.ran.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// The services that were told to read their certificate again since the last call, in order.
    pub fn reloaded(&self) -> Vec<ServiceName> {
        std::mem::take(&mut self.reloaded.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Start the computer again: nothing runs but what starts with it.
    pub fn start_again(&self) {
        self.settled.store(false, Ordering::SeqCst);
        for installed in self.services().values_mut() {
            installed.status = STOPPED;
            if installed.service.role != Role::Command {
                installed.status.phase = Phase::Running;
            }
        }
    }

    fn set(&self, name: &ServiceName, phase: Phase) -> Result<(), SystemError> {
        self.power.change(|| {
            let mut services = self.services();
            let installed = services.get_mut(name).ok_or(SystemError::Unknown)?;
            installed.status = Status { phase, exit: None };
            Ok(())
        })
    }
}

impl ServiceManager for SimulatedServices {
    fn check(&self, services: &[Service]) -> Result<(), SystemError> {
        let people = self.people.lock().unwrap_or_else(PoisonError::into_inner);
        let of_a_person = services.iter().find(|service| people.contains(&service.name));
        of_a_person.map_or(Ok(()), |service| Err(SystemError::Account(service.name.to_string())))
    }

    fn retire(&self, services: &[Service], _programs: &Path) -> Result<(), SystemError> {
        for service in services {
            self.power.change(|| {
                self.services()
                    .entry(service.name.clone())
                    .and_modify(|own| own.is_retired = true);
                Ok(())
            })?;
        }
        Ok(())
    }

    fn say_settled(&self, is_settled: bool) -> Result<(), SystemError> {
        self.power.change(|| {
            self.settled.store(is_settled, Ordering::SeqCst);
            Ok(())
        })
    }

    fn install(&self, services: &[Service]) -> Result<(), SystemError> {
        for service in services {
            self.power.change(|| {
                let installed = Installed {
                    service: service.clone(),
                    status: STOPPED,
                    is_retired: false,
                };
                self.services().insert(service.name.clone(), installed);
                Ok(())
            })?;
        }
        Ok(())
    }

    fn remove(&self, services: &[Service]) -> Result<(), SystemError> {
        // Never the account of a person, whatever its name.
        self.check(services)?;
        for service in services {
            self.power.change(|| {
                self.services().remove(&service.name);
                Ok(())
            })?;
        }
        Ok(())
    }

    fn start(&self, name: &ServiceName) -> Result<(), SystemError> {
        let services = self.services();
        let is_command = services
            .get(name)
            .is_some_and(|known| known.service.role == Role::Command);
        drop(services);
        if is_command {
            // It has ended when somebody asks what it does.
            return match self.run(name) {
                Err(SystemError::Tool(_)) => self.set(name, Phase::Failed),
                ran => ran,
            };
        }
        let fails = self.fails(name);
        self.set(name, if fails { Phase::Failed } else { Phase::Running })
    }

    fn run(&self, name: &ServiceName) -> Result<(), SystemError> {
        self.set(name, Phase::Stopped)?;
        if self.fails(name) {
            return Err(SystemError::Tool("command"));
        }
        let mut ran = self.ran.lock().unwrap_or_else(PoisonError::into_inner);
        ran.push(name.clone());
        Ok(())
    }

    fn is_ready(&self, service: &Hosted) -> bool {
        self.status(&service.service)
            .is_ok_and(|status| status.phase == Phase::Running)
    }

    fn reload(&self, name: &ServiceName) -> Result<(), SystemError> {
        if self.status(name)?.phase != Phase::Running {
            return Err(SystemError::Tool("systemctl"));
        }
        self.power.change(|| {
            let mut reloaded = self.reloaded.lock().unwrap_or_else(PoisonError::into_inner);
            reloaded.push(name.clone());
            Ok(())
        })
    }

    fn stop(&self, name: &ServiceName) -> Result<(), SystemError> {
        self.set(name, Phase::Stopped)
    }

    fn has_ended(&self, name: &ServiceName) -> Result<bool, SystemError> {
        let again = self.again.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(match self.status(name)?.phase {
            Phase::Stopped => true,
            Phase::Failed => !again.contains(name),
            Phase::Starting | Phase::Running => false,
        })
    }

    fn status(&self, name: &ServiceName) -> Result<Status, SystemError> {
        let services = self.services();
        services
            .get(name)
            .map(|installed| installed.status)
            .ok_or(SystemError::Unknown)
    }

    fn memory(&self, service: &Hosted) -> Option<u64> {
        let used = self.used.lock().unwrap_or_else(PoisonError::into_inner);
        used.get(&service.service).copied()
    }

    fn allow_folder(&self, usage: &str, folder: &Path) -> Result<(), SystemError> {
        self.power.change(|| {
            let mut folders = self.folders.lock().unwrap_or_else(PoisonError::into_inner);
            folders.insert(usage.to_owned(), folder.to_owned());
            Ok(())
        })
    }
}
