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
#[path = "support/pages.rs"]
mod pages;

use ornis_authority::{AuthorityLifetimes, create_authority};
use ornis_clock::SystemClock;
use ornis_names::{
    HostsFile, InstallationName, Service, ServiceName, SystemHosts, hosts_lines, with_names, without_lines,
};
use ornis_trust::{Kept, Root, TrustStore};
use pages::Pages;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

/// Any free port: that of a service may be of a program of the runner.
const PORT: u16 = 47443;
/// After how long a browser that did not start is a computer that does not work: what its program takes to come from the
/// disk is not measured.
const STARTING: Duration = Duration::from_secs(300);
/// How long a browser that started may take to open the page, and how long one that refuses it is watched.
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
fn doors() -> (Box<dyn TrustStore>, SystemHosts) {
    (Box::new(ornis_trust::LinuxTrust), SystemHosts::new("/etc/hosts"))
}

#[cfg(windows)]
fn doors() -> (Box<dyn TrustStore>, SystemHosts) {
    let windows = ornis_windows::windows_folder().expect("a folder");
    let hosts = SystemHosts::new(windows.join(r"System32\drivers\etc\hosts"));
    (Box::new(ornis_trust::WindowsTrust), hosts)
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
        let (trust, hosts) = doors();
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
        // What a browser does by itself beside the page is off: this computer has no way out, and while that failed, the process
        // of Edge for the network ended at times and the first page was lost. It rules nothing of the certificates.
        command.args([
            "--disable-background-networking",
            "--disable-component-update",
            "--disable-sync",
        ]);
        command
            .arg(format!("--user-data-dir={}", profile.display()))
            .arg(address);
    }
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    command
}

/// The first page of a browser, without TLS: who asks for it has started, and is sent to the page that is tried. The first
/// start of a program reads hundreds of megabytes from the disk, with an old profile as with a new one, and says nothing of
/// what the browser trusts.
struct Start {
    port: u16,
    asked: Receiver<Instant>,
}

impl Start {
    /// Serve it, on the way to `address`.
    fn towards(address: String) -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a port");
        let port = listener.local_addr().expect("an address").port();
        let (say, asked) = channel();
        std::thread::spawn(move || {
            for connection in listener.incoming().flatten() {
                let (say, address) = (say.clone(), address.clone());
                // A browser opens spare connections that say nothing: each has a thread of its own.
                std::thread::spawn(move || {
                    if send_to(connection, &address).is_ok() {
                        let _heard = say.send(Instant::now());
                    }
                });
            }
        });
        Self { port, asked }
    }

    fn address(&self) -> String {
        format!("http://127.0.0.1:{}/start", self.port)
    }

    /// Wait until the browser asked for it: when it did.
    fn wait(&self) -> Option<Instant> {
        self.asked.recv_timeout(STARTING).ok()
    }
}

