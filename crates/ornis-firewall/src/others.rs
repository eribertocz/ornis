//! What a person wrote in the firewall of Linux by hand: whether it refuses the ports of the installation, whose
//! devices then do not arrive (INS-5.2). `ornis` reads it and never changes it, and says nothing of what it cannot
//! decide: the device that arrives is the proof (INS-5.5).

use crate::chain::{Action, Chain, PortSet, Rule, is_of_a_new_one, range, words};
use crate::host::FirewallError;
use crate::tool::run;
use crate::{firewalld, iptables, nftables, ufw};
use std::path::Path;
use std::slice::Iter;

/// The rules of `iptables` that the kernel keeps apart from nftables, and the tool that shows them.
const LEGACY: [&str; 2] = ["/proc/net/ip_tables_names", "/usr/sbin/iptables-legacy"];

/// The next words of a rule.
type Words<'rule> = std::iter::Peekable<Iter<'rule, String>>;

/// The values after a word that names them: one, or those of a set between braces.
fn values<'rule>(words: &mut Words<'rule>) -> Vec<&'rule str> {
    let Some(first) = words.next() else { return Vec::new() };
    if first != "{" {
        return first.split(',').collect();
    }
    let inside = words.by_ref().take_while(|word| *word != "}");
    inside
        .map(|word| word.trim_end_matches(','))
        .filter(|word| !word.is_empty())
        .collect()
}

/// Take the number that follows `name`, when that is the next word.
fn skip(words: &mut Words<'_>, name: &str) {
    if words.next_if(|word| *word == name).is_some() {
        let _number = words.next();
    }
}

/// The ports of `tcp dport`, when each is a number.
fn ports(words: &mut Words<'_>) -> Option<PortSet> {
    let is_inverted = words.next_if(|word| *word == "!=").is_some();
    let ranges: Option<Vec<(u16, u16)>> = values(words).into_iter().map(|text| range(text, '-')).collect();
    Some(PortSet {
        ranges: ranges.filter(|ranges| !ranges.is_empty())?,
        is_inverted,
    })
}

/// Take the word after the condition that was read, and say whether `holds` for the values that follow; nobody can say it
/// for the opposite of them, nor for a map.
fn named(words: &mut Words<'_>, holds: impl Fn(&[&str]) -> bool) -> Option<bool> {
    let _name = words.next();
    let is_plain = words.peek().is_some_and(|word| *word != "!=" && *word != "vmap");
    is_plain.then(|| holds(&values(words)))
}

/// Whether the condition that begins with `word` holds for a new connection of TCP over IPv4 from another device. The
/// words that follow it are taken from `words` when they are known.
fn condition(word: &str, words: &mut Words<'_>) -> Option<bool> {
    let next = words.peek().map_or("", |next| next.as_str());
    match (word, next) {
        ("counter", _) => {
            skip(words, "packets");
            skip(words, "bytes");
            Some(true)
        }
        ("comment", _) => {
            let _text = words.next();
            Some(true)
        }
        ("ct", "state") => named(words, |states| is_of_a_new_one(states.iter().copied())),
        ("meta", "l4proto") | ("ip", "protocol") => {
            named(words, |names| names.iter().any(|name| matches!(*name, "tcp" | "6")))
        }
        ("iifname" | "iif", "\"lo") => Some(false),
        ("udp" | "icmp" | "icmpv6" | "igmp" | "ip6" | "sctp" | "dccp" | "esp" | "ah", _) => Some(false),
        _ => None,
    }
}

