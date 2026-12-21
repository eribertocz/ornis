//! The candidate as a transient systemd unit (PRT-2.7): `DynamicUser=yes`, its own
//! `StateDirectory`, `CAP_NET_BIND_SERVICE`, the settings of PRC-5.4, its program bound read-only
//! and its credentials through `LoadCredential=`.

use super::{ServiceManager, ServiceSpec};
use crate::candidate::CandidateName;
use crate::layout::{CREDENTIAL_FILES, Layout};
use std::io;
use std::process::{Command, Stdio};

/// The properties of the unit of `spec`, each `NAME=value`.
pub fn unit_properties(spec: &ServiceSpec) -> Vec<String> {
    let unit = spec.candidate.service_name();
    let files = spec.layout.files();
    let mut properties = vec![
        "DynamicUser=yes".to_owned(),
        format!("StateDirectory={unit}"),
        "AmbientCapabilities=CAP_NET_BIND_SERVICE".to_owned(),
        "NoNewPrivileges=yes".to_owned(),
        "ProtectSystem=strict".to_owned(),
        "ProtectHome=yes".to_owned(),
        "PrivateTmp=yes".to_owned(),
        format!(
            "BindReadOnlyPaths={}:{}",
            spec.program.display(),
            run_path(spec.candidate, &spec.program_name)
        ),
    ];
    for credential in CREDENTIAL_FILES {
        properties.push(format!(
            "LoadCredential={credential}:{}",
            files.join(credential).display()
        ));
    }
    properties
}

/// The path the unit runs its program from: `/run/ornis-practical-test-<candidate>/<program>`.
pub fn run_path(candidate: CandidateName, program: &str) -> String {
    format!("/run/{}/{program}", candidate.service_name())
}

/// The arguments of `systemd-run` that start the unit of `spec`.
pub fn systemd_run_arguments(spec: &ServiceSpec) -> Vec<String> {
    let mut arguments = vec![
        format!("--unit={}", spec.candidate.service_name()),
        "--quiet".to_owned(),
        "--collect".to_owned(),
    ];
    for property in unit_properties(spec) {
        arguments.push(format!("--property={property}"));
    }
    for (name, value) in &spec.settings {
        arguments.push(format!("--setenv={name}={value}"));
    }
    arguments.push(run_path(spec.candidate, &spec.program_name));
    arguments
}

/// Run a command whose output only its exit status tells.
fn run_quietly(program: &str, arguments: &[String]) -> io::Result<bool> {
    let status = Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    Ok(status.success())
}

/// systemd, the service manager of Linux.
#[derive(Clone, Copy, Debug, Default)]
pub struct Systemd;

/// The folder of the path the unit runs its program from: `/run/ornis-practical-test-<candidate>`.
pub fn run_folder(candidate: CandidateName) -> String {
    format!("/run/{}", candidate.service_name())
}

/// An empty, executable stand-in at the path the unit runs its program from. `systemd-run` looks
/// for the program on the computer before it starts the unit; inside the unit the bind of
/// `BindReadOnlyPaths=` covers the stand-in with the candidate's program.
fn place_stand_in(spec: &ServiceSpec) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let folder = run_folder(spec.candidate);
    std::fs::create_dir_all(&folder)?;
    let path = run_path(spec.candidate, &spec.program_name);
    std::fs::write(&path, b"")?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(crate::permissions::PROGRAM_MODE))
}

impl ServiceManager for Systemd {
    fn start(&self, spec: &ServiceSpec) -> io::Result<()> {
        self.stop(spec.candidate, &spec.layout)?;
        place_stand_in(spec)?;
        if run_quietly("systemd-run", &systemd_run_arguments(spec))? {
            Ok(())
        } else {
            Err(io::Error::other("systemd-run"))
        }
    }

    fn stop(&self, candidate: CandidateName, _layout: &Layout) -> io::Result<()> {
        let unit = format!("{}.service", candidate.service_name());
        let _stopped = run_quietly("systemctl", &["stop".to_owned(), unit.clone()])?;
        let _reset = run_quietly("systemctl", &["reset-failed".to_owned(), unit])?;
        match std::fs::remove_dir_all(run_folder(candidate)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }
}
