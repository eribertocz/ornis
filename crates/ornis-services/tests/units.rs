//! The units of systemd (PRC-2.1, PRC-5.4, PRC-6.1, PRC-7.3).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_module::{Owner, Service};
use ornis_services::unit;
use std::path::Path;
use support::{OWNER, ceyx_in, installation};

const HOST: &str = "/opt/ornis/programs/current/ornis/ornis-service-host";

/// Every service and its unit.
fn units() -> Vec<(Service, String)> {
    let installation = installation(Path::new("/"));
    let services = installation
        .services()
        .into_iter()
        .chain(ceyx_in(Path::new("/")).services());
    services
        .map(|service| {
            let text = unit(&service, Path::new(HOST), installation.layout());
            // The tests of Windows join the paths with its own separator.
            let text = if cfg!(windows) { text.replace('\\', "/") } else { text };
            (service, text)
        })
        .collect()
}

/// The unit of the service `name`.
fn unit_of(name: &str) -> String {
    let mut units = units().into_iter();
    units
        .find(|(service, _)| service.name.as_str() == name)
        .expect("a service")
        .1
}

fn values<'unit>(unit: &'unit str, key: &str) -> Vec<&'unit str> {
    let lines = unit.lines().filter_map(|line| line.split_once('='));
    lines.filter(|(name, _)| *name == key).map(|(_, value)| value).collect()
}

#[test]
fn prc_5_4_and_arc_2_4_no_unit_has_a_text_of_a_sheet_and_every_one_is_closed() {
    for (service, unit) in units() {
        assert!(
            !unit.contains("$HOME") && !unit.contains('"') && !unit.contains('%'),
            "{unit}"
        );
        for (key, value) in [("NoNewPrivileges", "yes"), ("PrivateTmp", "yes")] {
            assert_eq!(values(&unit, key), [value], "{}", service.name);
        }
        if !service.role.is_of_the_system() {
            assert_eq!(values(&unit, "ProtectSystem"), ["strict"]);
            // Only a port that Linux keeps for the system needs one: 80 of `ornis` (NET-4.5) and 443 of Ceyx, whose page has it
            // too.
            let low = if service.has_low_port {
                "CAP_NET_BIND_SERVICE"
            } else {
                ""
            };
            assert_eq!(values(&unit, "CapabilityBoundingSet"), [low]);
            assert_eq!(values(&unit, "AmbientCapabilities"), [low]);
            assert_eq!(values(&unit, "User"), [service.owner.service().as_str()]);
        }
        let run = format!("{HOST} run /opt/ornis/programs/current/services/{}.json", service.name);
        let runs_the_host = values(&unit, "ExecStart") == [run];
        assert_eq!(runs_the_host, !service.role.is_of_the_system());
    }
}

#[test]
fn prc_2_1_and_prc_7_3_the_unit_of_a_service() {
    let unit = unit_of(OWNER.service().as_str());
    let file = "/opt/ornis/programs/current/services/ornis-nucifraga.json";
    assert_eq!(values(&unit, "ExecCondition"), [format!("+{HOST} may-start {file}")]);
    assert_eq!(values(&unit, "ExecStartPost"), [format!("+{HOST} ready {file}")]);
    // It ends by itself after 2 minutes: this is for one that does not (case 3f).
    assert_eq!(values(&unit, "TimeoutStartSec"), ["180"]);
    assert_eq!(
        values(&unit, "After"),
        ["ornis-updater.service ornis-accipiter.service"]
    );
    assert_eq!(values(&unit, "Restart"), ["on-failure"]);
    assert_eq!(values(&unit, "WantedBy"), ["multi-user.target"]);
    assert_eq!(values(&unit, "SupplementaryGroups"), ["ornis-accipiter-0"]);
    let writes = values(&unit, "ReadWritePaths");
    assert!(
        writes.contains(&"-/var/lib/ornis/state/nucifraga/durable"),
        "{writes:?}"
    );
    assert!(
        writes
            .iter()
            .all(|path| path.ends_with("nucifraga") || path.contains("/nucifraga/"))
    );
}

