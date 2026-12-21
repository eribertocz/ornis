//! Step 4, the candidate as an unprivileged service (PRT-2.7): a transient systemd unit on Linux,
//! a service of the Service Control Manager on Windows.

#[cfg(not(windows))]
pub mod linux;
#[cfg(windows)]
pub mod windows;

use crate::candidate::CandidateName;
use crate::layout::Layout;
use std::collections::BTreeMap;
use std::io;
use std::path::PathBuf;

/// What the service of a candidate runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceSpec {
    /// The candidate.
    pub candidate: CandidateName,
    /// Its downloaded program in `<files>`.
    pub program: PathBuf,
    /// The file name of the program, the `<program>` of PRT-2.7.
    pub program_name: String,
    /// Its settings, every placeholder filled (PRT-3.2).
    pub settings: BTreeMap<String, String>,
    /// The folders of its data.
    pub layout: Layout,
}

/// The service manager of the system.
pub trait ServiceManager {
    /// Start the service of `spec`, in place of any left from an earlier run.
    fn start(&self, spec: &ServiceSpec) -> io::Result<()>;

    /// End and remove the service of `candidate`; a service that does not run is already ended.
    fn stop(&self, candidate: CandidateName, layout: &Layout) -> io::Result<()>;
}

/// The value of `{state}` for `candidate` (PRT-2.7).
pub fn state_folder(candidate: CandidateName, layout: &Layout) -> String {
    #[cfg(windows)]
    {
        let _candidate = candidate;
        layout.windows_state().display().to_string()
    }
    #[cfg(not(windows))]
    {
        let _layout = layout;
        crate::layout::linux_state(candidate)
    }
}

/// The value of `{credentials}` for `candidate` (PRT-2.7).
pub fn credentials_folder(candidate: CandidateName, layout: &Layout) -> String {
    #[cfg(windows)]
    {
        let _candidate = candidate;
        layout.credentials().display().to_string()
    }
    #[cfg(not(windows))]
    {
        let _layout = layout;
        crate::layout::linux_credentials(&candidate.service_name())
    }
}

/// The service manager of this system.
pub fn system_service_manager() -> Box<dyn ServiceManager> {
    #[cfg(windows)]
    {
        Box::new(windows::WindowsServices)
    }
    #[cfg(not(windows))]
    {
        Box::new(linux::Systemd)
    }
}
