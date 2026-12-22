//! The actions of the program on this system: `start` until an interrupt, `stop`, and the
//! Windows service host.

use crate::administrator::is_administrator;
use crate::candidate::CandidateName;
use crate::catalog::{Key, Message};
use crate::dispatch::{Actions, FAILED, SUCCESS};
use crate::environment::Environment;
use crate::firewall::close_test_rules;
use crate::layout::{Layout, System, data_folder};
use crate::output::Output;
use crate::ports::taken_port;
use crate::running::{Running, end_start};
use crate::start::StartRun;
use crate::steps::run_steps;
use ornis_names::InstallationName;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

/// What ends the wait of `start`: an interrupt, or a request to end.
pub type Interrupts = Box<dyn Fn() -> Receiver<()>>;

/// The program on this system.
pub struct Program {
    /// What it acts on.
    pub environment: Environment,
    /// `<data>`.
    pub data: PathBuf,
    /// The interrupts that end `start`.
    pub interrupts: Interrupts,
    /// Whether the program checks administrator rights; tests run without them.
    pub check_administrator: bool,
}

impl Program {
    /// The layout of `candidate`.
    fn layout(&self, candidate: CandidateName) -> Layout {
        Layout::new(System::current(), self.data.clone(), candidate)
    }
}

impl Actions for Program {
    fn is_administrator(&self) -> bool {
        !self.check_administrator || is_administrator()
    }

    fn start(&mut self, installation: &InstallationName, candidate: CandidateName, output: &mut dyn Output) -> u8 {
        if let Some(port) = taken_port(&self.environment.ports) {
            output.line(&Message::new(Key::PortTaken).with("port", port.to_string()));
            return FAILED;
        }
        let layout = self.layout(candidate);
        let running = Running {
            process: std::process::id(),
            candidate,
        };
        let record = layout.running();
        let interrupted = (self.interrupts)();
        let mut run = StartRun::new(&self.environment, layout, installation.clone(), candidate);
        let _recorded = std::fs::create_dir_all(&self.data).and_then(|()| running.write(&record));
        if run_steps(&mut run, output).is_err() {
            run.end();
            let _removed = std::fs::remove_file(&record);
            return FAILED;
        }
        let _interrupt = interrupted.recv();
        run.stop(output);
        let _removed = std::fs::remove_file(&record);
        SUCCESS
    }

    fn stop(&mut self, output: &mut dyn Output) -> u8 {
        let record = self.layout(CandidateName::PocketId).running();
        if let Some(running) = Running::read(&record) {
            end_start(running.process);
        }
        for candidate in CandidateName::ALL {
            let layout = self.layout(candidate);
            let _stopped = self.environment.services.stop(candidate, &layout);
        }
        if let Some(firewall) = &self.environment.firewall {
            close_test_rules(firewall.as_ref());
        }
        let _removed = std::fs::remove_file(&record);
        output.line(&Message::new(Key::Stopped).with("data", self.data.display().to_string()));
        SUCCESS
    }

    fn host(&mut self, candidate: CandidateName) -> u8 {
        #[cfg(windows)]
        {
            if ornis_windows::run_service_host(&candidate.service_name()).is_ok() {
                SUCCESS
            } else {
                FAILED
            }
        }
        #[cfg(not(windows))]
        {
            let _candidate = candidate;
            FAILED
        }
    }
}

/// The interrupts of the system: an interrupt of the terminal, and on Linux `SIGTERM`, the
/// request of `stop` (PRT-2.4).
pub fn system_interrupts(runtime: tokio::runtime::Handle) -> Interrupts {
    Box::new(move || {
        let (sender, receiver) = channel();
        let interrupt = sender.clone();
        let _terminal = runtime.spawn(async move {
            if tokio::signal::ctrl_c().await.is_ok() {
                let _sent = interrupt.send(());
            }
        });
        #[cfg(unix)]
        {
            use tokio::signal::unix::{SignalKind, signal};
            let _guard = runtime.enter();
            if let Ok(mut terminate) = signal(SignalKind::terminate()) {
                let _request = runtime.spawn(async move {
                    if terminate.recv().await.is_some() {
                        let _sent = sender.send(());
                    }
                });
            }
        }
        receiver
    })
}

/// `<data>` of this system (PRT-2.4).
pub fn system_data() -> PathBuf {
    data_folder(System::current(), std::env::var_os("ProgramData").map(PathBuf::from))
}
