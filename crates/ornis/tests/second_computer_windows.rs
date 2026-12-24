//! The names and the ports of `ornis` as another computer finds them through the real firewall of Windows (NET-2.1,
//! NET-5.1, NET-5.9, PRC-7.8): the second one is a container of Windows on a virtual switch. `just system` runs it.
#![cfg(windows)]
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis::network::root_file::{ServedRoot, serve};
use ornis_firewall::{HostFirewall, Made, Policy, Port, Ranges, Reach, Transport, WindowsFirewall};
use ornis_names::{
    InstallationName, Interfaces, MulticastQuestion, NAMES_PORT, NameQuestion, OwnAddress, Proof, Publication,
    Publisher, Service, ServiceName, SystemInterfaces, SystemResponders, local_addresses, own_address,
};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

const TEST: &str = "net_5_1_case_11_net_5_9_and_prc_7_8_what_another_computer_reaches";
/// The variables that give this program the part of the second computer.
const ASK: &str = "ORNIS_TEST_ASK";
const REACH: &str = "ORNIS_TEST_REACH";
/// The smallest system that runs a program, of the version of the runner.
const IMAGE: &str = "mcr.microsoft.com/windows/nanoserver:ltsc2025";
const CONTAINER: &str = "ornis-test-second-computer";
/// The network that Docker makes: a virtual switch, where this computer has an adapter.
const NETWORK: &str = "nat";
const PORT: u16 = Service::Accipiter.port();

fn run(program: &str, arguments: &[&str]) -> Output {
    Command::new(program).args(arguments).output().expect("installed")
}

/// What `program` writes; it has to end well.
fn said(program: &str, arguments: &[&str]) -> String {
    let output = run(program, arguments);
    let (text, errors) = (output.stdout, String::from_utf8_lossy(&output.stderr).into_owned());
    assert!(output.status.success(), "{program} {arguments:?}: {errors}");
    String::from_utf8_lossy(&text).trim().to_owned()
}

fn shell(script: &str) -> String {
    said("powershell", &["-NoProfile", "-NonInteractive", "-Command", script])
}

/// Play the part of the second computer, when this process was started for it.
#[allow(clippy::print_stdout, reason = "what the first computer reads of the second")]
fn is_other() -> bool {
    if let Ok(host) = std::env::var(ASK) {
        let own = local_addresses().first().copied().expect("an address");
        match MulticastQuestion::SOON.prove(&host, own) {
            Proof::Taken(address) => println!("\nheard {address}"),
            Proof::Answered | Proof::Silent => println!("\nheard nothing"),
        }
        return true;
    }
    let Ok(address) = std::env::var(REACH) else {
        return false;
    };
    let address: SocketAddr = address.parse().expect("an address");
    let reached = TcpStream::connect_timeout(&address, Duration::from_secs(2)).is_ok();
    println!("\nheard {}", if reached { "yes" } else { "nothing" });
    true
}

/// The second computer, removed when the test ends.
struct Second {
    folder: PathBuf,
}

impl Drop for Second {
    fn drop(&mut self) {
        let _removed = run("docker", &["rm", "--force", CONTAINER]);
        let _removed = std::fs::remove_dir_all(&self.folder);
    }
}