/// Send who asks for the first page by `connection` to `address`.
fn send_to(mut connection: TcpStream, address: &str) -> std::io::Result<()> {
    let (mut request, mut piece) = (Vec::new(), [0; 4096]);
    while !request.windows(4).any(|end| end == b"\r\n\r\n") {
        let read = connection.read(&mut piece)?;
        if read == 0 {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        request.extend_from_slice(&piece[..read]);
    }
    if !request.starts_with(b"GET /start ") {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    let answer = format!("HTTP/1.1 302 Found\r\nLocation: {address}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    connection.write_all(answer.as_bytes())
}

/// Start it, with what it writes in the file `said`.
fn open(program: &str, profile: &Path, address: &str, said: &Path) -> Running {
    let mut command = command(program, profile, address);
    let output = std::fs::File::create(said).expect("a file");
    let errors = output.try_clone().expect("a file");
    let quiet = command.stdin(Stdio::null()).stdout(output).stderr(errors);
    Running(quiet.spawn().expect("started"))
}

/// Whether the browser `program` asks the server for a page: it does only when it trusts the certificate.
fn trusts(program: &str, (pages, folder): (&Pages, &Path), host: &str, number: usize) -> bool {
    let (page, profile) = (format!("page-{number}"), folder.join(format!("profile-{number}")));
    std::fs::create_dir_all(&profile).expect("a folder");
    let start = Start::towards(format!("https://{host}:{PORT}/{page}"));
    let opened = Instant::now();
    let said = folder.join(format!("said-{number}.txt"));
    let _browser = open(program, &profile, &start.address(), &said);
    let started = start.wait();
    let read = || end_of(&String::from_utf8_lossy(&std::fs::read(&said).unwrap_or_default()));
    // One that started writes in its profile, which was empty.
    let has_written = || std::fs::read_dir(&profile).is_ok_and(|mut files| files.next().is_some());
    let what = || {
        if has_written() {
            "started and never asked for the first page"
        } else {
            "did not start"
        }
    };
    assert!(started.is_some(), "{program} {} in {STARTING:?}: {}", what(), read());
    let started = started.expect("started");
    pages.note(&format!("{program} started in {} ms", (started - opened).as_millis()));
    let longest = if number.is_multiple_of(2) { REFUSING } else { LONGEST };
    while started.elapsed() < longest {
        if pages.was_asked_for(&page) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    false
}

/// The most letters that are shown of what a browser writes: its end, where the cause is.
const SHOWN: usize = 20_000;

/// The end of `text`, without the lines that say only which settings nobody chose.
fn end_of(text: &str) -> String {
    let lines = text.lines().filter(|line| !line.contains("Skipping unset preference"));
    let text = lines.collect::<Vec<_>>().join("\n");
    let skipped = text.chars().count().saturating_sub(SHOWN);
    text.chars().skip(skipped).collect()
}

/// What the browser `program` writes while it opens the page again, and the errors of its network log, to be read when it
/// should trust the root.
fn told(program: &str, folder: &Path, host: &str) -> String {
    let (profile, file) = (folder.join("profile-told"), folder.join("told.txt"));
    let network = folder.join("network.json");
    let _earlier = std::fs::remove_dir_all(&profile);
    let _earlier = std::fs::remove_file(&network);
    std::fs::create_dir_all(&profile).expect("a folder");
    let version = Command::new(program).arg("--version").output().expect("ran").stdout;
    let output = std::fs::File::create(&file).expect("a file");
    let errors = output.try_clone().expect("a file");
    let mut command = command(program, &profile, &format!("https://{host}:{PORT}/page-told"));
    if !program.contains("firefox") {
        command.args(["--enable-logging=stderr", "--vmodule=*policy*=2,*cert*=2,*trust*=2"]);
        command.arg(format!("--log-net-log={}", network.display()));
    }
    let quiet = command.stdin(Stdio::null()).stdout(output).stderr(errors);
    let browser = Running(quiet.spawn().expect("started"));
    std::thread::sleep(REFUSING);
    drop(browser);
    let read = |file: &Path| String::from_utf8_lossy(&std::fs::read(file).unwrap_or_default()).into_owned();
    // Each event is one line, and one that failed has its number.
    let network = read(&network);
    let failed: Vec<&str> = network.lines().filter(|line| line.contains("\"net_error\":")).collect();
    let (version, said) = (String::from_utf8_lossy(&version), end_of(&read(&file)));
    format!(
        "{program} {version}\n{said}\n--- errors of its network\n{}\n",
        end_of(&failed.join("\n"))
    )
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
    let (trust, hosts) = doors();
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
    let pages = Pages::serve(PORT, leaf.chain_pem(), leaf.key().expose_pem());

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
            !trusts(browser, (&pages, &folder), &host, number * 2),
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
        .filter(|(number, browser)| !trusts(browser, (&pages, &folder), &host, number * 2 + 1))
        .map(|(_, browser)| browser)
        .collect();
    // Before the browsers are opened again.
    let said = pages.said().join("\n");
    let told: Vec<String> = untrusting.iter().map(|browser| told(browser, &folder, &host)).collect();
    let told = told.concat();
    assert!(
        untrusting.is_empty(),
        "{untrusting:?} of {installed:?}: {said}\n{told}\n--- the server, to the end\n{}",
        pages.said().join("\n")
    );
}
