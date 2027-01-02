//! The names of the installation in the `hosts` file (NET-2.10).
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

use ornis_names::{
    HostsError, HostsFile, InstallationName, SimulatedHosts, SystemHosts, hosts_lines, with_names, without_lines,
};
use std::sync::Arc;

fn office() -> InstallationName {
    InstallationName::parse("office").expect("a name")
}

/// Files as computers have them: usual, without a last line end, of Windows, empty, with other bytes.
const FILES: [&[u8]; 7] = [
    b"127.0.0.1 localhost\n::1 localhost ip6-localhost\n",
    b"127.0.0.1 localhost\n10.0.0.7 printer",
    b"# Copyright\r\n\r\n\t127.0.0.1\tlocalhost\r\n",
    b"",
    b"\n\n",
    b"\xEF\xBB\xBF127.0.0.1 localhost\n",
    b"10.0.0.8 caf\xE9\n127.0.0.1 office.local\n",
];

#[test]
fn net_2_10_case_2i_the_other_lines_stay_byte_for_byte() {
    for before in FILES {
        let written = with_names(before, &office(), &[]).expect("written");
        let text = String::from_utf8_lossy(&written).into_owned();
        for name in ["office", "office-id", "office-data", "office-ai", "office-admin"] {
            assert!(
                text.lines().any(|line| line == format!("127.0.0.1 {name}.local")),
                "{text}"
            );
        }
        let recorded = hosts_lines(&office());
        assert_eq!(without_lines(&written, &recorded), before);
        // The same again changes nothing, and another name takes the place of the first.
        assert_eq!(with_names(&written, &office(), &recorded).as_ref(), Ok(&written));
        let other = InstallationName::parse("other").expect("a name");
        let renamed = with_names(&written, &other, &recorded).expect("written");
        assert_eq!(without_lines(&renamed, &hosts_lines(&other)), before);
        assert_eq!(without_lines(before, &recorded).len(), before.len() - own_line(before));
    }
}

/// The bytes of a line of `text` that is equal to one of `ornis`, and that a person wrote.
fn own_line(text: &[u8]) -> usize {
    let line = b"127.0.0.1 office.local\n";
    if text.windows(line.len()).any(|window| window == line) {
        line.len()
    } else {
        0
    }
}

#[test]
fn net_2_10_case_2i_a_name_with_another_address_stops_everything() {
    for (line, address) in [
        ("10.0.0.9 office.local", "10.0.0.9"),
        ("10.0.0.9\tprinter OFFICE-ID.local # mine", "10.0.0.9"),
        ("  ::1   office-admin.local.", "::1"),
        ("127.0.0.2 office-data.local", "127.0.0.2"),
    ] {
        let text = format!("127.0.0.1 localhost\n{line}\n");
        let refused = with_names(text.as_bytes(), &office(), &[]);
        assert_eq!(
            refused,
            Err(HostsError::Taken(address.parse().expect("an address"))),
            "{line}"
        );
        assert!(
            refused
                .expect_err("refused")
                .to_string()
                .starts_with("ORN_NET_NAME_TAKEN ")
        );
    }
    for other in [
        "# 10.0.0.9 office.local",
        "10.0.0.9 x.office.local",
        "10.0.0.9 myoffice.local",
        "x office.local",
    ] {
        assert!(with_names(other.as_bytes(), &office(), &[]).is_ok(), "{other}");
    }
}

#[test]
fn net_2_10_case_2p_the_line_of_the_assistant_run_here_goes_and_that_of_others_stays() {
    let recorded = hosts_lines(&office());
    let clean = b"127.0.0.1 localhost\n10.0.0.9 other.local other-id.local # Ornis\n10.0.0.8 x # ornis\n";
    let by_hand = b"192.168.1.20 office.local office-id.local office-admin.local # Ornis";
    let whole = with_names(clean, &office(), &[]).expect("written");
    for end in [&b"\n"[..], b"\r\n"] {
        // Before its own names were written, after it, and both in the last place, without an end.
        let line = [by_hand, end].concat();
        let before = [&line, &clean[..]].concat();
        assert_eq!(with_names(&before, &office(), &[]).as_ref(), Ok(&whole));
        let after = [&whole, &line[..]].concat();
        assert_eq!(with_names(&after, &office(), &recorded).as_ref(), Ok(&whole));
    }
    let last = [&whole, &by_hand[..]].concat();
    assert_eq!(with_names(&last, &office(), &recorded).as_ref(), Ok(&whole));
    // One of a person that only looks like it is still a name taken.
    for taken in [
        "192.168.1.20 office.local # ornis",
        "192.168.1.20 office.local # Ornis of mine",
    ] {
        assert!(with_names(taken.as_bytes(), &office(), &[]).is_err(), "{taken}");
    }
}

#[test]
fn net_2_10_case_2i_only_the_recorded_lines_go_also_without_the_marks() {
    let recorded = hosts_lines(&office());
    let written = with_names(b"127.0.0.1 localhost\n", &office(), &[]).expect("written");
    let text = String::from_utf8(written).expect("text");
    // A person deleted the marks, added a line in between and one that is equal at the end.
    let changed: String = text
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| format!("{line}\n"))
        .collect();
    let changed = changed.replace(
        "127.0.0.1 office-id.local\n",
        "127.0.0.1 office-id.local\n10.0.0.3 mine\n",
    );
    let left = without_lines(format!("{changed}127.0.0.1 office.local\n").as_bytes(), &recorded);
    assert_eq!(left, b"10.0.0.3 mine\n127.0.0.1 localhost\n127.0.0.1 office.local\n");
}

/// Read, replace, and read again.
fn it_conforms(file: &dyn HostsFile, before: &[u8]) {
    assert_eq!(file.read().as_deref(), Ok(before));
    for text in [&b"127.0.0.1 a\n"[..], b"", b"x"] {
        assert_eq!(file.write(text), Ok(()));
        assert_eq!(file.read().as_deref(), Ok(text));
    }
}

#[test]
fn arc_2_2_case_4_both_hosts_files_conform() {
    let gate = Arc::new(|change: &mut dyn FnMut()| {
        change();
        true
    });
    it_conforms(
        &SimulatedHosts::new(b"127.0.0.1 localhost\n", gate),
        b"127.0.0.1 localhost\n",
    );
    let folder = std::env::temp_dir().join(format!("ornis-hosts-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let file = SystemHosts::new(folder.join("hosts"));
    it_conforms(&file, b"");
    let names: Vec<_> = std::fs::read_dir(&folder)
        .expect("readable")
        .flatten()
        .map(|entry| entry.file_name())
        .collect();
    assert_eq!(names, ["hosts"], "no copy is left");
    std::fs::remove_dir_all(folder).expect("removed");
}