#[test]
fn prc_6_1_and_ins_7_2_the_unit_has_the_memory_limit_of_the_service() {
    // Two services with the same need share 75 % of 8 GiB.
    let unit = unit_of(OWNER.service().as_str());
    assert_eq!(values(&unit, "MemoryMax"), [(3_u64 << 30).to_string()]);
    assert_eq!(values(&unit_of("ornis"), "MemoryMax"), Vec::<&str>::new());
}

#[test]
fn prc_6_2_the_unit_has_the_limit_of_processes_of_a_module_and_none_of_ornis() {
    for (service, unit) in units() {
        let expected = if matches!(service.owner, Owner::Module(_)) {
            vec!["1024"]
        } else {
            Vec::new()
        };
        assert_eq!(values(&unit, "TasksMax"), expected, "{}", service.name);
    }
}

#[test]
fn prc_1_1_and_prc_1_5_a_command_runs_on_demand_as_its_module_and_without_a_network() {
    let unit = unit_of("ornis-nucifraga-verify-backup");
    assert_eq!(values(&unit, "Type"), ["oneshot"]);
    assert_eq!(values(&unit, "User"), ["ornis-nucifraga"]);
    assert_eq!(values(&unit, "PrivateNetwork"), ["yes"]);
    assert_eq!(values(&unit, "TimeoutStartSec"), ["infinity"]);
    for absent in ["WantedBy", "Restart", "ExecCondition", "After"] {
        assert_eq!(values(&unit, absent), Vec::<&str>::new(), "{absent}");
    }
}

#[test]
fn prc_5_5_the_updater_settles_before_ornis_starts_and_opens_no_connection() {
    let updater = unit_of("ornis-updater");
    let program = "/opt/ornis/programs/current/ornis/ornis-updater";
    assert_eq!(values(&updater, "ExecStartPre"), [format!("-{program} settle")]);
    // It writes the firewall through `netlink`, and can make no socket of the internet (ARC-1.2, case 11).
    assert_eq!(values(&updater, "RestrictAddressFamilies"), ["AF_UNIX AF_NETLINK"]);
    assert_eq!(values(&updater, "IPAddressDeny"), ["any"]);
    // Its rules come after those that a firewall of a person loads (NET-5.9).
    let after = "nftables.service ufw.service firewalld.service";
    assert_eq!(values(&updater, "After"), [after]);
    let ornis = unit_of("ornis");
    assert_eq!(values(&ornis, "After"), ["ornis-updater.service"]);
    // Its console shows a failure of the updater, so it starts all the same.
    assert_eq!(values(&ornis, "Requires"), Vec::<&str>::new());
}

#[test]
fn prc_5_3_and_arc_1_2_case_11_the_issuing_helper_accepts_no_connection_and_its_memory_never_reaches_the_disk() {
    let unit = unit_of("ornis-issuing-helper");
    for (key, value) in [
        ("User", "ornis-issuing-helper"),
        // It connects only to the DNS server of the customer, which its own door knows (CFG-3.4).
        ("SocketBindDeny", "any"),
        ("RestrictAddressFamilies", "AF_UNIX AF_INET AF_INET6 AF_NETLINK"),
        ("LimitCORE", "0"),
        ("MemorySwapMax", "0"),
        ("RuntimeDirectory", "ornis-issuing-helper"),
        ("RuntimeDirectoryMode", "0750"),
        ("UMask", "0077"),
    ] {
        assert_eq!(values(&unit, key), [value], "{key}");
    }
    let writes = [
        "-/var/lib/ornis/secrets/issuing-helper",
        "-/var/log/ornis/issuing-helper",
    ];
    assert_eq!(values(&unit, "ReadWritePaths"), writes);
}

