//! The service, the permissions and the firewall (PRT-2.7, PRT-2.8, PRT-2.10), and the authority
//! across runs (PRT-3.5, PRT-3.6).
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

mod support;

use ornis_clock::FixedClock;
use ornis_names::InstallationName;
use ornis_practical_test::authority_files::{INSTALLATION_FILE, INTERMEDIATE_KEY_FILE, authority_of};
use ornis_practical_test::candidate::CandidateName;
use ornis_practical_test::firewall::{Protocol, Rule, add_rule_arguments, delete_rule_arguments, test_rules};
use ornis_practical_test::system_programs::{NETSH, TASKKILL, system_program_in};
use std::ffi::OsString;
use std::path::Path;
use support::TemporaryFolder;

fn installation(name: &str) -> InstallationName {
    InstallationName::parse(name).expect("a name")
}

fn clock() -> FixedClock {
    FixedClock::at_unix_seconds(1_800_000_000)
}

#[test]
fn prt_3_5_a_second_start_reuses_the_same_authority_and_never_writes_the_root_key() {
    let folder = TemporaryFolder::new("prt-3-5");
    let first = authority_of(folder.path(), &installation("office"), &clock()).expect("a new authority");
    let second = authority_of(folder.path(), &installation("office"), &clock()).expect("the same authority");
    assert_eq!(second.root, first.root);
    assert_eq!(second.intermediate.certificate(), first.intermediate.certificate());
    assert!(!first.changed_address && !second.changed_address);
    let keys: Vec<_> = folder
        .files()
        .into_iter()
        .filter(|(_, bytes)| String::from_utf8_lossy(bytes).contains("PRIVATE KEY"))
        .map(|(path, _)| path)
        .collect();
    assert_eq!(keys, vec![folder.path().join(INTERMEDIATE_KEY_FILE)]);
    assert_eq!(
        std::fs::read_to_string(folder.path().join(INSTALLATION_FILE)).expect("the installation"),
        "office"
    );
}

#[test]
fn prt_3_6_another_installation_replaces_the_authority() {
    let folder = TemporaryFolder::new("prt-3-6");
    let first = authority_of(folder.path(), &installation("office"), &clock()).expect("a new authority");
    let moved = authority_of(folder.path(), &installation("store"), &clock()).expect("another authority");
    assert!(moved.changed_address);
    assert_ne!(moved.root, first.root);
    assert_eq!(
        std::fs::read_to_string(folder.path().join(INSTALLATION_FILE)).expect("the installation"),
        "store"
    );
    assert!(moved.intermediate.issue_leaf("store-id.local", &clock()).is_ok());
    assert!(moved.intermediate.issue_leaf("office-id.local", &clock()).is_err());
}

#[cfg(unix)]
fn mode(path: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).expect("metadata").permissions().mode() & 0o777
}

#[cfg(unix)]
#[test]
fn prt_2_8_folders_are_0700_keys_and_secrets_0600_and_the_program_0755() {
    use ornis_practical_test::candidate::CandidateName;
    use ornis_practical_test::candidate_file::create_folders;
    use ornis_practical_test::layout::{Layout, System};
    use ornis_practical_test::permissions::{PROGRAM_MODE, restrict};
    use ornis_practical_test::randomness::FixedRandomness;
    use ornis_practical_test::secrets::ensure_secrets;
    let folder = TemporaryFolder::new("prt-2-8");
    let layout = Layout::new(System::Linux, folder.path().join("data"), CandidateName::PocketId);
    create_folders(&layout).expect("the folders");
    let _authority = authority_of(&layout.authority(), &installation("office"), &clock()).expect("an authority");
    let _key = ensure_secrets(&layout.credentials(), &FixedRandomness(3)).expect("the secrets");
    let program = layout.program("candidate");
    std::fs::write(&program, b"program").expect("a program");
    restrict(&program, PROGRAM_MODE).expect("its mode");
    for path in [layout.data().to_path_buf(), layout.authority(), layout.files()] {
        assert_eq!(mode(&path), 0o700, "{}", path.display());
    }
    for (path, _) in folder.files() {
        let expected = if path == program { 0o755 } else { 0o600 };
        assert_eq!(mode(&path), expected, "{}", path.display());
    }
}

#[test]
fn prt_3_2_the_secrets_are_made_once_32_bytes_and_64_hexadecimal_characters() {
    use ornis_practical_test::layout::{ADMINISTRATION_KEY_FILE, ENCRYPTION_KEY_FILE};
    use ornis_practical_test::randomness::FixedRandomness;
    use ornis_practical_test::secrets::ensure_secrets;
    let folder = TemporaryFolder::new("prt-3-2-secrets");
    let key = ensure_secrets(folder.path(), &FixedRandomness(0xAB)).expect("the secrets");
    assert_eq!(key.expose(), "ab".repeat(32));
    assert_eq!(
        std::fs::read(folder.path().join(ENCRYPTION_KEY_FILE)).expect("the key"),
        vec![0xAB; 32]
    );
    let again = ensure_secrets(folder.path(), &FixedRandomness(0x01)).expect("the same secrets");
    assert_eq!(again, key);
    assert_eq!(
        std::fs::read(folder.path().join(ADMINISTRATION_KEY_FILE)).expect("the key"),
        "ab".repeat(32).into_bytes()
    );
    assert_eq!(format!("{key:?}"), "AdministrationKey(..)");
}

