//! The names and the ports of `ornis` as another computer finds them through the real firewall of Windows (NET-2.1,
//! NET-5.1, NET-5.9, PRC-7.8): the second one is a container of Windows on a virtual switch. `just system` runs it.
#![cfg(windows)]
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis::network::root_file::{RootServer, ServedRoot};
use ornis_firewall::{HostFirewall, Made, Policy, Port, Ranges, Reach, Transport, WindowsFirewall};
use ornis_names::{
    InstallationName, Interfaces, NAMES_PORT, OwnAddress, Publication, Publisher, ResponderQuestion, Service,
    ServiceName, SystemInterfaces, SystemResponders, address_question, answered_addresses, own_address,
};
use std::net::{IpAddr, Ipv4Addr, TcpStream};
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::{Duration, Instant};

/// The program of the second computer, which the test compiles.
const ASKER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/network/asker.rs");
/// The smallest system that runs a program, of the version of the runner.
const IMAGE: &str = "mcr.microsoft.com/windows/nanoserver:ltsc2025";
const CONTAINER: &str = "ornis-test-second-computer";
/// The network of both: a virtual switch that Docker makes for the container.
const NETWORK: &str = "ornis-test-network";
/// The adapter of this computer on that switch. The one that Docker makes has no category in Windows, so no rule for
/// a private network counts there; one that Hyper-V makes has it, as a card has.
const ADAPTER: &str = "ornis-test-lan";
const OWN: Ipv4Addr = Ipv4Addr::new(10, 98, 0, 2);
const OTHER: Ipv4Addr = Ipv4Addr::new(10, 98, 0, 3);
const PORT: u16 = Service::Accipiter.port();

fn run(program: &str, arguments: &[&str]) -> Output {
    Command::new(program).args(arguments).output().expect("installed")
}

/// What `program` writes; it has to end well.
fn said(program: &str, arguments: &[&str]) -> String {
    let output = run(program, arguments);
    let (text, errors) = (output.stdout, String::from_utf8_lossy(&output.stderr).into_owned());
    let written = String::from_utf8_lossy(&text);
    let status = output.status;
    assert!(
        status.success(),
        "{program} {arguments:?}: {status}: {written} {errors}"
    );
    String::from_utf8_lossy(&text).trim().to_owned()
}

fn shell(script: &str) -> String {
    said("powershell", &["-NoProfile", "-NonInteractive", "-Command", script])
}

/// Start Docker when the runner has not started it yet, and wait until it answers.
fn docker_answers() {
    let answers = || {
        run("docker", &["version", "--format", "{{.Server.Version}}"])
            .status
            .success()
    };
    let started = Instant::now();
    while !answers() {
        let service =
            shell("Start-Service docker -ErrorAction Continue 2>&1 | Out-String; Get-Service docker | Out-String");
        assert!(
            started.elapsed() < Duration::from_secs(120),
            "Docker answers: {service}"
        );
        std::thread::sleep(Duration::from_secs(2));
    }
}

/// The second computer, removed when the test ends.
struct Second {
    folder: PathBuf,
}

impl Drop for Second {
    fn drop(&mut self) {
        let _removed = run("docker", &["rm", "--force", CONTAINER]);
        let remove = format!("Remove-VMNetworkAdapter -ManagementOS -Name {ADAPTER}");
        let _removed = run("powershell", &["-NoProfile", "-NonInteractive", "-Command", &remove]);
        let _removed = run("docker", &["network", "rm", NETWORK]);
        let _removed = std::fs::remove_dir_all(&self.folder);
    }
}

