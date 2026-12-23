//! The doors in memory, for tests, which fail or lose their power at a chosen call (ARC-4.4).

use crate::error::SystemError;
use crate::manager::{Phase, ServiceManager, Status};
use ornis_module::{Hosted, Role, Service, ServiceName};
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// What happens at the chosen call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemFault {
    /// This call alone fails, and changes nothing.
    Fail,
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
        const FAILED: SystemError = SystemError::Failed(ErrorKind::Other);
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
            Some(SystemFault::CutAfter) => change().and(Err(FAILED)),
        }
    }
}

#[derive(Clone, Debug)]
struct Installed {
    service: Service,
    status: Status,
}

/// A service manager in memory. Its copies are the same.
#[derive(Clone, Debug, Default)]
pub struct SimulatedServices {
    power: Power,
    services: Arc<Mutex<BTreeMap<ServiceName, Installed>>>,
    folders: Arc<Mutex<BTreeMap<String, PathBuf>>>,
    used: Arc<Mutex<BTreeMap<ServiceName, u64>>>,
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

    /// Start the computer again: nothing runs but what starts with it.
    pub fn start_again(&self) {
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
    fn install(&self, services: &[Service]) -> Result<(), SystemError> {
        for service in services {
            self.power.change(|| {
                let installed = Installed {
                    service: service.clone(),
                    status: STOPPED,
                };
                self.services().insert(service.name.clone(), installed);
                Ok(())
            })?;
        }
        Ok(())
    }

    fn remove(&self, services: &[Service]) -> Result<(), SystemError> {
        for service in services {
            self.power.change(|| {
                self.services().remove(&service.name);
                Ok(())
            })?;
        }
        Ok(())
    }

    fn start(&self, name: &ServiceName) -> Result<(), SystemError> {
        self.set(name, Phase::Running)
    }

    fn stop(&self, name: &ServiceName) -> Result<(), SystemError> {
        self.set(name, Phase::Stopped)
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
