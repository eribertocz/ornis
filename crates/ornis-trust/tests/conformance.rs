//! The suite that every trust store passes, the one of the tests included (ARC-2.2). The real ones run with
//! `just system`, that of Linux in an invented computer.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_trust::{Fingerprint, Root, SimulatedTrust, TrustStore};

/// An invented root, which signs nothing: its key was never kept.
const PEM: &str = include_str!("root.pem");

/// The bytes of a text in base 64.
fn der_of(pem: &str) -> Vec<u8> {
    let letters = pem
        .lines()
        .filter(|line| !line.starts_with("-----"))
        .flat_map(str::bytes);
    let (mut bits, mut count, mut bytes) = (0u32, 0, Vec::new());
    for letter in letters.filter(|letter| *letter != b'=') {
        let value = match letter {
            b'A'..=b'Z' => letter - b'A',
            b'a'..=b'z' => letter - b'a' + 26,
            b'0'..=b'9' => letter - b'0' + 52,
            b'+' => 62,
            _ => 63,
        };
        bits = bits << 6 | u32::from(value);
        count += 6;
        if count >= 8 {
            count -= 8;
            bytes.push((bits >> count & 0xFF) as u8);
        }
    }
    bytes
}

/// Whether two states are equal; a failure shows only the lines that differ.
fn assert_same(now: &str, before: &str) {
    let of = |one: &str, other: &str| -> Vec<String> {
        let others: std::collections::BTreeSet<&str> = other.lines().collect();
        one.lines()
            .filter(|line| !others.contains(line))
            .map(str::to_owned)
            .collect()
    };
    assert_eq!((of(now, before), of(before, now)), (Vec::new(), Vec::new()));
}

/// Trust and forget, each twice, as after a cut of the power. `system` gives everything that may change.
fn it_conforms(store: &dyn TrustStore, system: &dyn Fn() -> String) {
    let der = der_of(PEM);
    let root = Root { der: &der, pem: PEM };
    let before = system();
    assert_eq!(store.is_trusted(&[]), Ok(false));
    let plan = store.plan(root).expect("planned");
    assert!(!plan.is_empty());
    assert_same(&system(), &before);
    // The power was cut before anything: the record is there, and nothing else.
    assert_eq!((store.is_trusted(&plan), store.forget(&plan)), (Ok(false), Ok(())));
    assert_same(&system(), &before);
    for _ in 0..2 {
        assert_eq!(store.trust(root, &plan), Ok(()));
        assert_eq!(store.is_trusted(&plan), Ok(true));
    }
    assert_ne!(system(), before);
    for _ in 0..2 {
        assert_eq!(store.forget(&plan), Ok(()));
        assert_same(&system(), &before);
    }
    assert_eq!(store.is_trusted(&plan), Ok(false));
}

#[test]
fn arc_2_2_case_4_the_simulated_store_conforms() {
    let store = SimulatedTrust::default();
    store.have(b"the root of another");
    it_conforms(&store, &|| format!("{:?}", store.roots()));
}

#[test]
fn prc_5_2_a_root_that_somebody_else_trusts_is_not_of_ornis() {
    let (store, der) = (SimulatedTrust::default(), der_of(PEM));
    store.have(&der);
    let root = Root { der: &der, pem: PEM };
    let plan = store.plan(root).expect("planned");
    assert!(plan.is_empty());
    store.trust(root, &plan).expect("trusted");
    store.forget(&plan).expect("forgotten");
    assert_eq!(store.roots(), [Fingerprint::of(&der)]);
}

#[cfg(target_os = "linux")]
#[path = "../../../tests/network/computers.rs"]
mod computers;

#[cfg(target_os = "linux")]
mod linux {
    use super::computers::alone;
    use super::*;
    use ornis_trust::{Kept, LinuxTrust};
    use std::os::unix::fs::MetadataExt;
    use std::path::Path;

    const FIREFOX: &str = "/etc/firefox/policies/policies.json";

