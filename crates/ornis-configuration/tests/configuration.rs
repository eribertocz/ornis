//! The configuration (CFG-1, CFG-2): its keys, their forms, their defaults and its errors.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_catalog::{Catalogs, Language};
use ornis_configuration::SecretReference;
use ornis_configuration::{AddressKind, CONFIGURATION_FILE, Configuration, ConfigurationError, Devices, KEYS};
use ornis_configuration::{Host, HttpsAddress, IdentityPath, MailServer, NetworkRange, OutsideCopy, Problem};
use ornis_durable::{Disk, FileName, SimulatedDisk};
use std::path::Path;

/// A folder that is absolute on the system of the test.
const FOLDER: &str = if cfg!(windows) { r"C:\Backups" } else { "/srv/backups" };

/// For each key, values that are valid and values that are not, as TOML writes them.
fn values(key: &str) -> (Vec<String>, Vec<&'static str>) {
    let (valid, invalid): (&[&str], &[&str]) = match key {
        "language" => (&["'es'", "'en'"], &["'fr'", "'ES'", "''", "1"]),
        "installation.name" => (
            &["'abc'", "'nandu-s-a'", "'1a1'"],
            &[
                "'ab'",
                "'-abc'",
                "'abc-'",
                "'Abc'",
                "'a_b'",
                "'office.local'",
                "'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa'",
            ],
        ),
        "installation.organization" => (
            &["'Example Company, S.A.'", "'\u{d1}and\u{fa}'"],
            &["''", "7", "\"a\\nb\"", "\"\\u0000\""],
        ),
        "installation.devices" => (&["'this_computer'", "'other_devices'"], &["'all'", "true"]),
        "address.kind" => (&["'internal'", "'domain'", "'company_certificate'"], &["'public'"]),
        "address.domain" => (
            &["'ornis.example.com'"],
            &["'a..b'", "'-a.com'", "'10.0.0.1'", "'a_b.com'", "''", "'https://a.com'"],
        ),
        "address.dns_provider" => (&["'rfc2136'", "'some-provider'"], &["'Some'", "'a b'", "''"]),
        "identity.path" => (&["'bundled'", "'company'", "'bridge'"], &["'none'"]),
        "identity.issuer" => (
            &[
                "'https://id.example.com'",
                "'https://id.example.com:8443/realms/one'",
                "'https://[2001:db8::1]/'",
            ],
            &[
                "'http://id.example.com'",
                "'https://'",
                "'https://user@id.example.com'",
                "'https://user:hidden@id.example.com'",
                "'https://id.example.com/?a=1'",
                "'https://id.example.com/#a'",
                "'https://id.example.com:0'",
                "'https://id.example.com:65536'",
                "'https://id.example.com:'",
                "'https://id example.com'",
            ],
        ),
        "backup.daily_kept" => (
            &["1", "31", "0x1_0"],
            &["0", "32", "-1", "1.0", "'7'", "99999999999", "99999999999999999999"],
        ),
        "backup.weekly_kept" => (&["0", "52"], &["-1", "53", "true"]),
        "schedule.quiet_hour" => (
            &["'00:00'", "'23:59'"],
            &["'24:00'", "'2:30'", "'02:30:00'", "02:30:00", "230"],
        ),
        "seals.outside_copy" => (&["'folder'", "'timestamp'", "'not_wanted'"], &["'Not wanted'"]),
        "seals.timestamp_services" => (
            &[
                "['https://stamp.example.com', 'http://stamp.example.org/tsa']",
                "['HTTP://10.0.0.5:3180/a', 'https://[2001:db8::1]:8443/']",
            ],
            &[
                "'https://stamp.example.com'",
                "[]",
                "['https://stamp.example.com']",
                "['https://one.example.com', 'https://two.example.com', 'https://three.example.com']",
                "['https://stamp.example.com/a', 'http://STAMP.example.com/b']",
                "['ftp://one.example.com', 'https://two.example.com']",
                "['https://user@one.example.com', 'https://two.example.com']",
                "['https://one.example.com/?a=1', 'https://two.example.com']",
                "['https://one.example.com/#a', 'https://two.example.com']",
                "['http://one.example.com:0', 'https://two.example.com']",
                "[1, 2]",
            ],
        ),
        "upgrades.security_at_night" | "exposure.internet" | "connections.version_check" => {
            (&["true", "false"], &["'true'", "1"])
        }
        "access.token_lifetime_seconds" => (&["60", "300"], &["59", "301"]),
        "network.internal_ranges" => (
            &["[]", "['10.0.0.0/8', 'fd00::/8', '0.0.0.0/0', '192.168.1.7/32']"],
            &[
                "['10.0.0.1/8']",
                "['10.0.0.0']",
                "['10.0.0.0/33']",
                "['10.0.0.0/08']",
                "[10]",
                "'10.0.0.0/8'",
            ],
        ),
        "network.proxy" => (
            &["'https://proxy.example.com:3128'"],
            &["'https://user:hidden@proxy.example.com'", "'proxy:3128'"],
        ),
        "address.acme_directory" => (
            &[
                "'https://acme.example.com/directory'",
                "'https://acme.example.com:14000/dir'",
            ],
            &["'http://acme.example.com/directory'", "'acme.example.com'"],
        ),
        "address.dns_server" => (
            &["'ns1.example.com'", "'10.0.0.5:5353'", "'[::1]:53'"],
            &["'tcp://ns1'", "'ns1:0'", "'ns1:x'", "'::1'"],
        ),
        "address.dns_zone" | "address.dns_key_name" => (
            &["'acme.example.com'", "'_acme-challenge.example.com'", "'ornis-key'"],
            &["''", "'a..b'", "'example.com.'", "'a b'", "'*.example.com'"],
        ),
        "address.dns_key_algorithm" => (&["'hmac-sha256'", "'hmac-sha512'"], &["'hmac-md5'", "'sha256'"]),
        "mail.server" => (
            &["'mail.example.com'", "'10.0.0.5:587'", "'[::1]:465'"],
            &["'smtps://mail'", "'mail:x'", "'user@mail'", "'::1'"],
        ),
        "mail.security" => (&["'tls'", "'starttls'"], &["'none'", "'plain'", "true"]),
        "mail.sender" => (
            &["'ornis@example.com'", "'a.b+c@mail.example.com'"],
            &[
                "'ornis'",
                "'@example.com'",
                "'ornis@'",
                "'a@b@c'",
                "'Ornis <ornis@example.com>'",
                "\"a@example.com\\r\\nBcc: b@example.com\"",
                "''",
            ],
        ),
        "backup.folder" | "seals.folder" => (&[], &["'relative'", "''"]),
        _ => (&["'group-1'", "'A group, with \u{e1}'"], &["''", "' '", "7"]),
    };
    let mut valid: Vec<String> = valid.iter().map(|value| (*value).to_owned()).collect();
    if ["backup.folder", "seals.folder"].contains(&key) {
        valid.push(format!("'{FOLDER}'"));
    }
    (valid, invalid.to_vec())
}