impl Second {
    fn start() -> Self {
        let folder = std::env::temp_dir().join(format!("ornis-second-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let second = Self { folder };
        // The accounts of the container read it: the folder of temporary files is of the administrator alone.
        let place = second.folder.display().to_string();
        said("icacls", &[&place, "/grant", "*S-1-1-0:(OI)(CI)RX"]);
        // Everything is inside it: the small system has no library of the compiler.
        let program = second.folder.join("asker.exe").display().to_string();
        said(
            "rustc",
            &["--edition=2024", "-Ctarget-feature=+crt-static", "-o", &program, ASKER],
        );
        docker_answers();
        let _earlier = run("docker", &["rm", "--force", CONTAINER]);
        let volume = format!("{}:C:\\test", second.folder.display());
        let wait = ["ping", "-t", "127.0.0.1"];
        let _earlier = run("docker", &["network", "rm", NETWORK]);
        let made = [
            "network",
            "create",
            "--driver=internal",
            "--subnet=10.98.0.0/24",
            NETWORK,
        ];
        let switch = said("docker", &made);
        let (network, address) = (format!("--network={NETWORK}"), format!("--ip={OTHER}"));
        let options = [
            "run", "--detach", "--name", CONTAINER, &network, &address, "--volume", &volume, IMAGE,
        ];
        said("docker", &[&options[..], &wait[..]].concat());
        // The switch has the whole identifier of the network as its name.
        shell(&format!(
            "$ErrorActionPreference = 'Stop'
             Add-VMNetworkAdapter -ManagementOS -SwitchName '{switch}' -Name {ADAPTER}
             New-NetIPAddress -InterfaceAlias 'vEthernet ({ADAPTER})' -IPAddress {OWN} -PrefixLength 24 | Out-Null"
        ));
        second
    }

    /// The lines that the program writes there.
    fn says(&self, what: &str, value: &str) -> Vec<String> {
        let text = said(
            "docker",
            &[
                "exec",
                "--user=ContainerAdministrator",
                CONTAINER,
                r"C:\test\asker.exe",
                what,
                value,
            ],
        );
        assert!(text.ends_with("end"), "{text}");
        text.lines().map(str::to_owned).collect()
    }

    /// The addresses that it hears for `host`, each with the device that gives it.
    fn hears(&self, host: &str) -> Vec<(IpAddr, Ipv4Addr)> {
        let question = address_question(host).expect("a name");
        let digits: String = question.iter().map(|byte| format!("{byte:02x}")).collect();
        let answers = self.says("ask", &digits).into_iter().flat_map(|line| {
            let (sender, answer) = line.strip_prefix("heard ")?.split_once(' ')?;
            let two = |start| u8::from_str_radix(answer.get(start..start + 2)?, 16).ok();
            let answer: Vec<u8> = (0..answer.len()).step_by(2).filter_map(two).collect();
            Some((sender.parse::<IpAddr>().ok()?, answer))
        });
        let mut heard: Vec<(IpAddr, Ipv4Addr)> = answers
            .flat_map(|(sender, answer)| {
                answered_addresses(&answer, host)
                    .into_iter()
                    .map(move |one| (sender, one))
            })
            .collect();
        heard.dedup();
        heard
    }

    fn reaches(&self, address: Ipv4Addr) -> bool {
        self.says("reach", &format!("{address}:{PORT}"))
            .contains(&"reached".to_owned())
    }
}

/// What puts the settings of this computer back when the test ends.
struct Restored(String);

impl Drop for Restored {
    fn drop(&mut self) {
        let _restored = run("powershell", &["-NoProfile", "-NonInteractive", "-Command", &self.0]);
    }
}

/// Turn on the firewall of Windows, which this runner has turned off, as a computer of a person has it: it refuses
/// what no rule allows. No program gets a rule by itself because it listens.
fn firewall_is_on() -> Restored {
    let before = shell(
        "Get-NetFirewallProfile -PolicyStore PersistentStore | ForEach-Object {
           \"Set-NetFirewallProfile -Name $($_.Name) -Enabled $($_.Enabled) -DefaultInboundAction $($_.DefaultInboundAction) -NotifyOnListen $($_.NotifyOnListen)\"
         }",
    );
    assert_eq!(before.lines().count(), 3, "{before}");
    let restored = Restored(before);
    shell("Set-NetFirewallProfile -All -Enabled True -DefaultInboundAction Block -NotifyOnListen False");
    restored
}

/// The address of this computer on the switch, whose network is made a private one, as that of an office is. The
/// adapter is removed at the end, and its category with it.
fn own_there() -> OwnAddress {
    let alias = format!("vEthernet ({ADAPTER})");
    let state = format!(
        "$address = Get-NetIPAddress -IPAddress {OWN} -ErrorAction SilentlyContinue
         $network = Get-NetConnectionProfile | Where-Object InterfaceAlias -eq '{alias}'
         if ($network) {{ $network | Set-NetConnectionProfile -NetworkCategory Private }}
         \"$($address.AddressState) $((Get-NetConnectionProfile | Where-Object InterfaceAlias -eq '{alias}').NetworkCategory)\"
         exit 0"
    );
    let started = Instant::now();
    while shell(&state) != "Preferred Private" {
        let every = "Get-NetConnectionProfile | Out-String; Get-NetIPAddress | Format-Table | Out-String; exit 0";
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "{}: {}",
            shell(&state),
            shell(every)
        );
        std::thread::sleep(Duration::from_secs(1));
    }
    let there = SystemInterfaces.list().expect("listed");
    let has_it = |interface: &&ornis_names::Interface| interface.addresses.contains(&OWN.into());
    let there = there.iter().find(has_it).expect("an adapter with the address");
    OwnAddress {
        address: OWN,
        index: there.index,
    }
}

