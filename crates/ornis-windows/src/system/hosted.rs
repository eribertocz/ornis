//! A program that is a service (PRC-2.1): its start arguments, the stop request, and what it reports
//! to the Service Control Manager.

use super::configured::failed;
use std::ffi::OsString;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use windows_service::service::{
    ServiceControl, ServiceControlAccept, ServiceExitCode, ServiceState, ServiceStatus, ServiceType,
};
use windows_service::service_control_handler::{self, ServiceControlHandlerResult, ServiceStatusHandle};
use windows_service::{define_windows_service, service_dispatcher};

/// The error of the system for a service that nobody started since the computer did.
pub const NEVER_STARTED: u32 = 1077;
/// How long the manager waits for the next sign of a service that starts or stops.
const NEXT_SIGN: Duration = Duration::from_secs(60);

/// What the service does: it ends with the exit code of its program.
type Body = fn(&Running) -> u32;

/// The body of the one service of this process. The system calls `entry` with no argument for it, so
/// it is kept here, set once before that.
static BODY: OnceLock<Body> = OnceLock::new();

define_windows_service!(entry, main);

/// The running service.
pub struct Running {
    status: ServiceStatusHandle,
    stop: Arc<AtomicBool>,
    signs: AtomicU32,
    arguments: Vec<String>,
}

/// Run this process as the service `name`: `body` does its work, and its end is that of the service.
pub fn run_service(name: &str, body: Body) -> io::Result<()> {
    if BODY.set(body).is_err() {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    service_dispatcher::start(name, entry).map_err(failed)
}

fn main(arguments: Vec<OsString>) {
    let Some(body) = BODY.get() else {
        return;
    };
    let name = arguments.first().cloned().unwrap_or_default();
    let stop = Arc::new(AtomicBool::new(false));
    let asked = stop.clone();
    let registered = service_control_handler::register(name, move |control| match control {
        ServiceControl::Stop | ServiceControl::Preshutdown => {
            asked.store(true, Ordering::SeqCst);
            ServiceControlHandlerResult::NoError
        }
        ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
        _ => ServiceControlHandlerResult::NotImplemented,
    });
    let Ok(status) = registered else {
        return;
    };
    let arguments = arguments
        .iter()
        .skip(1)
        .filter_map(|text| text.to_str().map(str::to_owned));
    let running = Running {
        status,
        stop,
        signs: AtomicU32::new(0),
        arguments: arguments.collect(),
    };
    running.is_starting();
    let code = body(&running);
    // The manager starts again one that ends with a failure, and not one that it asked to stop.
    let ended = if code == 0 || running.must_stop() {
        ServiceExitCode::Win32(0)
    } else {
        ServiceExitCode::ServiceSpecific(code)
    };
    running.report(ServiceState::Stopped, ended);
}

impl Running {
    /// The arguments with which the service was started, without its name.
    pub fn arguments(&self) -> &[String] {
        &self.arguments
    }

    /// Whether the manager, or the end of the computer, asked it to stop.
    pub fn must_stop(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }

    /// Say that it is still starting. Said now and then, the manager waits for as long as it takes.
    pub fn is_starting(&self) {
        self.report(ServiceState::StartPending, ServiceExitCode::Win32(0));
    }

    /// Say that it runs.
    pub fn is_running(&self) {
        self.report(ServiceState::Running, ServiceExitCode::Win32(0));
    }

    /// Say that it is stopping. Said now and then, the manager waits for as long as it takes.
    pub fn is_stopping(&self) {
        self.report(ServiceState::StopPending, ServiceExitCode::Win32(0));
    }

    fn report(&self, state: ServiceState, exit_code: ServiceExitCode) {
        let is_pending = matches!(state, ServiceState::StartPending | ServiceState::StopPending);
        let takes_requests = matches!(state, ServiceState::StartPending | ServiceState::Running);
        let _the_manager_is_gone = self.status.set_service_status(ServiceStatus {
            service_type: ServiceType::OWN_PROCESS,
            current_state: state,
            controls_accepted: if takes_requests {
                ServiceControlAccept::STOP | ServiceControlAccept::PRESHUTDOWN
            } else {
                ServiceControlAccept::empty()
            },
            exit_code,
            checkpoint: if is_pending {
                self.signs.fetch_add(1, Ordering::SeqCst) + 1
            } else {
                0
            },
            wait_hint: if is_pending { NEXT_SIGN } else { Duration::ZERO },
            process_id: None,
        });
    }
}
