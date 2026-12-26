//! Running the program of a service on Windows (PRC-2.1): in a process group and a job object of its
//! own, with the stop request turned into the event of DLV-7.2.

use crate::arguments::{Command as Asked, parse, read};
use crate::kept::{LogFolder, ServiceLog};
use crate::ready::{AGAIN, LONGEST_WAIT, PROBE_TIME, mark, remove_mark, write_mark};
use crate::settings::environment;
use crate::starting::may_start_now;
use ornis_clock::{Deadline, SystemClock};
use ornis_module::{Hosted, ServiceName};
use ornis_windows::{
    Ended, Job, JobLimits, NEVER_STARTED, Running, SEPARATE_GROUP, have_console, send_break, view_service,
};
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

/// The exit code of a service that cannot be started, as a shell of Windows gives it.
const NOT_STARTED: u32 = 9009;
/// The time between two looks at what happens.
const LOOK: Duration = Duration::from_millis(50);
/// How long the services wait for the first try of the updater at the start of the computer
/// (PRC-5.5).
const UPDATER_WAIT: Duration = Duration::from_secs(900);
/// How often the host writes how much memory the service uses (PRC-6.1).
const MEMORY_AGAIN: Duration = Duration::from_secs(30);
/// What a clean stop may take over the time of the release sheet.
const STOP_MARGIN: Duration = Duration::from_secs(5);
/// The start argument with which the service runs one command of its module instead (PRC-1.1).
const COMMAND: &str = "command";

/// The service of this process: what the Service Control Manager runs.
pub fn run(running: &Running) -> u32 {
    let service = match parse(std::env::args_os().skip(1)) {
        Some(Asked::Run(file)) => read(&file).ok(),
        _ => None,
    };
    let Some(mut service) = service else {
        return NOT_STARTED;
    };
    match running.arguments() {
        [] => {}
        [what, name] if what == COMMAND => match service.commands.remove(name) {
            // A command works while its service is held: that is what it is for.
            Some(arguments) => service.becomes_command(arguments),
            None => return NOT_STARTED,
        },
        _ => return NOT_STARTED,
    }
    let clock = Box::new(SystemClock);
    let name = service.service.as_str().to_owned();
    let log = ServiceLog::start(Box::new(LogFolder::new(&service.logs)), clock, &name, service.log_bytes);
    let code = if !wait_for_the_others(&service, running) {
        0
    } else if may_start_now(&service, ornis_services::updater_has_settled()) {
        remove_mark(&service);
        let code = run_program(&service, running, &log).unwrap_or(NOT_STARTED);
        remove_mark(&service);
        code
    } else {
        // It ends with 0, so that the manager does not start it again.
        log.say_held(&SystemClock, &name);
        0
    };
    log.end();
    code
}

/// Whether `service` may still become ready: it is starting, or nobody started it yet since the
/// computer did.
fn is_awaited(service: &ServiceName) -> bool {
    let view = view_service(service.as_str()).ok().flatten();
    view.is_some_and(|view| view.is_starting || view.ended == Some(Ended::System(NEVER_STARTED)))
}

/// Wait for the updater, and then for the service before this one (PRC-2.4). `false` when this one
/// was asked to stop meanwhile.
fn wait_for_the_others(service: &Hosted, running: &Running) -> bool {
    let before = service.after.clone().map(|before| (before, LONGEST_WAIT));
    for (before, longest) in [Some((ServiceName::updater(), UPDATER_WAIT)), before]
        .into_iter()
        .flatten()
    {
        let end = Deadline::after(longest);
        while is_awaited(&before) && end.remaining().is_some() {
            if running.must_stop() {
                return false;
            }
            running.is_starting();
            std::thread::sleep(AGAIN);
        }
    }
    true
}

/// The probe of a service, asked again and again until it ends with 0.
struct Probing<'service> {
    service: &'service Hosted,
    asked: Option<(Child, Deadline)>,
    next: Deadline,
}

impl<'service> Probing<'service> {
    fn new(service: &'service Hosted) -> Self {
        Self {
            service,
            asked: None,
            next: Deadline::after(Duration::ZERO),
        }
    }

