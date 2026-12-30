//! The steps of the opening. A check that fails, a fault or a cut undoes it: only this computer reaches it, as before, and no port
//! is open.

use super::openings::{FAILED, OpeningDoors, failed};
use crate::backup::{Paused, Plan};
use crate::network::issuing_call::{self, Ask};
use crate::updater_call::{Action, ask_for};
use ornis_catalog::{ErrorKey, ErrorMessage};
use ornis_configuration::Devices;
use ornis_findings::Code;
use ornis_module::Owner;
use ornis_notices::{Board, Cause};
use ornis_random::TaskIdentifier;
use ornis_services::Phase;
use ornis_task::{Context, Failure, ServiceName, Step};
use std::sync::Arc;

/// The name of the bundled provider where its service is held.
const PROVIDER: &str = Owner::Provider.as_str();

/// What the steps of one opening share.
pub(super) struct Opening {
    pub doors: OpeningDoors,
    /// The services of the modules, in the order in which they start.
    pub services: Vec<Paused>,
    /// Those that ran before, the bundled provider too when it did.
    pub ran: Vec<String>,
    /// Whether the file of the configuration said which devices use it.
    pub was_written: bool,
}

impl Opening {
    /// The names by which its services are held.
    fn held(&self) -> Vec<ServiceName> {
        let modules = self.services.iter().map(|service| service.module.as_str());
        modules.chain([PROVIDER]).filter_map(ServiceName::new).collect()
    }

    /// Let the firewall and the names of this computer be those of its address, for other devices when `is_for_others`; whether
    /// a rule that a person wrote refuses them.
    fn prepare(&self, task: TaskIdentifier, is_for_others: bool) -> Result<bool, Failure> {
        let address = self.doors.address(is_for_others)?;
        let root = if address.has_domain {
            None
        } else {
            // The authority that is there already: nothing of it changes (NET-1.6).
            let installation = address.installation.as_str().to_owned();
            let made = issuing_call::ask(self.doors.issuing.as_ref(), task, &Ask::Create { installation });
            Some(made.map_err(failed)?.ok_or(FAILED)?.root)
        };
        let updater = self.doors.backups.office.updater.as_ref();
        let answer = ask_for(updater, task, &address.preparation(root.as_deref())).map_err(failed)?;
        Ok(answer.refused_by_others == Some(true))
    }

    /// Open the firewall while nothing listens yet for other devices.
    fn open(&self, task: TaskIdentifier) -> Result<(), Failure> {
        if self.prepare(task, true)? {
            let refused = ErrorMessage::new(ErrorKey::DEVICES_REFUSED, Some(Code::FirewallRefuses.as_str()));
            return Err(Failure::Error(refused));
        }
        Ok(())
    }

    /// Close it again, and let every service that ran wait to start, also one that the hold alone kept from it.
    fn close(&self, task: TaskIdentifier) -> Result<(), Failure> {
        self.doors
            .backups
            .kept
            .change(|kept| kept.paused.clone_from(&self.ran))?;
        self.prepare(task, false).map(drop)
    }

    /// Stop every module, the last that starts first, and then the provider that signs in to them.
    fn stop(&self, task: TaskIdentifier) -> Result<(), Failure> {
        let backups = &self.doors.backups;
        if self.ran.iter().any(|name| name == PROVIDER) {
            backups.kept.change(|kept| {
                if !kept.paused.iter().any(|name| name == PROVIDER) {
                    // It starts before the modules (PRC-2.4).
                    kept.paused.insert(0, PROVIDER.to_owned());
                }
            })?;
        }
        backups.pause(task, &self.services)?;
        let (manager, provider) = (&backups.office.services.manager, Owner::Provider.service());
        // One that is off is not installed.
        if !manager.has_ended(&provider).unwrap_or(true) {
            backups.office.act(task, &provider, Action::Stop).map_err(failed)?;
        }
        Ok(())
    }

    fn listen(&self, is_for_others: bool) -> Result<(), Failure> {
        let address = self.doors.address(is_for_others)?;
        let devices = if is_for_others {
            Some(Devices::OtherDevices)
        } else {
            self.was_written.then_some(Devices::ThisComputer)
        };
        self.doors.listen(&address, devices)
    }

    /// Expect the first device, or not any more: the notice stays until one arrives (INS-5.5).
    fn expect_a_device(&self, is_expected: bool) -> Result<(), Failure> {
        let state = self.doors.backups.kept.state();
        let mut board = Board::read(state).map_err(failed)?;
        if is_expected {
            board.found(Cause::NoDevice, self.doors.backups.clock.now());
        } else {
            board.solved(&Cause::NoDevice);
        }
        board.keep(state).map_err(failed)
    }
}

/// The names of the services that run now, the bundled provider first.
pub(super) fn running(doors: &OpeningDoors, services: &[Paused]) -> Vec<String> {
    let manager = &doors.backups.office.services.manager;
    let provider = manager.status(&Owner::Provider.service());
    let provider = provider
        .is_ok_and(|status| status.phase != Phase::Stopped)
        .then(|| PROVIDER.to_owned());
    provider.into_iter().chain(doors.backups.running(services)).collect()
}

/// The services of the installed row, in the order in which they start.
pub(super) fn services_of(doors: &OpeningDoors) -> Option<Vec<Paused>> {
    Some(Plan::services_of(&(doors.backups.installation)()?))
}

/// What a step does, or undoes.
type Act = fn(&Opening, TaskIdentifier) -> Result<(), Failure>;

/// One step.
struct Named {
    identifier: &'static str,
    opening: Arc<Opening>,
    /// Whether it needs the services stopped. The first step does not: what a cut leaves stopped by the hold alone starts again
    /// when that step is undone.
    holds: bool,
    apply: Act,
    undo: Act,
}

impl Step for Named {
    fn identifier(&self) -> &'static str {
        self.identifier
    }

    fn services(&self) -> Vec<ServiceName> {
        if self.holds { self.opening.held() } else { Vec::new() }
    }

    /// What INS-5.2 asks of an address for other devices, before anything changes.
    fn check(&self, _: &Context<'_>) -> Vec<Failure> {
        if self.holds {
            return Vec::new();
        }
        self.opening.doors.unmet().unwrap_or_else(|failure| vec![failure])
    }

    fn apply(&self, context: &Context<'_>) -> Result<(), Failure> {
        (self.apply)(&self.opening, context.task())
    }

    /// Each part proves by itself what it did before it says that it is done.
    fn verify(&self, _: &Context<'_>) -> Result<(), Failure> {
        Ok(())
    }

    fn undo(&self, context: &Context<'_>) -> Result<(), Failure> {
        (self.undo)(&self.opening, context.task())
    }
}

/// The steps of `opening`, in their order.
pub(super) fn steps_of(opening: Opening) -> Vec<Box<dyn Step>> {
    let opening = Arc::new(opening);
    let step = |identifier, holds, apply: Act, undo: Act| {
        let opening = opening.clone();
        Box::new(Named {
            identifier,
            opening,
            holds,
            apply,
            undo,
        }) as Box<dyn Step>
    };
    vec![
        step("open-firewall", false, Opening::open, Opening::close),
        step("stop", true, Opening::stop, |_, _| Ok(())),
        step(
            "listen",
            true,
            |opening, _| opening.listen(true),
            |opening, _| opening.listen(false),
        ),
        step(
            "expect-device",
            true,
            |opening, _| opening.expect_a_device(true),
            |opening, _| opening.expect_a_device(false),
        ),
    ]
}
