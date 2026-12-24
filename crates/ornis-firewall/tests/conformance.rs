//! The suite that every firewall passes, the one of the tests included (ARC-2.2). The real ones run with
//! `just system`, that of Linux in an invented computer with a second one beside it.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use std::sync::Arc;

use ornis_firewall::{HostFirewall, Made, Policy, Port, Ranges, Reach, SimulatedFirewall, Transport};

fn port(number: u16, reach: Reach) -> Port {
    let transport = if number == 5353 { Transport::Udp } else { Transport::Tcp };
    Port {
        transport,
        number,
        reach,
    }
}

fn policy(ports: &[(u16, Reach)]) -> Policy {
    Policy {
        ranges: Ranges::parse(["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16", "fc00::/7"]).expect("private"),
        ports: ports.iter().map(|(number, reach)| port(*number, *reach)).collect(),
    }
}

/// Plan, record and apply `policy`, as the updater does.
fn put(firewall: &dyn HostFirewall, policy: &Policy, recorded: &mut Vec<Made>) {
    let plan = firewall.plan(policy, recorded).expect("planned");
    firewall.apply(policy, &plan, recorded).expect("applied");
    *recorded = plan;
}

/// What every firewall does. `others` gives the rules that are not of `ornis`.
fn it_conforms(firewall: &dyn HostFirewall, others: &dyn Fn() -> String) {
    let before = others();
    let all = policy(&[(80, Reach::Internal), (443, Reach::Internal), (5353, Reach::Internal)]);
    let mut recorded = Vec::new();
    assert_eq!(firewall.is_in_force(&all, &recorded), Ok(false));
    for _ in 0..2 {
        put(firewall, &all, &mut recorded);
        assert!(!recorded.is_empty());
        assert_eq!(firewall.is_in_force(&all, &recorded), Ok(true));
    }
    // One service is closed and opened again: nothing of the others changes.
    let closed = policy(&[(80, Reach::Internal), (443, Reach::Nobody), (5353, Reach::Internal)]);
    put(firewall, &closed, &mut recorded);
    assert_eq!(firewall.is_in_force(&closed, &recorded), Ok(true));
    assert_eq!(firewall.is_in_force(&all, &recorded), Ok(false));
    put(firewall, &all, &mut recorded);
    // Fewer ports, and then none.
    put(firewall, &policy(&[(443, Reach::Internal)]), &mut recorded);
    for _ in 0..2 {
        assert_eq!(firewall.remove(&recorded), Ok(()));
    }
    assert_eq!(firewall.is_in_force(&all, &[]), Ok(false));
    assert_eq!(others(), before, "undone, everything is as before");
}

#[test]
fn arc_2_2_case_4_the_simulated_firewall_conforms() {
    let firewall = SimulatedFirewall::default();
    firewall.take("of another program");
    firewall.take("Ornis-tcp-443");
    it_conforms(&firewall, &|| firewall.rules().join("\n"));
}

#[test]
fn net_5_1_case_8_case_9_and_prc_7_8_who_reaches_each_port() {
    let firewall = SimulatedFirewall::default();
    let mut recorded = Vec::new();
    let exposed = policy(&[(443, Reach::Everybody), (7443, Reach::Internal), (9443, Reach::Nobody)]);
    put(&firewall, &exposed, &mut recorded);
    let (near, far) = (
        "192.168.1.7".parse().expect("an address"),
        "8.8.8.8".parse().expect("an address"),
    );
    let lets_in = |from, port| firewall.lets_in(from, Transport::Tcp, port);
    assert_eq!((lets_in(near, 443), lets_in(far, 443)), (Some(true), Some(true)));
    // The console stays internal, also when the installation is open to the internet.
    assert_eq!((lets_in(near, 7443), lets_in(far, 7443)), (Some(true), Some(false)));
    assert_eq!((lets_in(near, 9443), lets_in(far, 9443)), (Some(false), Some(false)));
    assert_eq!(lets_in(far, 22), None, "a port of another program");
}