#[test]
fn prc_5_6_and_arc_1_2_case_11_the_backup_helper_has_no_network_and_writes_only_the_declared_places() {
    let unit = unit_of("ornis-backup-helper");
    for (key, value) in [
        (
            "ExecStart",
            "/opt/ornis/programs/current/ornis/ornis-backup-helper serve",
        ),
        ("PrivateNetwork", "yes"),
        ("RestrictAddressFamilies", "AF_UNIX"),
        ("ProtectSystem", "strict"),
        (
            "CapabilityBoundingSet",
            "CAP_CHOWN CAP_DAC_OVERRIDE CAP_DAC_READ_SEARCH CAP_FOWNER CAP_FSETID",
        ),
        ("LimitCORE", "0"),
        ("LimitNOFILE", "4096"),
        ("MemoryMax", "512M"),
        ("MemorySwapMax", "0"),
        ("RuntimeDirectory", "ornis-backup-helper"),
        ("UMask", "0077"),
    ] {
        assert_eq!(values(&unit, key), [value], "{key}");
    }
    // The declared places, and neither the programs, the staging folder nor what the updater keeps.
    let writes = [
        "-/var/lib/ornis/secrets",
        "-/var/lib/ornis/state",
        "-/etc/ornis",
        "-/var/lib/ornis/exchange",
    ];
    assert_eq!(values(&unit, "ReadWritePaths"), writes);
    assert_eq!(values(&unit, "User"), Vec::<&str>::new(), "it is of the system");
}

#[test]
fn net_4_7_the_unit_of_the_page_sees_only_its_three_files_and_ends_before_ceyx_starts() {
    let page = unit_of("ornis-ceyx-pause-page");
    for (key, value) in [
        ("User", "ornis-ceyx"),
        (
            "TemporaryFileSystem",
            "/etc/ornis:ro /var/lib/ornis:ro /var/log/ornis:ro",
        ),
        ("SocketBindDeny", "any"),
        ("SocketBindAllow", "ipv4:tcp:443"),
        ("RestrictAddressFamilies", "AF_INET"),
        ("LimitCORE", "0"),
        ("MemorySwapMax", "0"),
        ("Restart", "on-failure"),
    ] {
        assert_eq!(values(&page, key), [value], "{key}");
    }
    let secrets = "/var/lib/ornis/secrets/ceyx";
    let opened = [
        format!("-{secrets}/server.tls.certificate"),
        format!("-{secrets}/server.tls.key"),
        "-/etc/ornis/ceyx/pause-page.json".to_owned(),
    ];
    assert_eq!(values(&page, "BindReadOnlyPaths"), opened);
    // Nothing starts it with the computer, and it writes nothing.
    for absent in ["ReadWritePaths", "WantedBy", "SupplementaryGroups"] {
        assert_eq!(values(&page, absent), Vec::<&str>::new(), "{absent}");
    }
    let ceyx = unit_of("ornis-ceyx");
    assert_eq!(values(&ceyx, "Conflicts"), ["ornis-ceyx-pause-page.service"]);
    assert!(values(&ceyx, "After").contains(&"ornis-ceyx-pause-page.service"));
    assert_eq!(
        values(&unit_of(OWNER.service().as_str()), "Conflicts"),
        Vec::<&str>::new()
    );
}

/// The exposure that `systemd-analyze` gives to `unit`, in tenths, or `None` without that program.
#[cfg(target_os = "linux")]
fn exposure(folder: &Path, name: &str, unit: &str) -> Option<bool> {
    let file = folder.join(format!("{name}.service"));
    std::fs::write(&file, unit).expect("written");
    // 4.0 is the end of what it calls "OK".
    let arguments = ["security", "--offline=true", "--no-pager", "--threshold=40"];
    let output = std::process::Command::new("/usr/bin/systemd-analyze")
        .args(arguments)
        .arg(&file)
        .output();
    let output = output.ok()?;
    Some(output.status.success())
}

#[test]
#[cfg(target_os = "linux")]
fn prc_5_4_no_unit_has_an_exposure_above_ok() {
    let folder = std::env::temp_dir().join(format!("ornis-units-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let units = units();
    let found: Vec<_> = units
        .iter()
        .map(|(service, unit)| (service.name.as_str(), exposure(&folder, service.name.as_str(), unit)))
        .collect();
    std::fs::remove_dir_all(&folder).expect("removed");
    let expected: Vec<_> = units
        .iter()
        .map(|(service, _)| (service.name.as_str(), Some(true)))
        .collect();
    assert_eq!(found, expected);
}