/// The networks and the firewall of this computer, for a failure.
fn state() -> String {
    shell(
        "Get-NetConnectionProfile | Format-Table InterfaceAlias, NetworkCategory | Out-String
         Get-NetFirewallProfile -PolicyStore ActiveStore | Format-Table Name, Enabled, DefaultInboundAction | Out-String
         exit 0",
    )
}

/// Nobody hears the names before `ornis` opens their port. Windows lets answers in for a few seconds after a program
/// sent something to every device, as the responder just did, so that silence may take a moment. Port 5353 is shared
/// (NET-5.9): a rule of another program may open it too, and then it has to be there.
fn names_are_closed(second: &Second, host: &str) {
    let started = Instant::now();
    while !second.hears(host).is_empty() {
        if started.elapsed() > Duration::from_secs(30) {
            let others = shell(
                "Get-NetFirewallPortFilter -PolicyStore ActiveStore |
                   Where-Object { $_.Protocol -in 'UDP', 'Any' -and ($_.LocalPort -contains '5353' -or $_.LocalPort -contains 'Any') } |
                   Get-NetFirewallRule |
                   Where-Object { $_.Enabled -eq 'True' -and $_.Direction -eq 'Inbound' -and $_.Action -eq 'Allow' } |
                   Where-Object { ($_ | Get-NetFirewallApplicationFilter).Program -eq 'Any' } |
                   ForEach-Object { \"$($_.Name) | $($_.DisplayName) | $($_.Profile)\" }
                 exit 0",
            );
            assert!(!others.is_empty(), "heard, and no rule opens the port: {}", state());
            return;
        }
        std::thread::sleep(Duration::from_secs(2));
    }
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
    let second = Second::start();
    let own = own_there();
    let _firewall = firewall_is_on();
    let chosen = own_address(&SystemInterfaces.list().expect("listed"));
    assert_ne!(
        chosen,
        Some(own),
        "case 2g: a virtual switch is never published by itself"
    );
    let installation = InstallationName::parse("tejidos").expect("a name");
    let host = ServiceName::new(&installation, Service::Accipiter).host();
    let served = RootServer::start((Ipv4Addr::UNSPECIFIED, PORT).into(), ServedRoot::default());
    let _served = served.expect("served");
    let question = Box::new(ResponderQuestion);
    let mut publisher = Publisher::new(&installation, Box::new(SystemResponders), question);
    publisher.follow(Some(own), false, Duration::ZERO);
    let published = Publication::On {
        address: own.address,
        published: 5,
        taken: Vec::new(),
    };
    assert_eq!(publisher.publication(), &published);
    assert!(!second.reaches(own.address), "{}", state());
    names_are_closed(&second, &host);

    let mut rules = Rules {
        firewall: WindowsFirewall::default(),
        made: Vec::new(),
    };
    let internal = ["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16"];
    rules.put(&policy(&internal, Reach::Internal));
    assert!(second.reaches(own.address), "{}", state());
    assert_eq!(second.hears(&host), [(own.address.into(), own.address)], "{}", state());

    // The port of one service is closed to every other computer, and opened again.
    rules.put(&policy(&internal, Reach::Nobody));
    assert!(!second.reaches(own.address));
    assert!(
        TcpStream::connect((own.address, PORT)).is_ok(),
        "open for this computer"
    );
    rules.put(&policy(&internal, Reach::Internal));
    assert!(second.reaches(own.address));

    // Case 8b: the network turned public, where another rule opens the port to everybody, refuses also those of
    // the ranges.
    let category = |category: &str| {
        shell(&format!(
            "Get-NetConnectionProfile | Where-Object InterfaceAlias -eq 'vEthernet ({ADAPTER})' |
               Set-NetConnectionProfile -NetworkCategory {category}"
        ))
    };
    shell(&format!(
        "New-NetFirewallRule -Name OrnisTestPublic -DisplayName public -Protocol TCP -LocalPort {PORT} | Out-Null"
    ));
    category("Public");
    let is_refused = !second.reaches(own.address);
    category("Private");
    let is_back = second.reaches(own.address);
    shell("Remove-NetFirewallRule -Name OrnisTestPublic");
    assert!(is_refused && is_back, "public: {is_refused}, private again: {is_back}");

    // Case 8b: a device outside the ranges is refused, also when another rule opens the port to everybody.
    let open = format!("New-NetFirewallRule -Name OrnisTestOther -DisplayName other -Protocol TCP -LocalPort {PORT}");
    shell(&format!("{open} | Out-Null"));
    rules.put(&policy(&["10.255.255.0/24"], Reach::Internal));
    let is_refused = !second.reaches(own.address);
    shell("Remove-NetFirewallRule -Name OrnisTestOther");
    assert!(is_refused, "the refusal wins");
}