#[test]
fn net_5_9_case_8c_a_change_that_is_cut_anywhere_never_leaves_the_port_open() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let left = Arc::new(AtomicUsize::new(usize::MAX));
    let counted = left.clone();
    // After so many changes the power goes: nothing more is done.
    let gate = Arc::new(move |change: &mut dyn FnMut()| {
        let is_on = counted.try_update(Ordering::Relaxed, Ordering::Relaxed, |left| left.checked_sub(1));
        if is_on.is_ok() {
            change();
        }
        is_on.is_ok()
    });
    let far = "8.8.8.8".parse().expect("an address");
    let [first, second] = [Reach::Internal, Reach::Nobody].map(|reach| policy(&[(80, Reach::Internal), (443, reach)]));
    for (from, to) in [(&first, &second), (&second, &first), (&first, &first)] {
        for cut in 0..=6 {
            left.store(usize::MAX, Ordering::Relaxed);
            let firewall = SimulatedFirewall::new(gate.clone());
            // Another rule of the computer opens both ports to everybody.
            firewall.open(80);
            firewall.open(443);
            let mut recorded = Vec::new();
            put(&firewall, from, &mut recorded);
            let plan = firewall.plan(to, &recorded).expect("planned");
            assert!(plan.iter().all(|made| !recorded.contains(made)), "a new name for each");
            left.store(cut, Ordering::Relaxed);
            let applied = firewall.apply(to, &plan, &recorded);
            for port in [80, 443] {
                let is_open = firewall.lets_in(far, Transport::Tcp, port);
                assert_eq!(is_open, Some(false), "{port} after {cut} changes: {applied:?}");
            }
        }
    }
}

#[test]
fn net_5_1_case_13_only_private_ranges_are_added() {
    for wrong in [
        "0.0.0.0/0",
        "::/0",
        "8.8.8.0/24",
        "10.0.0.0/7",
        "172.16.0.0/11",
        "192.0.0.0/8",
        "fc00::/6",
        "2001:db8::/32",
        "100.64.0.0/9",
        "::ffff:8.8.8.0/120",
        "192.168.1.1/24",
        "192.168.1.0",
        "192.168.1.0/33",
        "192.168.1.0/24; drop",
        "",
    ] {
        let refused = Ranges::parse(["10.0.0.0/8", wrong]).expect_err(wrong);
        assert_eq!((refused.code(), refused.0.as_str()), ("ORN_NET_RANGE_PUBLIC", wrong));
    }
    let ranges = Ranges::parse(["192.168.7.0/24", "192.168.0.0/16", "100.100.0.0/16", "fd00::/8"]).expect("private");
    let ranges: Vec<String> = ranges.all().iter().map(ToString::to_string).collect();
    // A range inside another says nothing more; loopback and link-local are always there.
    let expected = [
        "100.100.0.0/16",
        "127.0.0.0/8",
        "169.254.0.0/16",
        "192.168.0.0/16",
        "::1/128",
        "fd00::/8",
        "fe80::/10",
    ];
    assert_eq!(ranges, expected);
}

#[cfg(target_os = "linux")]
#[path = "../../../tests/network/computers.rs"]
mod computers;

#[cfg(target_os = "linux")]
mod linux {
    use super::computers::{ADAPTER, Computers, OWN, OWN_PUBLIC, alone, ip};
    use super::*;
    use ornis_firewall::{FirewallError, LinuxFirewall};
    use std::net::TcpListener;
    use std::process::{Child, Command};
    use std::time::Duration;

    /// The ports with a listener in the first computer: three of the installation and one of another.
    const PORTS: [u16; 4] = [80, 443, 7443, 2222];

