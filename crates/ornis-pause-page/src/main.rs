//! The program `ornis-pause-page`: it takes the port of Ceyx, and gives it back as soon as it is asked to stop.
#![forbid(unsafe_code)]

use ornis_catalog::{LogKey, log_message};
use ornis_clock::{Clock, SystemClock, instant};
use ornis_durable::{Level, Log, LogLine, StreamLog};
use ornis_pause_page::{Page, Settings, serve, tls_of};
use std::error::Error;
use std::net::TcpListener;
use std::process::ExitCode;

/// Listen from now on to the request of the service manager to end (DLV-7.2), and wait for it.
#[cfg(unix)]
fn stop() -> std::io::Result<impl Future<Output = ()>> {
    use tokio::signal::unix::{SignalKind, signal};
    let mut asked = signal(SignalKind::terminate())?;
    Ok(async move {
        asked.recv().await;
    })
}

/// Listen from now on to the request of the service manager to end (DLV-7.2), and wait for it.
#[cfg(windows)]
fn stop() -> std::io::Result<impl Future<Output = ()>> {
    let mut asked = tokio::signal::windows::ctrl_break()?;
    Ok(async move {
        asked.recv().await;
    })
}

/// Write how the program is, for whoever looks for a cause.
fn say(level: Level, outcome: String) {
    let values = [("operation", "pause-page".to_owned()), ("outcome", outcome)];
    StreamLog::new(std::io::stdout()).write(&LogLine {
        timestamp: instant::written(SystemClock.now()),
        level,
        message: log_message(LogKey::OPERATION, &values),
        task: None,
    });
}

/// Serve the page until the program is asked to stop.
fn run() -> Result<(), Box<dyn Error>> {
    let settings = Settings::read(|name| std::env::var(name).ok())?;
    let page = Page::new(&settings)?;
    let tls = tls_of(&settings.certificate, &settings.key)?;
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    runtime.block_on(async {
        let stopped = stop()?;
        let listener = TcpListener::bind(settings.listen)?;
        std::thread::Builder::new()
            .name("page".to_owned())
            .spawn(move || serve(&listener, &tls, page))?;
        say(Level::Info, "started".to_owned());
        stopped.await;
        // The end of the process closes the port and every connection.
        Ok(())
    })
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            say(Level::Error, error.to_string());
            ExitCode::FAILURE
        }
    }
}
