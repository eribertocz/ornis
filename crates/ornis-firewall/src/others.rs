//! What a person wrote in the firewall of Linux by hand: whether it refuses the ports of the installation, whose
//! devices then do not arrive (INS-5.2). `ornis` reads it and never changes it.

use crate::host::FirewallError;
use crate::tool::run;
use crate::{firewalld, nftables, ufw};
use std::path::Path;

/// The rules of `iptables` that the kernel keeps apart from nftables, and the tool that shows them.
const LEGACY: [&str; 2] = ["/proc/net/ip_tables_names", "/usr/sbin/iptables-legacy"];

/// One chain that every packet for this computer passes.
#[derive(Debug, Default)]
struct Chain {
    /// Whether it refuses what no rule of it accepts.
    drops: bool,
    /// Its rules, in order.
    rules: Vec<String>,
}

/// The words of `rule` that decide, without what only counts.
fn words(rule: &str) -> Vec<&str> {
    let mut words = rule.split_whitespace().peekable();
    let mut kept = Vec::new();
    while let Some(word) = words.next() {
        if word == "counter" {
            // `packets <n> bytes <n>` follow it.
            while words.peek().is_some_and(|next| matches!(*next, "packets" | "bytes")) {
                let _name_and_number = (words.next(), words.next());
            }
        } else {
            kept.push(word);
        }
    }
    kept
}

impl Chain {
    /// Whether its last rule refuses everything that arrives there.
    fn ends_refusing(&self) -> bool {
        let last = self.rules.last().map(|rule| words(rule)).unwrap_or_default();
        matches!(
            last.as_slice(),
            ["drop" | "reject", ..] | ["-A", "INPUT", "-j", "DROP" | "REJECT", ..]
        )
    }

    /// Whether a rule accepts `port` of TCP.
    fn accepts(&self, port: u16) -> bool {
        let port = port.to_string();
        let names_it = |rule: &String| {
            let words = rule.split([' ', ',', '{', '}']).filter(|word| !word.is_empty());
            let (mut is_it, mut is_accepted) = (false, false);
            for word in words {
                is_it |= word == port;
                is_accepted |= matches!(word, "accept" | "ACCEPT");
            }
            is_it && is_accepted
        };
        self.rules.iter().any(names_it)
    }

    /// Whether a device may not arrive at one of `ports`.
    fn refuses(&self, ports: &[u16]) -> bool {
        (self.drops || self.ends_refusing()) && !ports.iter().all(|port| self.accepts(*port))
    }
}

/// The chains of `tables`, what `nft list ruleset` writes, that every packet for this computer passes, but those of
/// the tables that `is_known`.
fn chains_of(tables: &str, is_known: impl Fn(&str) -> bool) -> Vec<Chain> {
    let (mut chains, mut skips, mut current) = (Vec::new(), false, None::<Chain>);
    let mut is_input = false;
    for line in tables.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix("table ") {
            skips = is_known(name.trim_end_matches('{').trim());
        } else if line.starts_with("chain ") {
            (current, is_input) = (Some(Chain::default()), false);
        } else if line == "}" {
            chains.extend(current.take().filter(|_| is_input && !skips));
        } else if let Some(chain) = &mut current {
            if line.contains("hook input") {
                is_input = true;
                chain.drops = line.contains("policy drop");
            } else if !line.is_empty() && !line.starts_with('#') && !line.starts_with("type ") {
                chain.rules.push(line.to_owned());
            }
        }
    }
    chains
}

/// The chain of `rules`, what `iptables -S INPUT` writes.
fn chain_of_iptables(rules: &str) -> Chain {
    let of_a_rule = |line: &&str| line.starts_with("-A INPUT");
    Chain {
        drops: rules.lines().any(|line| line.trim() == "-P INPUT DROP"),
        rules: rules.lines().filter(of_a_rule).map(str::to_owned).collect(),
    }
}

