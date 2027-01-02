//! The line of the terminal that writes the names in the `hosts` file of another computer (NET-2.6), run by the real
//! shell of each system on a file of the test.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis::network::address::Address;
use ornis::network::names_line::{UNIX_FILE, WINDOWS_FILE, unix, windows};
use ornis_configuration::Configuration;
use ornis_names::{InstallationName, with_names};
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const FIRST: Ipv4Addr = Ipv4Addr::new(192, 168, 1, 20);
const SECOND: Ipv4Addr = Ipv4Addr::new(192, 168, 1, 77);

/// The names of an invented installation.
fn names() -> Vec<String> {
    let text = "installation.name = \"cooperativa-andina\"\ninstallation.devices = \"other_devices\"\n";
    let configuration = Configuration::parse(text.as_bytes()).expect("a configuration");
    let owners = ["ceyx", "provider", "accipiter", "nucifraga", "ornis"].map(str::to_owned);
    Address::of(&configuration).expect("an address").names(&owners)
}

/// What the file keeps for `own`.
fn kept(own: Ipv4Addr) -> String {
    let end = if cfg!(windows) { "\r\n" } else { "\n" };
    let names = "cooperativa-andina.local cooperativa-andina-id.local cooperativa-andina-data.local \
                 cooperativa-andina-ai.local cooperativa-andina-admin.local";
    format!("{own} {names} # Ornis{end}")
}

/// The terminals of this system: both versions of PowerShell on Windows, where the second may be absent.
fn terminals() -> Vec<&'static str> {
    if cfg!(windows) {
        vec!["powershell", "pwsh"]
    } else {
        vec!["sh"]
    }
}

/// The line of this system for `own`, about `file` and without another account.
fn line(own: Ipv4Addr, file: &Path) -> String {
    let file = file.to_str().expect("a path");
    let (whole, real) = if cfg!(windows) {
        (windows(&names(), own), WINDOWS_FILE)
    } else {
        (unix(&names(), own), UNIX_FILE)
    };
    assert!(whole.contains(real));
    let of_test = whole.replace(real, file);
    of_test.strip_prefix("sudo ").unwrap_or(&of_test).to_owned()
}

/// Say that this computer cannot prove a row, because of `why`. In the CI, where everything is there, that is a failure.
#[allow(clippy::print_stderr, reason = "who runs the tests reads it")]
fn cannot_prove(why: &str) {
    assert!(std::env::var_os("CI").is_none(), "{why}");
    eprintln!("not proved here: {why}");
}

fn run(terminal: &str, own: Ipv4Addr, file: &Path) -> Option<Output> {
    let mut command = Command::new(terminal);
    if cfg!(windows) {
        command.args(["-NoProfile", "-NonInteractive", "-Command"]);
    } else {
        command.arg("-c");
    }
    let ran = command.arg(line(own, file)).output();
    if ran.is_err() {
        cannot_prove(&format!("{terminal} is absent"));
    }
    ran.ok()
}

/// The file `hosts` of a new folder of the test `test`, which is not there yet.
fn new_file(test: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    let _absent = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a folder");
    folder.join("hosts")
}

/// The files of other computers, each with what the line leaves of it before its own.
fn others() -> Vec<(Vec<u8>, Vec<u8>)> {
    let end = if cfg!(windows) { "\r\n" } else { "\n" };
    let same = |text: &[u8]| (text.to_vec(), text.to_vec());
    // The computer of Ornis itself, whose marks and lines of NET-2.10 stay.
    let installation = InstallationName::parse("cooperativa-andina").expect("a name");
    let of_ornis = with_names(b"# of a person\n", &installation, &[]).expect("free names");
    vec![
        same(b""),
        same(&of_ornis),
        same(format!("127.0.0.1 localhost{end}::1 localhost{end}").as_bytes()),
        // Empty lines at the end, tabs, and a comment that only looks like the mark.
        same(format!("# Ornis is a bird{end}10.0.0.1\tprinter{end}{end}{end}").as_bytes()),
        // Letters of an old encoding, which are not UTF-8, and of a new one.
        same(format!("# caf{end}").replace("caf", "caf\u{e9} ").as_bytes()),
        same(&[b"# caf\xe9 \xff".as_slice(), end.as_bytes()].concat()),
        // A mark of a person that only looks like that of Ornis.
        same(format!("10.0.0.9 friend # ornis{end}").as_bytes()),
        // No end of the last line: it gets one, and nothing else of it changes.
        (
            b"127.0.0.1 localhost".to_vec(),
            format!("127.0.0.1 localhost{end}").into_bytes(),
        ),
    ]
}

