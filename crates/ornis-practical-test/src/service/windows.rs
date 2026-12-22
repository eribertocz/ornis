//! The candidate as a service of the Service Control Manager (PRT-2.7, PRT-2.8, PRT-2.10): a copy
//! of this program hosts it under the virtual account of the service, with its settings as the
//! environment of the service, and only that account reads its files.

use super::{ServiceManager, ServiceSpec};
use crate::candidate::CandidateName;
use crate::firewall::{CANDIDATE_PORT, Firewall, Netsh};
use crate::layout::{CREDENTIAL_FILES, Layout};
use ornis_windows::{Access, Grant, install_service, protect, remove_service, set_service_environment, start_service};
use std::io;
use std::time::Duration;

/// The longest wait for the service to stop (M7).
pub const STOP_WAIT: Duration = Duration::from_secs(10);

/// The virtual account of the service of `candidate`.
pub fn account(candidate: CandidateName) -> String {
    format!(r"NT SERVICE\{}", candidate.service_name())
}

/// The settings as the `Environment` value of the service, each `NAME=value`.
pub fn environment(spec: &ServiceSpec) -> Vec<String> {
    spec.settings
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect()
}

/// The permissions of PRT-2.8 once the account of the service exists.
fn grant_files(spec: &ServiceSpec) -> io::Result<()> {
    let account = account(spec.candidate);
    let layout = &spec.layout;
    let read = [Grant {
        account: &account,
        access: Access::Read,
    }];
    let write = [Grant {
        account: &account,
        access: Access::ReadWrite,
    }];
    std::fs::create_dir_all(layout.windows_state())?;
    protect(layout.data(), &[])?;
    protect(&layout.candidate_folder(), &write)?;
    protect(&layout.windows_state(), &write)?;
    protect(&layout.credentials(), &read)?;
    for credential in CREDENTIAL_FILES {
        protect(&layout.credentials().join(credential), &read)?;
    }
    protect(&spec.program, &read)?;
    protect(&layout.host_copy(), &read)
}

/// The services of Windows.
#[derive(Clone, Copy, Debug, Default)]
pub struct WindowsServices;

impl ServiceManager for WindowsServices {
    fn start(&self, spec: &ServiceSpec) -> io::Result<()> {
        let name = spec.candidate.service_name();
        self.stop(spec.candidate, &spec.layout)?;
        std::fs::copy(std::env::current_exe()?, spec.layout.host_copy())?;
        install_service(&name, &spec.layout.host_copy(), &["host", spec.candidate.as_str()])?;
        set_service_environment(&name, &environment(spec))?;
        grant_files(spec)?;
        if !Netsh.open(&name, CANDIDATE_PORT, &spec.program) {
            return Err(io::Error::other("firewall"));
        }
        let program = spec.program.display().to_string();
        start_service(&name, &[program.as_str()])
    }

    fn stop(&self, candidate: CandidateName, layout: &Layout) -> io::Result<()> {
        let name = candidate.service_name();
        remove_service(&name, STOP_WAIT)?;
        Netsh.close(&name);
        match std::fs::remove_file(layout.host_copy()) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }
}