    /// Every folder, link and file under `folder`, with its mode and its content.
    fn listed(folder: &Path, text: &mut String) {
        let mut entries: Vec<_> = std::fs::read_dir(folder).into_iter().flatten().flatten().collect();
        entries.sort_by_key(std::fs::DirEntry::path);
        for entry in entries {
            let (path, found) = (entry.path(), entry.metadata().expect("readable"));
            *text += &format!("{} {:o} {} ", path.display(), found.mode(), found.uid());
            if found.is_file() {
                *text += Fingerprint::of(&std::fs::read(&path).expect("readable")).as_str();
            } else if found.is_symlink() {
                *text += &std::fs::read_link(&path).expect("readable").display().to_string();
            }
            *text += "\n";
            // A store of Java is made anew by its own tool, with the time of each entry: what matters is
            // whether it has the root.
            if path.file_name().is_some_and(|name| name == "cacerts") && found.is_file() {
                text.truncate(text.trim_end().rfind('\n').map_or(0, |end| end + 1));
                let (store, root) = (std::fs::read(&path).expect("readable"), der_of(PEM));
                let has_it = store.windows(root.len()).any(|part| part == root);
                *text += &format!("{} has the root: {has_it}\n", path.display());
            }
            if found.is_dir() {
                listed(&path, text);
            }
        }
    }

    fn system() -> String {
        let mut text = String::new();
        for folder in ["/etc", "/usr/local/share", "/usr/share/ca-certificates"] {
            listed(Path::new(folder), &mut text);
        }
        text
    }

    const BUNDLE: &str = "/etc/ssl/certs/ca-certificates.crt";
    const CHROME: &str = "/etc/opt/chrome/policies/managed/ornis.json";
    const OWN: &str = "/usr/local/share/ca-certificates/ornis-root.crt";

    fn text(path: &str) -> String {
        std::fs::read_to_string(path).expect("readable")
    }

    /// The bytes of the root as every file has them.
    fn body() -> String {
        PEM.lines().filter(|line| !line.starts_with("-----")).collect()
    }

