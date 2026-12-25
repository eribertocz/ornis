//! `ufw`, the firewall of Ubuntu and Debian, when a person turned it on. It refuses by itself, after the
//! table of `ornis`, so the ranges are also allowed there.

use crate::host::{FirewallError, Made};
use crate::policy::{Policy, Reach, Transport};
use crate::tool::run;
use std::path::Path;

const UFW: &str = "/usr/sbin/ufw";
/// The file that says whether it is on.
const SWITCH: &str = "/etc/ufw/ufw.conf";
/// The file that says whether it rules IPv6 too.
const DEFAULTS: &str = "/etc/default/ufw";
/// The comment of the rules of `ornis`, for the person who lists them.
const COMMENT: &str = "Ornis";

fn ufw(arguments: &[&str]) -> Result<String, FirewallError> {
    run(UFW, "ufw", arguments, "")
}

/// Whether the file `path` says that `key` is `yes`.
fn says_yes(path: &str, key: &str) -> bool {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let value = text
        .lines()
        .rev()
        .find_map(|line| line.trim().strip_prefix(key)?.strip_prefix('='));
    value.is_some_and(|value| value.trim_matches(['"', '\'']).eq_ignore_ascii_case("yes"))
}

/// Whether it is installed and on.
pub(crate) fn is_on() -> bool {
    Path::new(UFW).exists() && says_yes(SWITCH, "ENABLED")
}

/// Whether it rules IPv6 on this computer.
fn rules_v6() -> bool {
    says_yes(DEFAULTS, "IPV6") && Path::new("/proc/sys/net/ipv6").exists()
}

/// The rules for `policy`: from one range to the ports of one transport, as `ufw show added` writes them
/// after the action. A port that is open for `ornis` only stays here: the table before refuses it.
pub(crate) fn wanted(policy: &Policy, with_v6: bool) -> Vec<String> {
    let mut rules = Vec::new();
    for transport in [Transport::Tcp, Transport::Udp] {
        let to = |mut ports: Vec<u16>| {
            ports.sort_unstable();
            let ports: Vec<String> = ports.iter().map(ToString::to_string).collect();
            (!ports.is_empty()).then(|| ports.join(","))
        };
        let name = transport.as_str();
        let mut internal = policy.numbers(transport, Reach::Internal);
        internal.extend(policy.numbers(transport, Reach::Nobody));
        if let Some(ports) = to(internal) {
            let mut ranges = policy.ranges.of_family(true);
            if with_v6 {
                ranges.extend(policy.ranges.of_family(false));
            }
            rules.extend(
                ranges
                    .iter()
                    .map(|range| format!("from {range} to any port {ports} proto {name}")),
            );
        }
        if let Some(ports) = to(policy.numbers(transport, Reach::Everybody)) {
            rules.push(format!("{ports}/{name}"));
        }
    }
    rules
}

/// The rules of `added`, what `ufw show added` writes, each without its action and its comment: another
/// action for the same devices and ports is a decision of a person too, which `ufw` would replace.
pub(crate) fn of_a_person(added: &str) -> Vec<String> {
    let rules = added.lines().filter_map(|line| line.strip_prefix("ufw "));
    let rules = rules.filter_map(|rule| rule.split_once(' ').map(|(_action, rest)| rest));
    rules
        .map(|rule| rule.split(" comment ").next().unwrap_or(rule).trim().to_owned())
        .collect()
}

/// The rules of `wanted` that `ornis` makes: those that it made already and those that nobody has.
pub(crate) fn plan(wanted: Vec<String>, added: &str, recorded: &[Made]) -> Vec<Made> {
    let there = of_a_person(added);
    let planned = wanted
        .into_iter()
        .map(|rule| (there.contains(&rule), Made::Ufw { rule }));
    planned
        .filter(|(is_there, rule)| !is_there || recorded.contains(rule))
        .map(|(_, rule)| rule)
        .collect()
}

/// The plan for `policy` on this computer; nothing where it is off.
pub(crate) fn plan_here(policy: &Policy, recorded: &[Made]) -> Result<Vec<Made>, FirewallError> {
    if !is_on() {
        return Ok(Vec::new());
    }
    Ok(plan(wanted(policy, rules_v6()), &ufw(&["show", "added"])?, recorded))
}

/// The rules that `ornis` added and that are there, each without its action and its comment.
pub(crate) fn own() -> Result<Vec<String>, FirewallError> {
    let end = format!(" comment '{COMMENT}'");
    let added = ufw(&["show", "added"])?;
    let own = added
        .lines()
        .filter_map(|line| line.strip_prefix("ufw allow ")?.strip_suffix(end.as_str()));
    Ok(own.map(str::to_owned).collect())
}

/// Add the rule `rule`. One that is there already is no failure.
pub(crate) fn add(rule: &str) -> Result<(), FirewallError> {
    let mut words = vec!["allow"];
    words.extend(rule.split(' '));
    words.extend(["comment", COMMENT]);
    ufw(&words).map(drop)
}

/// Delete the rule `rule`, also while it is off. Without `ufw`, its rules are gone with it.
pub(crate) fn delete(rule: &str) -> Result<(), FirewallError> {
    if !Path::new(UFW).exists() {
        return Ok(());
    }
    // Only one that is there: `ufw` fails for any other.
    if !own()?.iter().any(|own| own == rule) {
        return Ok(());
    }
    let mut words = vec!["delete", "allow"];
    words.extend(rule.split(' '));
    ufw(&words).map(drop)
}
