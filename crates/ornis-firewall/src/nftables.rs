//! The table of `ornis` in nftables, the firewall of the kernel of Linux. It only refuses: what it lets
//! through goes on to the tables of the others, so that nothing that a person closed is opened. It is
//! replaced whole in one step, and its rules say nothing of any port that is not of the installation.

use crate::host::FirewallError;
use crate::policy::{Policy, Reach, Transport};
use crate::tool::run;
use std::fmt::Write;

const NFT: &str = "/usr/sbin/nft";
/// The name of the table, of the family `inet`.
pub(crate) const TABLE: &str = "ornis";

fn nft(arguments: &[&str], input: &str) -> Result<String, FirewallError> {
    run(NFT, "nft", arguments, input)
}

/// The numbers as a set of nftables.
fn set<Item: ToString>(items: &[Item]) -> String {
    let items: Vec<String> = items.iter().map(ToString::to_string).collect();
    format!("{{ {} }}", items.join(", "))
}

/// The rules of the ports of one transport.
fn rules(policy: &Policy, transport: Transport) -> String {
    let mut text = String::new();
    let name = transport.as_str();
    let closed = policy.numbers(transport, Reach::Nobody);
    if !closed.is_empty() {
        // Whoever asks is told at once, connections in progress included.
        let refusal = match transport {
            Transport::Tcp => "reject with tcp reset",
            Transport::Udp => "drop",
        };
        let _written = writeln!(text, "    {name} dport {} {refusal}", set(&closed));
    }
    let internal = policy.numbers(transport, Reach::Internal);
    if !internal.is_empty() {
        let ports = set(&internal);
        for (family, is_v4) in [("ip", true), ("ip6", false)] {
            let ranges = policy.ranges.of_family(is_v4);
            let _written = writeln!(text, "    {name} dport {ports} {family} saddr {} accept", set(&ranges));
        }
        if transport == Transport::Tcp {
            // Other programs share the port of the names: what they let in stays theirs (NET-5.9).
            let _written = writeln!(text, "    {name} dport {ports} drop");
        }
    }
    text
}

/// The table for `policy`, which takes the place of the one before in one step.
pub(crate) fn table(policy: &Policy) -> String {
    let rules = rules(policy, Transport::Tcp) + &rules(policy, Transport::Udp);
    format!(
        "table inet {TABLE}\ndelete table inet {TABLE}\ntable inet {TABLE} {{\n  chain arriving {{\n    \
         type filter hook input priority filter - 5; policy accept;\n    iifname \"lo\" accept\n{rules}  }}\n}}\n"
    )
}

/// Whether there is a table with the name of that of `ornis`.
pub(crate) fn exists() -> Result<bool, FirewallError> {
    let tables = nft(&["list", "tables"], "")?;
    Ok(tables.lines().any(|line| line.trim() == format!("table inet {TABLE}")))
}

/// The table as the kernel has it, or `None` when there is none.
pub(crate) fn listed() -> Result<Option<String>, FirewallError> {
    if exists()? {
        nft(&["list", "table", "inet", TABLE], "").map(Some)
    } else {
        Ok(None)
    }
}

/// Put the table for `policy` in the place of the one before.
pub(crate) fn replace(policy: &Policy) -> Result<(), FirewallError> {
    nft(&["-f", "-"], &table(policy)).map(drop)
}

/// Remove the table. One that does not exist is already removed.
pub(crate) fn remove() -> Result<(), FirewallError> {
    nft(
        &["-f", "-"],
        &format!("table inet {TABLE}\ndelete table inet {TABLE}\n"),
    )
    .map(drop)
}

/// Whether another table refuses by itself what no rule of it accepts, besides those that `ufw` and
/// `firewalld` keep: then a person has to open the ports there (INS-5.2).
pub(crate) fn others_refuse(tables: &str) -> bool {
    let mut is_known = false;
    for line in tables.lines() {
        if let Some(name) = line.strip_prefix("table ") {
            let name = name.trim_end_matches(" {");
            // `ufw` writes in the tables of `iptables`, and `firewalld` in its own.
            is_known = matches!(name, "ip filter" | "ip6 filter" | "inet firewalld") || name == format!("inet {TABLE}");
        }
        let is_input = line.contains("hook input") && line.contains("policy drop");
        if is_input && !is_known {
            return true;
        }
    }
    false
}

/// Whether another table of this computer refuses by itself.
pub(crate) fn others_refuse_here() -> Result<bool, FirewallError> {
    Ok(others_refuse(&nft(&["list", "ruleset"], "")?))
}
