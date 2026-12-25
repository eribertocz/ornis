//! Which browsers trust the root of the local authority once the updater trusts it on this computer (NET-2.5): the
//! real ones that are installed open a page over TLS. `just system` runs it.
#![cfg(any(target_os = "linux", windows))]
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[cfg(target_os = "linux")]
#[path = "../../../tests/network/computers.rs"]
mod computers;

use ornis_authority::{AuthorityLifetimes, create_authority};
use ornis_clock::SystemClock;
use ornis_names::{
    HostsFile, InstallationName, Service, ServiceName, SystemHosts, hosts_lines, with_names, without_lines,
};
use ornis_trust::{Kept, Root, TrustStore};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// Any free port: that of a service may be of a program of the runner.
const PORT: u16 = 47443;
/// How long a browser may take to open the page, and how long one that refuses it is watched.
const LONGEST: Duration = Duration::from_secs(40);
const REFUSING: Duration = Duration::from_secs(8);

/// The browsers that may be installed, with the flag that is not of Firefox.
#[cfg(target_os = "linux")]
const BROWSERS: [&str; 4] = [
    "/usr/bin/google-chrome",
    "/usr/bin/microsoft-edge",
    "/usr/bin/firefox",
    "/opt/pw-browsers/chromium",
];
#[cfg(windows)]
const BROWSERS: [&str; 3] = [
    r"C:\Program Files\Google\Chrome\Application\chrome.exe",
    r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
    r"C:\Program Files\Mozilla Firefox\firefox.exe",
];

#[cfg(target_os = "linux")]
fn doors() -> (Box<dyn TrustStore>, SystemHosts, &'static str) {
    (
        Box::new(ornis_trust::LinuxTrust),
        SystemHosts::new("/etc/hosts"),
        "openssl",
    )
}

#[cfg(windows)]
fn doors() -> (Box<dyn TrustStore>, SystemHosts, &'static str) {
    let windows = ornis_windows::windows_folder().expect("a folder");
    let hosts = SystemHosts::new(windows.join(r"System32\drivers\etc\hosts"));
    // The one that comes with Git.
    (
        Box::new(ornis_trust::WindowsTrust),
        hosts,
        r"C:\Program Files\Git\usr\bin\openssl.exe",
    )
}

/// A program that ends with the test, with those that it started.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        #[cfg(windows)]
        let _ended = Command::new("taskkill")
            .args(["/T", "/F", "/PID", &self.0.id().to_string()])
            .output();
        #[cfg(unix)]
        let _ended = Command::new("kill").args(["--", &format!("-{}", self.0.id())]).output();
        let _ended = self.0.kill();
        let _ended = self.0.wait();
    }
}

/// Everything that the test changes, put back when it ends.
struct Changed {
    folder: PathBuf,
    trusted: Vec<Kept>,
    lines: Vec<String>,
}

impl Drop for Changed {
    fn drop(&mut self) {
        let (trust, hosts, _) = doors();
        let _forgotten = trust.forget(&self.trusted);
        if let Ok(text) = hosts.read() {
            let _written = hosts.write(&without_lines(&text, &self.lines));
        }
        let _removed = std::fs::remove_dir_all(&self.folder);
    }
}

/// The browser `program` in a group of its own, without a screen, for the page `address`.
fn command(program: &str, profile: &Path, address: &str) -> Command {
    let mut command = Command::new(program);
    command.env("HOME", profile);
    if program.contains("firefox") {
        // Its own folder of settings is new: nothing of a person decides.
        command.args(["--headless", "--no-remote", "--profile"]).arg(profile);
        command.arg(address);
    } else {
        // The policy of the computer rules every profile. The sandbox does not start as the administrator.
        command.args([
            "--headless=new",
            "--no-sandbox",
            "--disable-gpu",
            "--no-first-run",
            "--no-proxy-server",
        ]);
        command
            .arg(format!("--user-data-dir={}", profile.display()))
            .arg(address);
    }
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    command
}

/// Start it, without a word.
fn open(program: &str, profile: &Path, address: &str) -> Running {
    let mut command = command(program, profile, address);
    let quiet = command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    Running(quiet.spawn().expect("started"))
}