    /// PRC-5.8: what was added leaves also a file that somebody changed, and where it cannot be told apart the
    /// operation fails, with everything else undone.
    fn what_somebody_changed_is_not_trusted_afterwards() {
        let der = der_of(PEM);
        let root = Root { der: &der, pem: PEM };
        let plan = LinuxTrust.plan(root).expect("planned");
        LinuxTrust.trust(root, &plan).expect("trusted");
        let policy = text(CHROME).replace('{', r#"{"HomepageLocation": "https://mine.example","#);
        std::fs::write(CHROME, policy).expect("written");
        std::fs::write(OWN, format!("# of a person\n{}", text(OWN))).expect("written");
        assert_eq!(LinuxTrust.is_trusted(&plan), Ok(true));
        LinuxTrust.forget(&plan).expect("forgotten");
        assert!(!text(CHROME).contains(&body()) && text(CHROME).contains("https://mine.example"));
        assert_eq!(text(OWN), "# of a person\n");
        assert!(!text(BUNDLE).replace('\n', "").contains(&body()));
        std::fs::remove_file(CHROME).expect("removed");
        std::fs::remove_file(OWN).expect("removed");

        let plan = LinuxTrust.plan(root).expect("planned");
        LinuxTrust.trust(root, &plan).expect("trusted");
        std::fs::write(CHROME, format!("{{ damaged {}", body())).expect("written");
        assert!(LinuxTrust.forget(&plan).is_err());
        assert!(!text(BUNDLE).replace('\n', "").contains(&body()) && !Path::new(OWN).exists());
        std::fs::write(CHROME, "{ damaged").expect("written");
        assert_eq!(LinuxTrust.forget(&plan), Ok(()), "nothing of it is there");
        std::fs::remove_file(CHROME).expect("removed");
    }

    /// PRC-5.8: the files are there and the store that programs read is not made yet.
    fn a_cut_before_the_tool_ended_is_seen() {
        let der = der_of(PEM);
        let root = Root { der: &der, pem: PEM };
        let (before, plan) = (text(BUNDLE), LinuxTrust.plan(root).expect("planned"));
        LinuxTrust.trust(root, &plan).expect("trusted");
        std::fs::write(BUNDLE, &before).expect("written");
        assert_eq!(LinuxTrust.is_trusted(&plan), Ok(false));
        LinuxTrust.trust(root, &plan).expect("trusted");
        assert_eq!(LinuxTrust.is_trusted(&plan), Ok(true));
        LinuxTrust.forget(&plan).expect("forgotten");
    }

    /// The tool of Debian copies each certificate with its comments, in whatever encoding they are.
    fn a_comment_that_is_not_utf_8_stops_nothing() {
        let company = "/usr/local/share/ca-certificates/company.crt";
        let certificate = include_str!("company.pem");
        let written = [b"# Compa\xf1\xeda\n".as_slice(), certificate.as_bytes()].concat();
        std::fs::write(company, written).expect("written");
        let der = der_of(PEM);
        let root = Root { der: &der, pem: PEM };
        let plan = LinuxTrust.plan(root).expect("planned");
        assert_eq!(LinuxTrust.trust(root, &plan), Ok(()));
        let bundle = std::fs::read(BUNDLE).expect("readable");
        assert!(std::str::from_utf8(&bundle).is_err(), "the comment is there");
        assert_eq!(LinuxTrust.is_trusted(&plan), Ok(true));
        assert_eq!(LinuxTrust.forget(&plan), Ok(()));
        assert_eq!(LinuxTrust.is_trusted(&plan), Ok(false));
        std::fs::remove_file(company).expect("removed");
    }

    #[test]
    #[ignore = "it needs an administrator: `just system` runs it"]
    fn arc_2_2_case_4_and_net_2_5_the_store_of_linux_and_the_policies_of_the_browsers() {
        let test = "linux::arc_2_2_case_4_and_net_2_5_the_store_of_linux_and_the_policies_of_the_browsers";
        if alone(test).is_none() {
            return;
        }
        // The tool of the system puts its own files in order the first time.
        let updated = std::process::Command::new("/usr/sbin/update-ca-certificates").output();
        assert!(updated.expect("ran").status.success());
        it_conforms(&LinuxTrust, &system);

        // The policies of a person stay, whole, whatever happens in between.
        std::fs::create_dir_all("/etc/firefox/policies").expect("a folder");
        let own = r#"{"policies": {"DisableTelemetry": true, "Certificates": {"Install": ["/mine.crt"]}}}"#;
        std::fs::write(FIREFOX, own).expect("written");
        it_conforms(&LinuxTrust, &system);
        let der = der_of(PEM);
        let root = Root { der: &der, pem: PEM };
        let plan = LinuxTrust.plan(root).expect("planned");
        LinuxTrust.trust(root, &plan).expect("trusted");
        let changed = std::fs::read_to_string(FIREFOX)
            .expect("readable")
            .replace("true", "false");
        std::fs::write(FIREFOX, changed).expect("written");
        assert_eq!(
            LinuxTrust.is_trusted(&plan),
            Ok(true),
            "a person changed another policy"
        );
        LinuxTrust.forget(&plan).expect("forgotten");
        let left: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(FIREFOX).expect("readable")).expect("JSON");
        let expected = own.replace("true", "false");
        assert_eq!(
            left,
            serde_json::from_str::<serde_json::Value>(&expected).expect("JSON")
        );

        what_somebody_changed_is_not_trusted_afterwards();
        a_cut_before_the_tool_ended_is_seen();
        a_comment_that_is_not_utf_8_stops_nothing();

        // Policies that cannot be read are not touched, and a name that is taken is left to its owner.
        std::fs::write(FIREFOX, "{ damaged").expect("written");
        std::fs::write("/usr/local/share/ca-certificates/ornis-root.crt", PEM).expect("written");
        let plan = LinuxTrust.plan(root).expect("planned");
        let paths: Vec<&str> = plan
            .iter()
            .map(|kept| match kept {
                Kept::File { path, .. } => path.as_str(),
                Kept::Store { .. } => "",
            })
            .collect();
        assert!(paths.contains(&"/usr/local/share/ca-certificates/ornis-root-2.crt") && !paths.contains(&FIREFOX));

        // A folder where another account writes is refused: it could change what is trusted.
        std::fs::remove_file(FIREFOX).expect("removed");
        std::fs::set_permissions(
            "/etc/firefox/policies",
            std::os::unix::fs::PermissionsExt::from_mode(0o777),
        )
        .expect("a mode");
        let plan = LinuxTrust.plan(root).expect("planned");
        assert!(LinuxTrust.trust(root, &plan).is_err());
        LinuxTrust.forget(&plan).expect("forgotten");
        assert!(!Path::new(FIREFOX).exists());
    }
}

#[cfg(windows)]
mod windows {
    use super::*;
    use ornis_trust::WindowsTrust;

    #[test]
    #[ignore = "it changes the roots of this computer: `just system` runs it"]
    fn arc_2_2_case_4_and_net_2_5_the_store_of_windows() {
        let system = || {
            let roots = ornis_windows::root_certificates().expect("readable");
            let mut roots: Vec<Fingerprint> = roots.iter().map(|der| Fingerprint::of(der)).collect();
            roots.sort();
            format!("{roots:?}")
        };
        it_conforms(&WindowsTrust, &system);
    }
}