/// Whether a person refuses one of `ports` of TCP here, besides what `ufw` and `firewalld` do, where `ornis` adds its
/// own rules.
pub(crate) fn refuse(ports: &[u16]) -> Result<bool, FirewallError> {
    let (has_ufw, has_firewalld) = (ufw::is_on(), firewalld::runs());
    let is_known = |table: &str| match table {
        // `ufw` writes in the tables of `iptables`. Without it, they are of a person.
        "ip filter" | "ip6 filter" => has_ufw,
        "inet firewalld" => has_firewalld,
        table => table == format!("inet {}", nftables::TABLE),
    };
    let mut chains = chains_of(&nftables::nft(&["list", "ruleset"], "")?, is_known);
    let [names, tool] = LEGACY.map(Path::new);
    let is_legacy = std::fs::read_to_string(names).is_ok_and(|names| names.lines().any(|name| name == "filter"));
    if is_legacy && !has_ufw && tool.exists() {
        chains.push(chain_of_iptables(&run(LEGACY[1], "iptables", &["-S", "INPUT"], "")?));
    }
    Ok(chains.iter().any(|chain| chain.refuses(ports)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PORTS: [u16; 2] = [80, 443];

    fn refuses(tables: &str) -> bool {
        let chains = chains_of(tables, |table| table == "inet ornis");
        chains.iter().any(|chain| chain.refuses(&PORTS))
    }

    fn table(name: &str, policy: &str, rules: &str) -> String {
        format!(
            "table {name} {{\n\tset a {{\n\t\ttype ipv4_addr\n\t}}\n\n\tchain in {{\n\t\ttype filter hook input priority \
             filter; policy {policy};\n{rules}\t}}\n}}\n"
        )
    }

    #[test]
    fn ins_5_2_what_a_person_wrote_by_hand_refuses_the_ports() {
        assert!(!refuses(""));
        assert!(!refuses(&table("inet mine", "accept", "")));
        assert!(refuses(&table("inet mine", "drop", "\t\ttcp dport 22 accept\n")));
        assert!(refuses(&table("ip filter", "drop", "")), "iptables without ufw");
        assert!(!refuses(&table("inet ornis", "drop", "")));
        // The last rule refuses, whatever the policy says.
        for last in [
            "drop",
            "counter packets 3 bytes 180 drop",
            "reject with icmpx admin-prohibited",
        ] {
            assert!(
                refuses(&table(
                    "inet mine",
                    "accept",
                    &format!("\t\ttcp dport 22 accept\n\t\t{last}\n")
                )),
                "{last}"
            );
        }
        assert!(!refuses(&table("inet mine", "accept", "\t\tip saddr 10.0.0.9 drop\n")));
        // The person opened both ports, together or apart, and not only one.
        let both = "\t\ttcp dport { 80, 443 } counter packets 0 bytes 0 accept\n";
        assert!(!refuses(&table("inet mine", "drop", both)));
        assert!(!refuses(&table(
            "inet mine",
            "drop",
            "\t\ttcp dport 80 accept\n\t\ttcp dport 443 accept\n"
        )));
        assert!(refuses(&table("inet mine", "drop", "\t\ttcp dport 80 accept\n")));
        // A chain of what leaves says nothing.
        let leaves = table("inet mine", "drop", "").replace("hook input", "hook output");
        assert!(!refuses(&leaves));
    }

    #[test]
    fn ins_5_2_the_older_rules_of_iptables() {
        let refuses = |rules: &str| chain_of_iptables(rules).refuses(&PORTS);
        assert!(!refuses("-P INPUT ACCEPT\n"));
        assert!(refuses("-P INPUT DROP\n-A INPUT -p tcp -m tcp --dport 22 -j ACCEPT\n"));
        assert!(refuses(
            "-P INPUT ACCEPT\n-A INPUT -i lo -j ACCEPT\n-A INPUT -j REJECT --reject-with icmp-port-unreachable\n"
        ));
        assert!(!refuses(
            "-P INPUT DROP\n-A INPUT -p tcp -m multiport --dports 80,443 -j ACCEPT\n-A INPUT -j DROP\n"
        ));
    }
}