/// Whether the browser `program` asks the server for a page: it does only when it trusts the certificate.
fn trusts(program: &str, folder: &Path, host: &str, number: usize) -> bool {
    let (page, profile) = (format!("page-{number}"), folder.join(format!("profile-{number}")));
    std::fs::create_dir_all(&profile).expect("a folder");
    // The server writes only the pages that it has.
    std::fs::write(folder.join(&page), "HTTP/1.0 200 ok\r\n\r\n").expect("written");
    let is_asked = || {
        let said = std::fs::read(folder.join("server.txt")).expect("readable");
        String::from_utf8_lossy(&said).contains(&format!("FILE:{page}"))
    };
    let _browser = open(program, &profile, &format!("https://{host}:{PORT}/{page}"));
    let (started, longest) = (
        Instant::now(),
        if number.is_multiple_of(2) { REFUSING } else { LONGEST },
    );
    while started.elapsed() < longest {
        if is_asked() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    false
}

/// What the browser `program` writes while it opens the page again, to be read when it should trust the root.
fn told(program: &str, folder: &Path, host: &str) -> String {
    let (profile, file) = (folder.join("profile-told"), folder.join("told.txt"));
    let _earlier = std::fs::remove_dir_all(&profile);
    std::fs::create_dir_all(&profile).expect("a folder");
    let version = Command::new(program).arg("--version").output().expect("ran").stdout;
    let output = std::fs::File::create(&file).expect("a file");
    let errors = output.try_clone().expect("a file");
    let mut command = command(program, &profile, &format!("https://{host}:{PORT}/page-1"));
    command.args(["--enable-logging=stderr", "--vmodule=*policy*=2,*cert*=2,*trust*=2"]);
    let quiet = command.stdin(Stdio::null()).stdout(output).stderr(errors);
    let _browser = Running(quiet.spawn().expect("started"));
    std::thread::sleep(REFUSING);
    let said = std::fs::read(&file).expect("readable");
    let said: String = String::from_utf8_lossy(&said).chars().take(20_000).collect();
    format!("{program} {}\n{said}", String::from_utf8_lossy(&version))
}

/// The server of a page with a real leaf, which writes every page that it is asked for.
fn serve(openssl: &str, folder: &Path) -> Running {
    let output = std::fs::File::create(folder.join("server.txt")).expect("a file");
    let errors = output.try_clone().expect("a file");
    let mut command = Command::new(openssl);
    command
        .current_dir(folder)
        .args(["s_server", "-HTTP", "-cert", "leaf.pem", "-cert_chain", "leaf.pem"]);
    command.args(["-key", "key.pem", "-accept", &PORT.to_string()]);
    let server = command.stdin(Stdio::null()).stdout(output).stderr(errors).spawn();
    Running(server.expect("openssl is installed"))
}

#[test]
#[ignore = "it changes the trust of the computer: `just system` runs it"]
fn net_2_5_every_browser_that_is_installed_trusts_the_root() {
    #[cfg(target_os = "linux")]
    if computers::alone("net_2_5_every_browser_that_is_installed_trusts_the_root").is_none() {
        return;
    }
    #[cfg(target_os = "linux")]
    computers::ip("link set lo up");
    let installation = InstallationName::parse("office").expect("a name");
    let made = create_authority(&installation, AuthorityLifetimes::INSTALLATION, &SystemClock).expect("made");
    let host = ServiceName::new(&installation, Service::Console).host();
    let leaf = made.intermediate.issue_leaf(&host, &SystemClock).expect("signed");
    let folder = std::env::temp_dir().join(format!("ornis-browsers-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    std::fs::write(folder.join("leaf.pem"), leaf.chain_pem()).expect("written");
    std::fs::write(folder.join("key.pem"), leaf.key().expose_pem()).expect("written");
    let (trust, hosts, openssl) = doors();
    let root = Root {
        der: made.root.der(),
        pem: made.root.pem(),
    };
    let mut changed = Changed {
        folder: folder.clone(),
        trusted: Vec::new(),
        lines: hosts_lines(&installation),
    };
    let text = with_names(&hosts.read().expect("read"), &installation, &[]).expect("free names");
    hosts.write(&text).expect("written");
    let _server = serve(openssl, &folder);

    let installed: Vec<&str> = BROWSERS
        .into_iter()
        .filter(|browser| Path::new(browser).exists())
        .collect();
    assert!(!installed.is_empty(), "no browser is installed");
    if std::env::var_os("GITHUB_ACTIONS").is_some() {
        // The images of the runners have the three: without one, what the table of browsers says is not proved.
        let missing = |browser: &&&str| !installed.contains(*browser);
        let missing: Vec<&&str> = BROWSERS[..3].iter().filter(missing).collect();
        assert!(missing.is_empty(), "{missing:?} are not installed");
    }
    for (number, browser) in installed.iter().enumerate() {
        assert!(
            !trusts(browser, &folder, &host, number * 2),
            "{browser} without the root"
        );
    }
    changed.trusted = trust.plan(root).expect("planned");
    trust.trust(root, &changed.trusted).expect("trusted");
    #[cfg(target_os = "linux")]
    if let Ok(policy) = std::fs::read("/etc/opt/chrome/policies/managed/ornis.json") {
        // The browser of the tests of Playwright is that of Google with a folder of policies of its own.
        let own = Path::new("/etc/opt/chrome_for_testing/policies/managed");
        std::fs::create_dir_all(own).expect("a folder");
        std::fs::write(own.join("ornis.json"), policy).expect("written");
    }
    let untrusting: Vec<&&str> = installed
        .iter()
        .enumerate()
        .filter(|(number, browser)| !trusts(browser, &folder, &host, number * 2 + 1))
        .map(|(_, browser)| browser)
        .collect();
    let said = std::fs::read(folder.join("server.txt")).expect("readable");
    let told: Vec<String> = untrusting.iter().map(|browser| told(browser, &folder, &host)).collect();
    let told = told.concat();
    assert!(
        untrusting.is_empty(),
        "{untrusting:?} of {installed:?}: {}\n{told}",
        String::from_utf8_lossy(&said)
    );
}