    /// Whether the service is ready. It never waits.
    fn is_ready(&mut self) -> bool {
        let Some(probe) = &self.service.probe else {
            return true;
        };
        if let Some((child, end)) = &mut self.asked {
            match child.try_wait() {
                Ok(None) if end.remaining().is_some() => return false,
                Ok(Some(status)) if status.success() => return true,
                _failed_or_late => {
                    let _ended = child.kill();
                    self.asked = None;
                    self.next = Deadline::after(AGAIN);
                }
            }
        } else if self.next.remaining().is_none() {
            let mut command = Command::new(&self.service.program);
            // Without its settings it is not ready.
            command.envs(environment(self.service).unwrap_or_default());
            command
                .args(probe)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            let asked = command.creation_flags(SEPARATE_GROUP).spawn();
            self.asked = asked.ok().map(|child| (child, Deadline::after(PROBE_TIME)));
            self.next = Deadline::after(AGAIN);
        }
        false
    }
}

/// Run the program until it ends, by itself or because it was asked to, and give its exit code.
fn run_program(service: &Hosted, running: &Running, log: &ServiceLog) -> std::io::Result<u32> {
    have_console()?;
    let limits = JobLimits {
        memory: service.memory_bytes,
        processes: service.most_processes,
    };
    // This process is in the job too, so that nothing that it starts is ever outside, and all of it
    // ends when this process does. The job closes with it.
    let job = std::mem::ManuallyDrop::new(Job::with_limits(limits)?);
    job.hold_this_process()?;
    let (output, written) = std::io::pipe()?;
    let (errors, written_errors) = std::io::pipe()?;
    let mut command = Command::new(&service.program);
    command
        .envs(environment(service)?)
        .args(&service.arguments)
        .stdin(Stdio::null())
        .creation_flags(SEPARATE_GROUP);
    let mut child = command.stdout(written).stderr(written_errors).spawn()?;
    // The command holds the ends that the module writes: without this, its output would never end.
    drop(command);
    let readers = [log.follow(output), log.follow(errors)];
    let code = until_it_ends(&mut child, service, running, &job)?;
    // A process that the module left behind may keep its output open: it is not waited for.
    let end = Deadline::after(Duration::from_secs(2));
    while readers.iter().any(|reader| !reader.is_finished()) && end.remaining().is_some() {
        std::thread::sleep(LOOK);
    }
    Ok(code)
}

/// Wait for the end of `child`, and say meanwhile what the service is doing.
fn until_it_ends(child: &mut Child, service: &Hosted, running: &Running, job: &Job) -> std::io::Result<u32> {
    let (mut probing, mut is_ready, mut is_told) = (Probing::new(service), false, false);
    let late = Deadline::after(LONGEST_WAIT);
    let mut stopping: Option<Deadline> = None;
    let mut next_memory = Deadline::after(Duration::ZERO);
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status.code().map_or(NOT_STARTED, i32::cast_unsigned));
        }
        if next_memory.remaining().is_none() {
            next_memory = Deadline::after(MEMORY_AGAIN);
            // Without it, for example on a full disk, `ornis` does not know how much it uses.
            let _written = job.memory().and_then(|bytes| write_mark(&service.memory_mark(), bytes));
        }
        if running.must_stop() && stopping.is_none() {
            stopping = Some(Deadline::after(
                Duration::from_secs(service.stop_seconds.into()) + STOP_MARGIN,
            ));
            // Without it the module does not know, and is ended after its time.
            let _asked = send_break(child.id());
        }
        if let Some(end) = &stopping {
            running.is_stopping();
            if end.remaining().is_none() {
                child.kill()?;
            }
        } else {
            if !is_ready && probing.is_ready() {
                is_ready = true;
                mark(service);
            }
            // One that is late runs all the same, and those after it start (PRC-2.6).
            if !is_told && (is_ready || late.remaining().is_none()) {
                is_told = true;
                running.is_running();
            } else if !is_told {
                running.is_starting();
            }
        }
        std::thread::sleep(LOOK);
    }
}