/// The rule `line` as `nft list ruleset` writes it.
fn rule_of(line: &str) -> Rule {
    let line = words(line);
    let mut words = line.iter().peekable();
    let mut rule = Rule {
        ports: None,
        rest: Some(true),
        action: Action::Nothing,
    };
    while let Some(word) = words.next() {
        rule.action = match word.as_str() {
            "accept" => Action::Accept,
            "drop" | "reject" => Action::Refuse,
            "jump" | "goto" | "return" | "queue" | "vmap" => Action::Unknown,
            word => {
                let is_first = rule.ports.is_none() && word == "tcp";
                let holds = if is_first && words.next_if(|next| *next == "dport").is_some() {
                    rule.ports = ports(&mut words);
                    rule.ports.is_some().then_some(true)
                } else {
                    condition(word, &mut words)
                };
                // One condition that does not hold is enough, whatever the others are.
                rule.rest = match (rule.rest, holds) {
                    (Some(false), _) | (_, Some(false)) => Some(false),
                    (Some(true), Some(true)) => Some(true),
                    _ => None,
                };
                continue;
            }
        };
        break;
    }
    rule
}

/// The chains of `tables`, what `nft list ruleset` writes, that every packet of IPv4 for this computer passes, but
/// those of the tables that `is_known`.
fn chains_of(tables: &str, is_known: impl Fn(&str) -> bool) -> Vec<Chain> {
    let (mut chains, mut skips, mut current) = (Vec::new(), false, None::<Chain>);
    let mut is_input = false;
    for line in tables.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix("table ") {
            let name = name.trim_end_matches('{').trim();
            let is_of_v4 = name.starts_with("inet ") || name.starts_with("ip ");
            skips = !is_of_v4 || is_known(name);
        } else if line.starts_with("chain ") {
            (current, is_input) = (Some(Chain::default()), false);
        } else if line == "}" {
            chains.extend(current.take().filter(|_| is_input && !skips));
        } else if let Some(chain) = &mut current {
            if line.contains("hook input") {
                is_input = true;
                chain.drops = line.contains("policy drop");
            } else if !line.is_empty() && !line.starts_with('#') && !line.starts_with("type ") {
                chain.rules.push(rule_of(line));
            }
        }
    }
    chains
}

/// Whether `chains` refuse one of `ports`, or `None` when no refusal is sure and something cannot be decided.
fn refuse_one(chains: &[Chain], ports: &[u16]) -> Option<bool> {
    let decided = chains
        .iter()
        .flat_map(|chain| ports.iter().map(|port| chain.refuses(*port)));
    let decided: Vec<Option<bool>> = decided.collect();
    if decided.contains(&Some(true)) {
        Some(true)
    } else {
        (!decided.contains(&None)).then_some(false)
    }
}