fn parse(text: &str) -> Result<Configuration, ConfigurationError> {
    Configuration::parse(text.as_bytes())
}

/// The wrong keys of an error, in its order: each with whether it exists.
fn wrong_keys(error: &ConfigurationError) -> Vec<(&str, bool)> {
    let ConfigurationError::Keys(problems) = error else {
        return Vec::new();
    };
    let exists = |problem: &Problem| matches!(problem, Problem::ValueInvalid { .. });
    problems
        .iter()
        .map(|problem| (problem.key(), exists(problem)))
        .collect()
}

#[test]
fn cfg_1_1_and_cfg_1_3_each_key_takes_its_form_and_names_itself_otherwise() {
    for key in KEYS {
        let (valid, wrong) = values(key);
        assert!(!valid.is_empty() && !wrong.is_empty());
        for value in valid {
            assert!(parse(&format!("{key} = {value}")).is_ok(), "{key} = {value}");
        }
        for value in wrong {
            let error = parse(&format!("{key} = {value}")).expect_err(value);
            assert_eq!(wrong_keys(&error), [(key, true)], "{key} = {value}");
        }
    }
}

#[test]
fn cfg_1_1_the_keys_are_those_of_the_specification() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/reference/configuration.md");
    let text = std::fs::read_to_string(path).expect("the specification is readable");
    let mut tables = text.split("| Key | Type | Default | Rule |").skip(1).map(|table| {
        let rows = table.split("\n\n").next().expect("its rows").lines();
        let keys = rows.filter_map(|line| line.strip_prefix("| `")?.split('`').next());
        keys.collect::<Vec<_>>()
    });
    let keys = tables.next().expect("the table of the keys").into_iter();
    // Those that an issue adds with what uses them.
    let later = tables.next().expect("the table of the keys that come later");
    let added: Vec<&str> = KEYS.into_iter().filter(|key| later.contains(key)).collect();
    assert_eq!(
        added,
        [
            "installation.organization",
            "address.acme_directory",
            "address.dns_server",
            "address.dns_zone",
            "address.dns_key_name",
            "address.dns_key_algorithm",
            "identity.console_client",
            "seals.folder",
            "seals.timestamp_services",
            "mail.security",
            "mail.sender",
            "mail.user"
        ]
    );
    let roles = ["reader", "author", "administrator", "auditor"];
    let specified: Vec<String> = keys
        .flat_map(|key| match key.split_once("<role>") {
            Some((before, after)) => roles.iter().map(|role| format!("{before}{role}{after}")).collect(),
            None => vec![key.to_owned()],
        })
        .collect();
    let first: Vec<&str> = KEYS.into_iter().filter(|key| !added.contains(key)).collect();
    assert_eq!(specified, first);
}

