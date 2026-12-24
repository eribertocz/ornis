//! The rules of `iptables` that the kernel keeps apart from nftables, as its tool writes them.

use crate::chain::{Action, Chain, PortSet, Rule, is_of_a_new_one, range, words};

/// The rule `line`, without the name of its chain.
fn rule_of(line: &str) -> Rule {
    let line = words(line);
    let mut words = line.iter().map(String::as_str);
    let (mut ports, mut is_known, mut is_other, mut action) = (None, true, false, Action::Nothing);
    while let Some(word) = words.next() {
        let mut value = || words.next().unwrap_or_default();
        match word {
            "-p" => is_other |= value() != "tcp",
            "-m" => is_known &= matches!(value(), "tcp" | "udp" | "multiport" | "state" | "conntrack" | "comment"),
            "--comment" => {
                let _text = value();
            }
            "--dport" | "--dports" => {
                let ranges: Option<Vec<(u16, u16)>> = value().split(',').map(|text| range(text, ':')).collect();
                is_known &= ranges.is_some() && ports.is_none();
                ports = ranges.map(|ranges| PortSet {
                    ranges,
                    is_inverted: false,
                });
            }
            "--state" | "--ctstate" => is_other |= !is_of_a_new_one(value().split(',')),
            // Another device never arrives through it.
            "-i" => match value() {
                "lo" => is_other = true,
                _ => is_known = false,
            },
            "-j" => {
                action = match value() {
                    "ACCEPT" => Action::Accept,
                    "DROP" | "REJECT" => Action::Refuse,
                    "LOG" => Action::Nothing,
                    _ => Action::Unknown,
                };
                break;
            }
            // The next condition is the opposite: it is not read.
            "!" => return unknown(&line),
            _ => is_known = false,
        }
    }
    Rule {
        ports,
        rest: if is_other {
            Some(false)
        } else {
            is_known.then_some(true)
        },
        action,
    }
}

/// A rule with a condition that is not read, where only what it does is known.
fn unknown(words: &[String]) -> Rule {
    let is_there = |target: &str| words.iter().any(|word| word == target);
    Rule {
        ports: None,
        rest: None,
        action: if is_there("ACCEPT") {
            Action::Accept
        } else if is_there("DROP") || is_there("REJECT") {
            Action::Refuse
        } else {
            Action::Unknown
        },
    }
}

/// The chain of `rules`, what `iptables -S INPUT` writes.
pub(crate) fn chain_of(rules: &str) -> Chain {
    let of_a_rule = |line: &str| line.strip_prefix("-A INPUT").map(rule_of);
    Chain {
        drops: rules.lines().any(|line| line.trim() == "-P INPUT DROP"),
        rules: rules.lines().filter_map(of_a_rule).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ins_5_2_the_older_rules_of_iptables() {
        for (rules, refuses) in [
            ("-P INPUT ACCEPT\n", Some(false)),
            (
                "-P INPUT DROP\n-A INPUT -p tcp -m tcp --dport 22 -j ACCEPT\n",
                Some(true),
            ),
            (
                "-P INPUT DROP\n-A INPUT -p udp -m udp --dport 443 -j ACCEPT\n",
                Some(true),
            ),
            (
                "-P INPUT ACCEPT\n-A INPUT -i lo -j ACCEPT\n-A INPUT -j REJECT --reject-with icmp-port-unreachable\n",
                Some(true),
            ),
            (
                "-P INPUT DROP\n-A INPUT -m conntrack --ctstate RELATED,ESTABLISHED -j ACCEPT\n",
                Some(true),
            ),
            (
                "-P INPUT DROP\n-A INPUT -p tcp -m multiport --dports 80,400:500 -j ACCEPT\n-A INPUT -j DROP\n",
                Some(false),
            ),
            (
                "-P INPUT DROP\n-A INPUT -p tcp -m comment --comment \"-j DROP\" -j ACCEPT\n",
                Some(false),
            ),
            ("-P INPUT DROP\n-A INPUT -s 192.168.0.0/16 -j ACCEPT\n", None),
            ("-P INPUT DROP\n-A INPUT ! -s 192.168.0.0/16 -j ACCEPT\n", None),
            ("-P INPUT DROP\n-A INPUT -i eth0 -j ACCEPT\n", None),
            ("-P INPUT DROP\n-A INPUT -j of_a_person\n", None),
        ] {
            assert_eq!(chain_of(rules).refuses(443), refuses, "{rules}");
        }
    }
}