#[test]
fn prt_2_10_the_firewall_rules_are_inbound_for_the_private_profile_of_one_program() {
    let rule = Rule {
        name: "ornis-practical-test-pocket-id".to_owned(),
        protocol: Protocol::Tcp,
        ports: "8443",
        program: Path::new("C:\\data\\pocket-id.exe"),
    };
    let arguments = add_rule_arguments(&rule);
    assert_eq!(
        arguments,
        [
            "advfirewall",
            "firewall",
            "add",
            "rule",
            "name=ornis-practical-test-pocket-id",
            "dir=in",
            "action=allow",
            "protocol=TCP",
            "localport=8443",
            "program=C:\\data\\pocket-id.exe",
            "profile=private",
        ]
    );
    assert_eq!(
        delete_rule_arguments("ornis-practical-test"),
        ["advfirewall", "firewall", "delete", "rule", "name=ornis-practical-test"]
    );
}

#[test]
fn prt_2_10_the_rule_of_the_names_is_udp_5353_of_the_program_start_runs_from() {
    let rules = test_rules(
        CandidateName::PocketId,
        Path::new("C:\\data\\pocket-id.exe"),
        Path::new("C:\\test\\ornis-practical-test.exe"),
    );
    let names = rules
        .iter()
        .find(|rule| rule.name == "ornis-practical-test-names")
        .expect("the rule of the names");
    let arguments = add_rule_arguments(names);
    for expected in [
        "protocol=UDP",
        "localport=5353",
        "program=C:\\test\\ornis-practical-test.exe",
        "profile=private",
    ] {
        assert!(arguments.iter().any(|argument| argument == expected), "{arguments:?}");
    }
}

#[test]
fn prt_2_10_netsh_and_prt_2_4_taskkill_start_by_their_full_path_under_system_root() {
    let root = Some(OsString::from("C:\\Windows"));
    for program in [NETSH, TASKKILL] {
        assert_eq!(
            system_program_in(root.clone(), program),
            Some(Path::new("C:\\Windows").join("System32").join(program))
        );
        assert_eq!(system_program_in(None, program), None);
        assert_eq!(system_program_in(Some(OsString::new()), program), None);
    }
    assert_eq!((NETSH, TASKKILL), ("netsh.exe", "taskkill.exe"));
}

#[cfg(not(windows))]
#[test]
fn prt_2_7_the_candidate_runs_as_a_transient_unit_with_a_dynamic_user_and_its_credentials() {
    use ornis_practical_test::candidate::CandidateName;
    use ornis_practical_test::layout::{Layout, System};
    use ornis_practical_test::service::ServiceSpec;
    use ornis_practical_test::service::linux::systemd_run_arguments;
    use std::collections::BTreeMap;
    let layout = Layout::new(
        System::Linux,
        "/var/lib/ornis-practical-test".into(),
        CandidateName::PocketId,
    );
    let spec = ServiceSpec {
        candidate: CandidateName::PocketId,
        program: layout.program("pocket-id_linux_amd64"),
        program_name: "pocket-id_linux_amd64".to_owned(),
        settings: BTreeMap::from([("PORT".to_owned(), "8443".to_owned())]),
        layout,
    };
    let files = "/var/lib/ornis-practical-test/pocket-id/files";
    let expected: Vec<String> = [
        "--unit=ornis-practical-test-pocket-id".to_owned(),
        "--quiet".to_owned(),
        "--collect".to_owned(),
        "--property=DynamicUser=yes".to_owned(),
        "--property=StateDirectory=ornis-practical-test-pocket-id".to_owned(),
        "--property=AmbientCapabilities=CAP_NET_BIND_SERVICE".to_owned(),
        "--property=NoNewPrivileges=yes".to_owned(),
        "--property=ProtectSystem=strict".to_owned(),
        "--property=ProtectHome=yes".to_owned(),
        "--property=PrivateTmp=yes".to_owned(),
        format!("--property=BindReadOnlyPaths={files}/pocket-id_linux_amd64:/run/ornis-practical-test-pocket-id/pocket-id_linux_amd64"),
        format!("--property=LoadCredential=leaf.pem:{files}/leaf.pem"),
        format!("--property=LoadCredential=leaf-key.pem:{files}/leaf-key.pem"),
        format!("--property=LoadCredential=encryption-key:{files}/encryption-key"),
        format!("--property=LoadCredential=static-api-key:{files}/static-api-key"),
        "--setenv=PORT=8443".to_owned(),
        "/usr/bin/env".to_owned(),
        "/run/ornis-practical-test-pocket-id/pocket-id_linux_amd64".to_owned(),
    ]
    .into();
    assert_eq!(systemd_run_arguments(&spec), expected);
}

#[cfg(not(windows))]
#[test]
fn prt_2_7_state_and_credentials_are_those_systemd_gives_the_unit() {
    use ornis_practical_test::candidate::CandidateName;
    use ornis_practical_test::layout::{Layout, System};
    use ornis_practical_test::service::{credentials_folder, state_folder};
    let layout = Layout::new(
        System::Linux,
        "/var/lib/ornis-practical-test".into(),
        CandidateName::PocketId,
    );
    assert_eq!(
        state_folder(CandidateName::PocketId, &layout),
        "/var/lib/ornis-practical-test-pocket-id"
    );
    assert_eq!(
        credentials_folder(CandidateName::PocketId, &layout),
        "/run/credentials/ornis-practical-test-pocket-id.service"
    );
}
