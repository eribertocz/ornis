//! An invented module for the tests of the service host on Windows, where a script cannot take
//! `CTRL_BREAK_EVENT` (DLV-7.2). Its configuration is a list of what it tries when it starts.
#![forbid(unsafe_code)]

use std::io::Write;
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

fn say(text: &str) {
    let mut output = std::io::stdout();
    let _nobody_reads = writeln!(output, "{text}").and_then(|()| output.flush());
}

/// Do one line of the configuration, such as `read C:\file`, and say whether the system let it.
fn attempt(line: &str) -> Option<ExitCode> {
    let (what, path) = line.split_once(' ').unwrap_or((line, ""));
    let done = match what {
        "read" => std::fs::read(path).map(drop),
        "list" => std::fs::read_dir(path).map(drop),
        "write" => std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(path)
            .map(drop),
        "rename" => std::fs::rename(path, format!("{path}.other")),
        // What the system says of this account, line by line.
        "run" => std::process::Command::new(path.split(' ').next().unwrap_or_default())
            .args(path.split(' ').skip(1))
            .output()
            .map(|output| say(&String::from_utf8_lossy(&output.stdout))),
        // The limits of the job object of this process, as the system says them.
        #[cfg(windows)]
        "limits" => ornis_windows::JobLimits::of_this_process().map(|limits| say(&format!("{limits:?}"))),
        "exit" => return Some(ExitCode::from(path.parse().unwrap_or(1))),
        "memory" => {
            // Over its limit: the system refuses the memory, and the program ends (PRC-6.1).
            let mut taken: Vec<u8> = Vec::new();
            let bytes = path.parse().unwrap_or(0);
            taken
                .try_reserve_exact(bytes)
                .map(|()| taken.resize(bytes, 1))
                .map_err(std::io::Error::other)
        }
        _ => return None,
    };
    say(&format!("{line}: {}", if done.is_ok() { "done" } else { "refused" }));
    None
}

fn serve(configuration: &str) -> ExitCode {
    let lines = std::fs::read_to_string(configuration).unwrap_or_default();
    if let Some(code) = lines.lines().find_map(attempt) {
        return code;
    }
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
    let Ok(runtime) = runtime else {
        return ExitCode::FAILURE;
    };
    runtime.block_on(async {
        #[cfg(windows)]
        let mut stop = tokio::signal::windows::ctrl_break().ok();
        say("started");
        #[cfg(windows)]
        while let Some(stop) = &mut stop {
            stop.recv().await;
            say("stopping");
            // `stop-with <code>`, or `stop-never`: it ignores the request.
            let how = |what: &str| lines.lines().find_map(|line| line.strip_prefix(what));
            if how("stop-never").is_none() {
                let code = how("stop-with ").and_then(|code| code.parse().ok());
                return ExitCode::from(code.unwrap_or(0));
            }
        }
        tokio::time::sleep(Duration::from_secs(3600)).await;
        ExitCode::FAILURE
    })
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match arguments[..] {
        ["serve", configuration] => serve(configuration),
        // It is ready while there is no file `silent` beside its configuration.
        ["probe", configuration] if Path::new(configuration).with_file_name("silent").exists() => ExitCode::FAILURE,
        ["probe", _] => ExitCode::SUCCESS,
        ["say", what] => {
            say(what);
            ExitCode::SUCCESS
        }
        _ => ExitCode::from(2),
    }
}