#[test]
fn net_2_6_case_2m_the_line_run_twice_leaves_one_line_of_ornis_and_every_other_as_it_was() {
    for terminal in terminals() {
        for (before, left) in others() {
            let file = new_file("names-line-twice");
            std::fs::write(&file, &before).expect("written");
            for own in [FIRST, SECOND, SECOND] {
                let Some(ran) = run(terminal, own, &file) else {
                    continue;
                };
                let told = String::from_utf8_lossy(&before);
                assert!(
                    ran.status.success() && ran.stdout.is_empty(),
                    "{terminal} {told:?}: {ran:?}"
                );
                assert!(ran.stderr.is_empty(), "{terminal} {told:?}: {ran:?}");
                let wanted = [left.clone(), kept(own).into_bytes()].concat();
                let found = std::fs::read(&file).expect("read");
                assert_eq!(found, wanted, "{terminal} {told:?}");
            }
        }
    }
}

#[test]
fn net_2_6_case_2m_a_file_that_cannot_be_read_is_an_error_of_the_system_and_nothing_is_written() {
    for terminal in terminals() {
        let absent = new_file("names-line-absent");
        let Some(ran) = run(terminal, FIRST, &absent) else {
            continue;
        };
        assert!(!ran.status.success() && !ran.stderr.is_empty(), "{terminal}: {ran:?}");
        assert!(!absent.exists(), "{terminal}");
    }
}

/// Another program has `file` open for itself alone.
#[cfg(windows)]
fn refuse_reading(file: &Path) -> Option<std::fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    std::fs::OpenOptions::new().read(true).share_mode(0).open(file).ok()
}

/// `file` lets nobody read it, but for an administrator of the computer.
#[cfg(unix)]
fn refuse_reading(file: &Path) -> Option<std::fs::File> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o200)).ok()?;
    let open = std::fs::OpenOptions::new().append(true).open(file).ok();
    open.filter(|_| std::fs::read(file).is_err())
}

#[test]
fn net_2_6_case_2m_a_file_that_refuses_reading_stays_as_it_was() {
    for terminal in terminals() {
        let file = new_file("names-line-refused");
        std::fs::write(&file, b"127.0.0.1 localhost\n").expect("written");
        let refused = refuse_reading(&file);
        if refused.is_none() {
            return cannot_prove("an administrator reads every file");
        }
        let Some(ran) = run(terminal, FIRST, &file) else {
            continue;
        };
        drop(refused);
        assert!(!ran.status.success() && !ran.stderr.is_empty(), "{terminal}: {ran:?}");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).expect("as it was");
        }
        assert_eq!(
            std::fs::read(&file).expect("read"),
            b"127.0.0.1 localhost\n",
            "{terminal}"
        );
    }
}

#[test]
fn net_2_6_case_2m_without_the_rights_nothing_is_written() {
    for terminal in terminals() {
        let file = new_file("names-line-read-only");
        std::fs::write(&file, b"127.0.0.1 localhost\n").expect("written");
        let whole = std::fs::metadata(&file).expect("there").permissions();
        let mut permissions = std::fs::metadata(&file).expect("there").permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(&file, permissions).expect("read only");
        // An administrator of the computer may write it all the same.
        if std::fs::OpenOptions::new().append(true).open(&file).is_ok() {
            return cannot_prove("an administrator writes every file");
        }
        let Some(ran) = run(terminal, FIRST, &file) else {
            continue;
        };
        assert!(!ran.status.success() && !ran.stderr.is_empty(), "{terminal}: {ran:?}");
        assert_eq!(std::fs::read(&file).expect("read"), b"127.0.0.1 localhost\n");
        // So that the next time can remove it.
        std::fs::set_permissions(&file, whole).expect("as it was");
    }
}

#[test]
fn net_2_6_1_the_line_holds_the_address_and_the_names_and_downloads_nothing() {
    for whole in [unix(&names(), FIRST), windows(&names(), FIRST)] {
        assert!(whole.contains(kept(FIRST).trim_end()) && !whole.contains('\n'));
        assert!(!whole.contains("http") && !whole.contains("curl") && !whole.contains("Invoke"));
    }
}

#[test]
fn net_2_6_the_line_of_the_longest_names_is_shorter_than_what_the_console_shows() {
    let names = ["", "-id", "-data", "-ai", "-admin"].map(|end| format!("{}{end}.local", "n".repeat(40)));
    let own = Ipv4Addr::new(192, 168, 100, 200);
    // `LONGEST_LINE` of `console/src/logic/shown.ts`.
    assert!(unix(&names, own).len() < 1000 && windows(&names, own).len() < 1000);
}