#[test]
fn cfg_1_1_an_empty_file_means_every_default() {
    for text in ["", "# nothing\n", "[backup]\n[network]\n"] {
        let configuration = parse(text).expect("valid");
        assert_eq!(configuration.language, None);
        assert_eq!(
            (configuration.installation.name, configuration.installation.devices),
            (None, Devices::ThisComputer)
        );
        assert_eq!(configuration.address.kind, AddressKind::Internal);
        assert_eq!(
            configuration.address.acme_directory.as_str(),
            "https://acme-v02.api.letsencrypt.org/directory"
        );
        assert_eq!(
            HttpsAddress::parse("https://acme-v02.api.letsencrypt.org/directory"),
            Some(configuration.address.acme_directory)
        );
        assert_eq!(configuration.address.dns_key_algorithm.as_str(), "hmac-sha256");
        assert_eq!(configuration.identity.path, IdentityPath::Bundled);
        assert_eq!(
            (configuration.backup.daily_kept, configuration.backup.weekly_kept),
            (7, 4)
        );
        assert_eq!(configuration.quiet_hour.to_string(), "02:30");
        assert_eq!(
            (configuration.seals.outside_copy, configuration.security_at_night),
            (None, true)
        );
        assert_eq!(configuration.token_lifetime_seconds, 300);
        assert!(!configuration.network.internet && configuration.network.version_check);
        let ranges: Vec<String> = configuration
            .network
            .internal_ranges
            .iter()
            .map(ToString::to_string)
            .collect();
        assert_eq!(
            ranges,
            [
                "10.0.0.0/8",
                "172.16.0.0/12",
                "192.168.0.0/16",
                "fc00::/7",
                "169.254.0.0/16",
                "fe80::/10",
                "127.0.0.0/8",
                "::1/128"
            ]
        );
        for range in ranges {
            assert!(NetworkRange::parse(&range).is_some(), "{range}");
        }
    }
}

#[test]
fn cfg_1_1_the_values_of_a_whole_file_are_read() {
    let text = "language = 'es'\n[installation]\nname = 'office'\n[identity]\npath = 'company'\n\
                issuer = 'https://id.example.com/one'\n[roles.auditor]\ngroup = 'g-1'\n[seals]\noutside_copy = 'timestamp'\n\
                [network]\nproxy = 'https://proxy.example.com'\n[mail]\nserver = 'Mail.example.com'\n";
    let configuration = parse(text).expect("valid");
    assert_eq!(configuration.language, Language::of_code("es"));
    assert_eq!(configuration.installation.name.expect("a name").as_str(), "office");
    let issuer = configuration.identity.issuer.expect("an issuer");
    assert_eq!(
        (issuer.as_str(), issuer.port, issuer.path.as_str()),
        ("https://id.example.com/one", 443, "/one")
    );
    assert_eq!(configuration.roles.auditor.as_deref(), Some("g-1"));
    assert_eq!(configuration.seals.outside_copy, Some(OutsideCopy::Timestamp));
    let mail = configuration.mail.server.expect("a server");
    assert_eq!((mail.host.to_string(), mail.port), ("mail.example.com".to_owned(), 465));
}

