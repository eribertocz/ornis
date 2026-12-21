//! The record of a running `start` in `<data>`, so that `stop` ends it (PRT-2.4): its process and
//! its candidate.

use crate::candidate::CandidateName;
use crate::permissions::replace_secret;
use std::path::Path;
use std::time::Duration;

/// A running `start`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Running {
    /// Its process.
    pub process: u32,
    /// Its candidate.
    pub candidate: CandidateName,
}

impl Running {
    /// The text of the record: the process and the candidate on one line.
    pub fn text(&self) -> String {
        format!("{} {}\n", self.process, self.candidate)
    }

    /// The record written in `text`.
    pub fn parse(text: &str) -> Option<Self> {
        let mut words = text.split_whitespace();
        let process = words.next()?.parse().ok()?;
        let candidate = CandidateName::parse(words.next()?)?;
        Some(Self { process, candidate })
    }

    /// Write the record to `path`.
    pub fn write(&self, path: &Path) -> std::io::Result<()> {
        replace_secret(path, self.text().as_bytes())
    }

    /// The record kept at `path`, if any.
    pub fn read(path: &Path) -> Option<Self> {
        std::fs::read_to_string(path).ok().and_then(|text| Self::parse(&text))
    }
}

/// The longest wait for a `start` to end once asked.
pub const END_WAIT: Duration = Duration::from_secs(15);

/// Whether the process `process` is a run of this program.
#[cfg(target_os = "linux")]
fn is_this_program(process: u32) -> bool {
    std::fs::read(format!("/proc/{process}/cmdline"))
        .is_ok_and(|line| line.windows(20).any(|window| window == b"ornis-practical-test"))
}

/// Ask the `start` of `process` to end, and wait for it (PRT-2.4): on Linux with `SIGTERM`,
/// which it answers as an interrupt; elsewhere the process is ended and `stop` ends the rest.
pub fn end_start(process: u32) {
    #[cfg(target_os = "linux")]
    {
        if !is_this_program(process) {
            return;
        }
        let _asked = std::process::Command::new("kill")
            .args(["-TERM", &process.to_string()])
            .status();
        let started = std::time::Instant::now();
        while is_this_program(process) && started.elapsed() < END_WAIT {
            std::thread::sleep(Duration::from_millis(200));
        }
    }
    #[cfg(windows)]
    {
        let Some(taskkill) = crate::system_programs::system_program(crate::system_programs::TASKKILL) else {
            return;
        };
        let _ended = std::process::Command::new(taskkill)
            .args([
                "/F",
                "/PID",
                &process.to_string(),
                "/FI",
                "IMAGENAME eq ornis-practical-test.exe",
            ])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        let _unused = process;
    }
}