/// Whether a person refuses one of `ports` of TCP here, besides what `ufw` and `firewalld` do, where `ornis` adds its
/// own rules.
pub(crate) fn refuse(ports: &[u16]) -> Result<Option<bool>, FirewallError> {
    let (has_ufw, has_firewalld) = (ufw::is_on(), firewalld::runs());
    let is_known = |table: &str| match table {
        // `ufw` writes in the tables of `iptables`. Without it, they are of a person.
        "ip filter" => has_ufw,
        "inet firewalld" => has_firewalld,
        table => table == format!("inet {}", nftables::TABLE),
    };
    let mut chains = chains_of(&nftables::nft(&["list", "ruleset"], "")?, is_known);
    let [names, tool] = LEGACY.map(Path::new);
    let is_legacy = std::fs::read_to_string(names).is_ok_and(|names| names.lines().any(|name| name == "filter"));
    if is_legacy && !has_ufw && tool.exists() {
        chains.push(iptables::chain_of(&run(LEGACY[1], "iptables", &["-S", "INPUT"], "")?));
    }
    Ok(refuse_one(&chains, ports))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PORTS: [u16; 2] = [80, 443];

    fn refuses(tables: &str) -> Option<bool> {
        refuse_one(&chains_of(tables, |table| table == "inet ornis"), &PORTS)
    }

    fn table(name: &str, policy: &str, rules: &[&str]) -> String {
        let rules: String = rules.iter().map(|rule| format!("\t\t{rule}\n")).collect();
        format!(
            "table {name} {{\n\tset a {{\n\t\ttype ipv4_addr\n\t}}\n\n\tchain in {{\n\t\ttype filter hook input priority \
             filter; policy {policy};\n{rules}\t}}\n}}\n"
        )
    }

    /// The table of a person that refuses by itself, with `rules`.
    fn dropping(rules: &[&str]) -> Option<bool> {
        refuses(&table("inet mine", "drop", rules))
    }

    #[test]
    fn ins_5_2_what_a_person_refuses_by_hand() {
        assert_eq!(dropping(&[]), Some(true));
        assert_eq!(
            refuses(&table("ip filter", "drop", &[])),
            Some(true),
            "iptables without ufw"
        );
        for rules in [
            &["tcp dport 22 accept"][..],
            &["tcp dport 80 accept"],
            &["udp dport 443 accept", "tcp dport 80 accept"],
            &["tcp dport 22 counter packets 80 bytes 443 accept"],
            &[
                "iifname \"lo\" accept",
                "ct state established,related accept",
                "ip protocol icmp accept",
            ],
            &[
                "ct state { established, related } accept",
                "tcp dport != { 80, 443 } accept",
            ],
            &["tcp dport 22 accept comment \"443 and 80 accept\""],
            &["tcp dport 443 ip6 saddr fd00::/8 accept"],
        ] {
            assert_eq!(dropping(rules), Some(true), "{rules:?}");
        }
        // The last rule refuses, whatever the policy says.
        for last in [
            "drop",
            "counter packets 3 bytes 180 drop",
            "reject with icmpx admin-prohibited",
        ] {
            let written = table("inet mine", "accept", &["tcp dport 22 accept", last]);
            assert_eq!(refuses(&written), Some(true), "{last}");
        }
    }

    #[test]
    fn ins_5_2_what_a_person_opened_by_hand() {
        assert_eq!(refuses(""), Some(false));
        assert_eq!(refuses(&table("inet mine", "accept", &[])), Some(false));
        assert_eq!(refuses(&table("inet ornis", "drop", &[])), Some(false));
        assert_eq!(
            refuses(&table("ip6 filter", "drop", &[])),
            Some(false),
            "the names have no IPv6"
        );
        for rules in [
            &["tcp dport { 80, 443 } counter packets 0 bytes 0 accept"][..],
            &["tcp dport 80 accept", "tcp dport 443 accept"],
            &["tcp dport 1-65535 accept"],
            &["tcp dport { 22, 80-443 } accept"],
            &["meta l4proto tcp accept"],
            &["ct state new tcp dport { 80, 443 } accept"],
            &["udp dport 53 drop", "accept"],
        ] {
            assert_eq!(dropping(rules), Some(false), "{rules:?}");
        }
        // A chain of what leaves says nothing.
        let leaves = table("inet mine", "drop", &[]).replace("hook input", "hook output");
        assert_eq!(refuses(&leaves), Some(false));
    }

    #[test]
    fn ins_5_2_what_cannot_be_decided_is_not_known() {
        for rules in [
            &["ip saddr 192.168.0.0/16 accept"][..],
            &["ip saddr 192.168.0.0/16 tcp dport { 80, 443 } accept"],
            &["iifname \"eth0\" accept"],
            &["jump of_a_person"],
            &["tcp dport vmap { 80 : accept, 443 : accept }"],
            &["ct state vmap { established : accept, new : jump mine }"],
            &["tcp dport @mine accept"],
            &["limit rate 3/minute tcp dport { 80, 443 } accept"],
            &["tcp dport 80 accept", "ip saddr != 10.0.0.9 accept"],
        ] {
            assert_eq!(dropping(rules), None, "{rules:?}");
        }
        let one_device = table("inet mine", "accept", &["ip saddr 10.0.0.9 drop"]);
        assert_eq!(refuses(&one_device), None);
        // A refusal that is sure needs no more, wherever the other rule is.
        assert_eq!(dropping(&["tcp dport 443 drop", "jump of_a_person"]), Some(true));
        assert_eq!(dropping(&["jump of_a_person", "tcp dport 443 drop"]), None);
    }
}
