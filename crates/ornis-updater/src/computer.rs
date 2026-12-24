//! The parts of this computer.

use ornis_module::Layout;
use ornis_release_files::Platform;
use ornis_sigstore::{Program, Request, Sha256, SignerPolicy, Verdict, Verifier};
use std::path::{Path, PathBuf};

/// The SHA-256 of the `ornis-sigstore` built with this program (TEC-5.4).
const BUILT_SIGSTORE_SHA256: Option<&str> = option_env!("ORNIS_SIGSTORE_SHA256");

/// The platform of this program, or `None` when it has no office door (INS-1.7).
pub fn platform_here() -> Option<Platform> {
    let name = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "linux-x86-64",
        ("linux", "aarch64") => "linux-arm64",
        ("windows", "x86_64") => "windows-x86-64",
        _ => return None,
    };
    Platform::parse(name)
}

/// The folders of this computer.
pub fn layout_here() -> std::io::Result<Layout> {
    #[cfg(windows)]
    return Ok(Layout::windows(
        &ornis_windows::programs_folder()?,
        &ornis_windows::data_folder()?,
    ));
    #[cfg(unix)]
    Ok(Layout::linux(Path::new("/")))
}

/// Verifies nothing: the program was built without the digest of its verifier.
struct Unavailable;

impl Verifier for Unavailable {
    fn verify(&self, _: &Request, _: &SignerPolicy) -> Verdict {
        Verdict::Incomplete
    }
}

/// The verifier and the trust material beside this program (TEC-5.4, DLV-14.10).
pub fn verifier_here() -> (Box<dyn Verifier>, PathBuf) {
    let program = std::env::current_exe().ok();
    let folder = program
        .as_deref()
        .and_then(Path::parent)
        .unwrap_or(Path::new(""))
        .to_owned();
    let name = format!("ornis-sigstore{}", std::env::consts::EXE_SUFFIX);
    let trust = folder.join("trust");
    match BUILT_SIGSTORE_SHA256.and_then(Sha256::from_hex) {
        Some(expected) => (Box::new(Program::new(folder.join(name), expected)), trust),
        None => (Box::new(Unavailable), trust),
    }
}