    fn tool(program: &str, arguments: &[&str]) -> String {
        let mut command = Command::new(program);
        let path = "/usr/sbin:/usr/bin:/sbin:/bin";
        let output = command.args(arguments).env("LC_ALL", "C").env("PATH", path).output();
        let output = output.expect("ran");
        assert!(
            output.status.success(),
            "{program} {arguments:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).expect("text")
    }

    fn listen() -> Vec<TcpListener> {
        let ports = PORTS.iter();
        ports
            .map(|port| TcpListener::bind(("0.0.0.0", *port)).expect("a free port"))
            .collect()
    }

    /// Every rule that the kernel has.
    fn kernel() -> String {
        tool("nft", &["list", "ruleset"])
    }

    /// What the second computer reaches in the order of [`PORTS`], from a private and from a public address.
    fn reached(computers: &Computers) -> [[bool; 4]; 2] {
        std::thread::scope(|scope| {
            let tries = [OWN, OWN_PUBLIC]
                .map(|address| PORTS.map(|port| scope.spawn(move || computers.arrives(address, port))));
            tries.map(|tries| tries.map(|tried| tried.join().expect("tried")))
        })
    }

    /// The policies that a second computer tries, and what is left when they are removed.
    fn a_second_computer_tries(computers: &Computers, others: &dyn Fn() -> String, another: bool) {
        let _listeners = listen();
        let (firewall, mut recorded, before) = (LinuxFirewall::default(), Vec::new(), others());
        let of = |ceyx| policy(&[(80, Reach::Internal), (443, ceyx), (7443, Reach::Internal)]);
        // Port 2222 is of another program: whatever it was, it stays.
        for (ceyx, near, far) in [
            (
                Reach::Internal,
                [true, true, true, another],
                [false, false, false, another],
            ),
            (
                Reach::Nobody,
                [true, false, true, another],
                [false, false, false, another],
            ),
            (
                Reach::Everybody,
                [true, true, true, another],
                [false, true, false, another],
            ),
            (
                Reach::Internal,
                [true, true, true, another],
                [false, false, false, another],
            ),
        ] {
            put(&firewall, &of(ceyx), &mut recorded);
            assert_eq!(reached(computers), [near, far], "{ceyx:?}");
            // This computer always reaches its own address (PRC-7.8).
            assert!(std::net::TcpStream::connect((OWN, 443)).is_ok(), "{ceyx:?}");
        }
        firewall.remove(&recorded).expect("removed");
        assert_eq!(others(), before);
    }

    #[test]
    #[ignore = "it makes network namespaces: `just system` runs it"]
    fn net_5_9_case_8b_and_net_5_1_case_8_nftables_with_a_second_computer() {
        let test = "linux::net_5_9_case_8b_and_net_5_1_case_8_nftables_with_a_second_computer";
        let Some(computers) = alone(test) else { return };
        it_conforms(&LinuxFirewall::default(), &kernel);
        a_second_computer_tries(&computers, &kernel, true);
        // Case 16: nothing is left, and a table of another with the same name is not taken.
        assert_eq!(kernel(), "");
        tool("nft", &["add", "table", "inet", "ornis"]);
        let refused = LinuxFirewall::default().plan(&policy(&[(443, Reach::Internal)]), &[]);
        assert_eq!(refused, Err(FirewallError::Taken));
        // Something that removed the table is found, and an uninstallation without one ends well.
        tool("nft", &["flush", "ruleset"]);
        let (firewall, mut recorded) = (LinuxFirewall::default(), Vec::new());
        let wanted = policy(&[(443, Reach::Internal)]);
        put(&firewall, &wanted, &mut recorded);
        tool("nft", &["flush", "ruleset"]);
        assert_eq!(firewall.is_in_force(&wanted, &recorded), Ok(false));
        assert_eq!(firewall.remove(&recorded), Ok(()));
        // A table of a person that refuses by itself is told, and never changed (INS-5.2).
        assert_eq!(firewall.others_refuse(&wanted), Ok(Some(false)));
        let own = "add table inet mine; add chain inet mine in { type filter hook input priority 0; policy drop; }";
        tool("nft", &[own]);
        assert_eq!(firewall.others_refuse(&wanted), Ok(Some(true)));
        tool("nft", &["add rule inet mine in tcp dport 443 accept"]);
        assert_eq!(firewall.others_refuse(&wanted), Ok(Some(false)), "the person opened it");
        tool("nft", &["flush", "ruleset"]);
        // `iptables` by hand, without `ufw`.
        tool("iptables", &["-A", "INPUT", "-j", "DROP"]);
        assert_eq!(firewall.others_refuse(&wanted), Ok(Some(true)));
    }

    #[test]
    #[ignore = "it makes network namespaces: `just system` runs it"]
    fn net_5_9_case_8b_ufw_lets_the_same_devices_through_and_keeps_the_rules_of_a_person() {
        let test = "linux::net_5_9_case_8b_ufw_lets_the_same_devices_through_and_keeps_the_rules_of_a_person";
        let Some(computers) = alone(test) else { return };
        let ufw = |line: &str| tool("ufw", &line.split(' ').collect::<Vec<_>>());
        ufw("--force enable");
        // The rule of a person that is equal to one of `ornis`, one that is the opposite, and one of another.
        ufw("allow from 192.168.0.0/16 to any port 80,443,7443 proto tcp");
        ufw("deny from 172.16.0.0/12 to any port 80,443,7443 proto tcp");
        ufw("allow 5432/tcp comment Ornis");
        // Case 8b: a person opened the port to everybody, and the ranges alone arrive.
        ufw("allow 443/tcp");
        let settings = || {
            ["user.rules", "user6.rules"]
                .map(|name| read(&format!("/etc/ufw/{name}")))
                .concat()
        };
        a_second_computer_tries(&computers, &settings, false);
        // Turned off meanwhile, its rules are removed all the same.
        let (firewall, mut recorded, before) = (LinuxFirewall::default(), Vec::new(), settings());
        put(&firewall, &policy(&[(443, Reach::Internal)]), &mut recorded);
        assert_ne!(settings(), before);
        ufw("disable");
        firewall.remove(&recorded).expect("removed");
        assert_eq!(settings(), before);
    }

    fn read(path: &str) -> String {
        std::fs::read_to_string(path).expect("readable")
    }

    /// The bus and the daemon of `firewalld`, ended with the test.
    struct Daemons(Vec<Child>);

    impl Drop for Daemons {
        fn drop(&mut self) {
            for daemon in &mut self.0 {
                let _ended = daemon.kill().and_then(|()| daemon.wait());
            }
        }
    }

    fn start_firewalld() -> Daemons {
        std::fs::create_dir_all("/run/dbus").expect("a folder");
        let start = |program: &str, arguments: &[&str]| {
            let path = "/usr/sbin:/usr/bin:/sbin:/bin";
            let command = Command::new(program).args(arguments).env("PATH", path).spawn();
            command.expect("started")
        };
        let mut daemons = Daemons(vec![start("dbus-daemon", &["--system", "--nofork", "--nopidfile"])]);
        until(|| std::path::Path::new("/run/dbus/system_bus_socket").exists());
        daemons.0.push(start("/usr/sbin/firewalld", &["--nofork", "--nopid"]));
        until(|| {
            let state = Command::new("firewall-cmd").arg("--state").output();
            state.is_ok_and(|output| output.status.success())
        });
        daemons
    }

    fn until(done: impl Fn() -> bool) {
        for _ in 0..300 {
            if done() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        unreachable!("it never happens");
    }

    #[test]
    #[ignore = "it makes network namespaces: `just system` runs it"]
    fn net_5_9_case_8b_firewalld_lets_the_same_devices_through_and_is_left_as_it_was() {
        let test = "linux::net_5_9_case_8b_firewalld_lets_the_same_devices_through_and_is_left_as_it_was";
        let Some(computers) = alone(test) else { return };
        let daemons = start_firewalld();
        let firewalld = |line: &str| tool("firewall-cmd", &line.split(' ').collect::<Vec<_>>());
        let of_a_person = r#"--add-rich-rule=rule family="ipv4" source address="192.168.0.0/16" port port="443" protocol="tcp" accept"#;
        tool("firewall-cmd", &["--zone=home", of_a_person]);
        // Case 8b: a person opened the port to everybody, and the ranges alone arrive.
        firewalld("--zone=home --add-port=443/tcp");
        firewalld(&format!("--zone=home --change-interface={ADAPTER}"));
        let zones = || {
            let names = std::fs::read_dir("/etc/firewalld/zones").expect("readable").flatten();
            let mut names: Vec<_> = names.map(|entry| entry.file_name()).collect();
            names.sort();
            format!("{names:?}{}", firewalld("--list-all-zones"))
        };
        a_second_computer_tries(&computers, &zones, false);
        // Stopped meanwhile, its rules for the next start are removed too.
        let (firewall, mut recorded) = (LinuxFirewall::default(), Vec::new());
        put(&firewall, &policy(&[(443, Reach::Internal)]), &mut recorded);
        drop(daemons);
        ip(&format!("link set {ADAPTER} up"));
        firewall.remove(&recorded).expect("removed");
        let left: Vec<_> = std::fs::read_dir("/etc/firewalld/zones")
            .expect("readable")
            .flatten()
            .collect();
        assert!(left.is_empty(), "{left:?}");
    }

    /// The power goes after so many changes of the tools of the firewall: each is behind a program that counts what
    /// it changes, and does nothing more once that is over. The computer of the test has its own places for them.
    struct Cuts;

    impl Cuts {
        /// Where the real tools are kept, and what is left to do.
        const REAL: &str = "/run/real-tools";
        const LEFT: &str = "/run/changes-left";

        fn of(tools: &[&str]) -> Self {
            std::fs::create_dir_all(Self::REAL).expect("a folder");
            for path in tools {
                let name = path.rsplit('/').next().expect("a name");
                let (real, counted) = (format!("{}/{name}", Self::REAL), format!("/run/counted-{name}"));
                tool("cp", &[path, &real]);
                let script = format!(
                    "#!/bin/sh\nleft=$(cat {left})\n[ \"$left\" -gt 0 ] || exit 1\ncase \" $* \" in\n  \
                     *' -f '*|*--add-*|*--remove-*|*--load-*|*' allow '*|*' delete '*) echo $((left - 1)) > {left};;\n\
                     esac\nexec {real} \"$@\"\n",
                    left = Self::LEFT
                );
                std::fs::write(&counted, script).expect("written");
                tool("chmod", &["755", &counted]);
                tool("mount", &["--bind", &counted, path]);
            }
            Self.after(1_000_000);
            Self
        }

        fn after(&self, changes: u32) {
            std::fs::write(Self::LEFT, changes.to_string()).expect("written");
        }
    }

    /// Case 8c: whatever step a change is cut after, a port that a person opened to everybody stays refused to a public
    /// address, and the same change again ends it. How many cuts there were.
    fn no_cut_opens_a_port(computers: &Computers, cuts: &Cuts) -> u32 {
        let _listeners = listen();
        let (firewall, mut recorded, mut tried) = (LinuxFirewall::default(), Vec::new(), 0);
        let of = |ceyx| policy(&[(80, Reach::Internal), (443, ceyx), (7443, Reach::Internal)]);
        for (from, to) in [(Reach::Internal, Reach::Nobody), (Reach::Everybody, Reach::Internal)] {
            for changes in 0.. {
                put(&firewall, &of(from), &mut recorded);
                let plan = firewall.plan(&of(to), &recorded).expect("planned");
                cuts.after(changes);
                let ended = firewall.apply(&of(to), &plan, &recorded).is_ok();
                cuts.after(1_000_000);
                let far = [80, 7443].map(|port| computers.arrives(OWN_PUBLIC, port));
                assert_eq!(far, [false; 2], "{to:?} after {changes} changes");
                if from == Reach::Internal {
                    assert!(!computers.arrives(OWN_PUBLIC, 443), "{to:?} after {changes} changes");
                }
                // As the updater records it before the change: both what was there and what comes.
                recorded.extend(
                    plan.into_iter()
                        .filter(|made| !recorded.contains(made))
                        .collect::<Vec<_>>(),
                );
                put(&firewall, &of(to), &mut recorded);
                let near = [443, 7443].map(|port| computers.arrives(OWN, port));
                assert_eq!(near, [to != Reach::Nobody, true], "{to:?} again");
                if ended {
                    break;
                }
                tried += 1;
            }
        }
        firewall.remove(&recorded).expect("removed");
        tried
    }

    #[test]
    #[ignore = "it makes network namespaces: `just system` runs it"]
    fn net_5_9_case_8c_no_cut_opens_a_port_with_nftables() {
        let test = "linux::net_5_9_case_8c_no_cut_opens_a_port_with_nftables";
        let Some(computers) = alone(test) else { return };
        // The table is replaced in one step: for each of the two changes, a cut before it and one after it.
        assert_eq!(no_cut_opens_a_port(&computers, &Cuts::of(&["/usr/sbin/nft"])), 4);
        assert_eq!(kernel(), "");
    }

    #[test]
    #[ignore = "it makes network namespaces: `just system` runs it"]
    fn net_5_9_case_8c_no_cut_opens_a_port_with_ufw() {
        let test = "linux::net_5_9_case_8c_no_cut_opens_a_port_with_ufw";
        let Some(computers) = alone(test) else { return };
        tool("ufw", &["--force", "enable"]);
        for port in ["80/tcp", "443/tcp", "7443/tcp"] {
            tool("ufw", &["allow", port]);
        }
        let cuts = Cuts::of(&["/usr/sbin/nft", "/usr/sbin/ufw"]);
        assert!(
            no_cut_opens_a_port(&computers, &cuts) > 2,
            "also between the rules of ufw"
        );
    }

    #[test]
    #[ignore = "it makes network namespaces: `just system` runs it"]
    fn net_5_9_case_8c_no_cut_opens_a_port_with_firewalld() {
        let test = "linux::net_5_9_case_8c_no_cut_opens_a_port_with_firewalld";
        let Some(computers) = alone(test) else { return };
        let _daemons = start_firewalld();
        tool(
            "firewall-cmd",
            &["--zone=public", &format!("--change-interface={ADAPTER}")],
        );
        for port in ["80/tcp", "443/tcp", "7443/tcp"] {
            tool("firewall-cmd", &["--zone=public", &format!("--add-port={port}")]);
        }
        let cuts = Cuts::of(&["/usr/sbin/nft", "/usr/bin/firewall-cmd"]);
        assert!(
            no_cut_opens_a_port(&computers, &cuts) > 2,
            "also between the rules of firewalld"
        );
    }

    #[test]
    #[ignore = "it makes network namespaces: `just system` runs it"]
    fn net_5_9_case_8d_a_zone_that_a_person_deleted_stops_neither_a_change_nor_the_uninstallation() {
        let test = "linux::net_5_9_case_8d_a_zone_that_a_person_deleted_stops_neither_a_change_nor_the_uninstallation";
        let Some(computers) = alone(test) else { return };
        let _daemons = start_firewalld();
        let firewalld = |line: &str| tool("firewall-cmd", &line.split(' ').collect::<Vec<_>>());
        for line in ["--permanent --new-zone=mine", "--reload"] {
            firewalld(line);
        }
        firewalld(&format!("--zone=mine --change-interface={ADAPTER}"));
        let (firewall, mut recorded) = (LinuxFirewall::default(), Vec::new());
        let of = |ceyx| policy(&[(80, Reach::Internal), (443, ceyx), (7443, Reach::Internal)]);
        put(&firewall, &of(Reach::Internal), &mut recorded);
        let _listeners = listen();
        assert_eq!(reached(&computers)[0], [true, true, true, false]);
        // For the next start only, and then now too.
        firewalld("--permanent --delete-zone=mine");
        put(&firewall, &of(Reach::Nobody), &mut recorded);
        assert_eq!(reached(&computers)[0], [true, false, true, false]);
        firewalld("--reload");
        firewalld(&format!("--zone=public --change-interface={ADAPTER}"));
        assert_eq!(firewall.is_in_force(&of(Reach::Nobody), &recorded), Ok(false));
        put(&firewall, &of(Reach::Internal), &mut recorded);
        // The refusal of public addresses was there all the time.
        assert_eq!(reached(&computers), [[true, true, true, false], [false; 4]]);
        firewall.remove(&recorded).expect("removed");
        assert!(!kernel().contains("inet ornis"));
    }
}

#[cfg(windows)]
mod windows {
    use super::*;
    use ornis_firewall::WindowsFirewall;

    #[test]
    #[ignore = "it changes the firewall of this computer: `just system` runs it"]
    fn arc_2_2_case_4_and_case_16_the_firewall_of_windows() {
        let rules = || format!("{:?}", ornis_windows::firewall_rules().expect("readable"));
        it_conforms(&WindowsFirewall::default(), &rules);
    }

    #[test]
    #[ignore = "it changes the firewall of this computer: `just system` runs it"]
    fn net_5_9_case_8c_a_refusal_is_there_at_every_moment_of_a_change() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let (firewall, mut recorded) = (WindowsFirewall::default(), Vec::new());
        let of = |reach| policy(&[(9443, reach)]);
        put(&firewall, &of(Reach::Internal), &mut recorded);
        let is_over = AtomicBool::new(false);
        let (looks, without) = std::thread::scope(|scope| {
            // Another program looks at the rules all the time.
            let watched = scope.spawn(|| {
                let (mut looks, mut without) = (0, 0);
                while !is_over.load(Ordering::Relaxed) {
                    let rules = ornis_windows::firewall_rules().expect("readable");
                    let mut own = rules
                        .iter()
                        .filter(|(name, _)| name.starts_with("Ornis-tcp-9443-refuse"));
                    without += usize::from(!own.any(|(_, rule)| rule.contains("Action=Block|Active=TRUE")));
                    looks += 1;
                }
                (looks, without)
            });
            for reach in [Reach::Nobody, Reach::Internal, Reach::Internal] {
                put(&firewall, &of(reach), &mut recorded);
            }
            is_over.store(true, Ordering::Relaxed);
            watched.join().expect("looked")
        });
        firewall.remove(&recorded).expect("removed");
        assert!(looks > 100, "{looks}");
        assert_eq!(without, 0, "of {looks}");
    }
}