#[test]
fn cfg_1_1_every_wrong_key_is_named_in_byte_order() {
    let text = "zebra = 1\nbackup.folder.deep = 1\nseals = 3\n'backup.daily_kept' = 1\n\"line\\nend\" = 1\n\
                [schedule]\nquiet_hour = 'x'\nQuiet_hour = 'x'\n[access]\ntoken_lifetime_seconds = 1\n[empty]\n";
    let error = parse(text).expect_err("wrong");
    let expected = [
        ("\"backup.daily_kept\"", false),
        ("\"line\\nend\"", false),
        ("access.token_lifetime_seconds", true),
        ("backup.folder.deep", false),
        ("empty", false),
        ("schedule.Quiet_hour", false),
        ("schedule.quiet_hour", true),
        ("seals", false),
        ("zebra", false),
    ];
    assert_eq!(wrong_keys(&error), expected);
}

#[test]
fn cfg_1_1_a_file_that_is_missing_or_not_toml_stops_the_start() {
    let folder = SimulatedDisk::new();
    assert_eq!(Configuration::of_folder(&folder), Err(ConfigurationError::Unreadable));
    let file = FileName::new(CONFIGURATION_FILE).expect("a file name");
    folder.write(&file, b"").expect("written");
    assert!(Configuration::of_folder(&folder).is_ok());
    for (bytes, line) in [
        (&b"language = 'es'\nmail.server = \n"[..], 2),
        (b"\n\nlanguage = 'es'\nlanguage = 'en'\n", 4),
        (b"\nlanguage = '\xff'\n", 2),
        (b"[", 1),
    ] {
        folder.write(&file, bytes).expect("written");
        assert_eq!(
            Configuration::of_folder(&folder),
            Err(ConfigurationError::Format { line })
        );
    }
}

#[test]
fn cfg_1_2_a_value_is_never_in_an_error() {
    let hidden = "hidden-value-1";
    let catalogs = Catalogs::read().expect("the catalogs");
    for key in KEYS.into_iter().chain(["identity.client_secret"]) {
        for text in [
            format!("{key} = ['{hidden}']"),
            format!("{key} = \"https://a:{hidden}@b.example\\u0007\""),
        ] {
            let error = parse(&text).expect_err("not valid");
            assert!(!format!("{error:?} {error}").contains(hidden));
            for language in Language::all() {
                let catalog = catalogs.of(language).expect("a catalog");
                for message in error.messages(CONFIGURATION_FILE) {
                    let line = catalog.render_error(&message).line();
                    assert!(!line.contains(hidden) && line.contains(key), "{line}");
                    assert!(line.ends_with("[ORN_CFG_INVALID]"), "{line}");
                }
            }
        }
    }
    assert!(parse(&format!("x = '{hidden}")).is_err_and(|error| !format!("{error:?}").contains(hidden)));
}

#[test]
fn cfg_1_2_a_reference_to_a_secret_is_only_its_name() {
    assert_eq!(
        SecretReference::parse("secret:mail-password")
            .expect("a reference")
            .name(),
        "mail-password"
    );
    for text in [
        "",
        "secret:",
        "secret:Mail",
        "secret:../x",
        "secret:a b",
        "mail-password",
        "Secret:a",
    ] {
        assert_eq!(SecretReference::parse(text), None, "{text}");
    }
}

#[test]
fn cfg_1_3_an_address_is_compared_as_it_is_written() {
    let address = HttpsAddress::parse("HTTPS://Id.Example.com:443").expect("an address");
    assert_eq!(address.as_str(), "HTTPS://Id.Example.com:443");
    assert_eq!(address.host, Host::name("id.example.com").expect("a name"));
    let server = MailServer::parse("[::1]").expect("a server");
    assert_eq!((server.host.to_string(), server.port), ("[::1]".to_owned(), 465));
}

#[test]
fn cfg_1_3_a_range_holds_its_addresses() {
    let holds = |range: &str, address: &str| {
        NetworkRange::parse(range)
            .expect("a range")
            .contains(address.parse().expect("an address"))
    };
    assert!(holds("172.16.0.0/12", "172.31.255.255") && !holds("172.16.0.0/12", "172.32.0.0"));
    assert!(holds("0.0.0.0/0", "8.8.8.8") && !holds("0.0.0.0/0", "::1"));
    assert!(holds("fe80::/10", "febf::1") && !holds("fe80::/10", "fec0::1"));
}