impl Second {
    fn start() -> Self {
        let folder = std::env::temp_dir().join(format!("ornis-second-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let second = Self { folder };
        let program = std::env::current_exe().expect("a program");
        std::fs::copy(program, second.folder.join("test.exe")).expect("copied");
        // The small system does not have the library of the compiler.
        let library = Path::new(r"C:\Windows\System32\vcruntime140.dll");
        std::fs::copy(library, second.folder.join("vcruntime140.dll")).expect("copied");
        let _earlier = run("docker", &["rm", "--force", CONTAINER]);
        let volume = format!("{}:C:\\test", second.folder.display());
        let wait = ["ping", "-t", "127.0.0.1"];
        let network = format!("--network={NETWORK}");
        let options = [
            "run", "--detach", "--name", CONTAINER, &network, "--volume", &volume, IMAGE,
        ];
        said("docker", &[&options[..], &wait[..]].concat());
        second
    }

    /// What this program says there with the variable `name`.
    fn hears(&self, name: &str, value: &str) -> Option<String> {
        let variable = format!("{name}={value}");
        let program = ["exec", "--env", &variable, CONTAINER, r"C:\test\test.exe"];
        let text = said(
            "docker",
            &[&program[..], &["--ignored", "--exact", "--nocapture", TEST]].concat(),
        );
        let heard = text
            .lines()
            .find_map(|line| line.strip_prefix("heard "))
            .expect("an answer");
        (heard != "nothing").then(|| heard.to_owned())
    }

    fn reaches(&self, address: Ipv4Addr) -> bool {
        self.hears(REACH, &format!("{address}:{PORT}")).is_some()
    }
}

/// The address of this computer on the virtual switch, whose network is made a private one for the test, as that of
/// an office is.
fn own_there() -> OwnAddress {
    let format = "{{range .IPAM.Config}}{{.Gateway}}{{end}}";
    let address: Ipv4Addr = said("docker", &["network", "inspect", "--format", format, NETWORK])
        .parse()
        .expect("an address");
    let index = shell(&format!("(Get-NetIPAddress -IPAddress {address}).InterfaceIndex"));
    let index = index.parse().expect("a number");
    let script = format!(
        "$profile = Get-NetConnectionProfile -InterfaceIndex {index} -ErrorAction SilentlyContinue
         if ($profile) {{ $profile | Set-NetConnectionProfile -NetworkCategory Private }}
         Get-NetConnectionProfile | Format-Table InterfaceAlias, NetworkCategory | Out-String"
    );
    let profiles = shell(&script);
    let there = SystemInterfaces.list().expect("listed");
    let there = there.iter().find(|interface| interface.index == index);
    assert!(there.is_some(), "{profiles}");
    OwnAddress { address, index }
}

fn policy(ranges: &[&str], reach: Reach) -> Policy {
    let port = |transport, number, reach| Port {
        transport,
        number,
        reach,
    };
    Policy {
        ranges: Ranges::parse(ranges.iter().copied()).expect("private"),
        ports: vec![
            port(Transport::Udp, NAMES_PORT, Reach::Internal),
            port(Transport::Tcp, PORT, reach),
        ],
    }
}

/// The rules of `ornis`, removed when the test ends.
struct Rules {
    firewall: WindowsFirewall,
    made: Vec<Made>,
}

impl Rules {
    fn put(&mut self, policy: &Policy) {
        let plan = self.firewall.plan(policy, &self.made).expect("planned");
        self.firewall.apply(policy, &plan, &self.made).expect("applied");
        self.made = plan;
    }
}

impl Drop for Rules {
    fn drop(&mut self) {
        let _removed = self.firewall.remove(&self.made);
    }
}

#[test]
#[ignore = "needs an administrator and a container: `just system` runs it"]
fn net_5_1_case_11_net_5_9_and_prc_7_8_what_another_computer_reaches() {
    if is_other() {
        return;
    }
    let second = Second::start();
    let own = own_there();
    let chosen = own_address(&SystemInterfaces.list().expect("listed"));
    assert_ne!(
        chosen,
        Some(own),
        "case 2g: a virtual switch is never published by itself"
    );
    let installation = InstallationName::parse("tejidos").expect("a name");
    let host = ServiceName::new(&installation, Service::Accipiter).host();
    serve((Ipv4Addr::UNSPECIFIED, PORT).into(), ServedRoot::default()).expect("served");
    let question = Box::new(MulticastQuestion::SOON);
    let mut publisher = Publisher::new(&installation, Box::new(SystemResponders), question);
    publisher.follow(Some(own), false);
    assert_eq!(publisher.publication(), &Publication::Published(own.address));
    assert_eq!(second.hears(ASK, &host), None, "Windows lets nobody ask yet");
    assert!(!second.reaches(own.address));

    let mut rules = Rules {
        firewall: WindowsFirewall::default(),
        made: Vec::new(),
    };
    let internal = ["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16"];
    rules.put(&policy(&internal, Reach::Internal));
    let profiles = shell("Get-NetConnectionProfile | Format-List | Out-String");
    assert!(second.reaches(own.address), "{profiles}");
    let heard = second.hears(ASK, &host).and_then(|heard| heard.parse::<IpAddr>().ok());
    assert_eq!(heard, Some(own.address.into()), "{profiles}");

    // The port of one service is closed to every other computer, and opened again.
    rules.put(&policy(&internal, Reach::Nobody));
    assert!(!second.reaches(own.address));
    assert!(
        TcpStream::connect((own.address, PORT)).is_ok(),
        "open for this computer"
    );
    rules.put(&policy(&internal, Reach::Internal));
    assert!(second.reaches(own.address));

    // Case 8b: a device outside the ranges is refused, also when another rule opens the port to everybody.
    let open = format!("New-NetFirewallRule -Name OrnisTestOther -DisplayName other -Protocol TCP -LocalPort {PORT}");
    shell(&format!("{open} | Out-Null"));
    rules.put(&policy(&["10.255.255.0/24"], Reach::Internal));
    let is_refused = !second.reaches(own.address);
    shell("Remove-NetFirewallRule -Name OrnisTestOther");
    assert!(is_refused, "the refusal wins");
}
