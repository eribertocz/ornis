//! The firewall of Windows. For each port of TCP there is a rule that allows the ranges in the private and
//! the domain profiles, one that refuses every other address there, and one that refuses everybody in the
//! public profile: a refusal wins over whatever another rule allows (NET-5.1, NET-5.9).
//!
//! The rules are made with the module of the system for it, which names each by an identifier that no two
//! share, and are read where the system keeps them, in words that no language changes.

use crate::host::{FirewallError, HostFirewall, Made};
use crate::policy::{Policy, Port, Reach, Transport};
use crate::system_programs::{POWERSHELL, system_program};
use serde::Serialize;
use std::collections::BTreeMap;
use std::io::Write;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::process::{Command, Stdio};
use std::sync::{Mutex, PoisonError};

/// What changes the rules: the new ones are there before an old one goes, so that no moment is without a refusal
/// (NET-5.9). It holds no value: they come as JSON, and each is only ever an argument.
const SCRIPT: &str = "$ErrorActionPreference = 'Stop'
Import-Module \"$PSHOME\\Modules\\NetSecurity\\NetSecurity.psd1\"
$change = [Console]::In.ReadToEnd() | ConvertFrom-Json
foreach ($rule in $change.add) {
  New-NetFirewallRule -PolicyStore PersistentStore -Name $rule.id -DisplayName $rule.id -Group 'Ornis' -Direction Inbound -Action $rule.action -Protocol $rule.protocol -LocalPort $rule.port -RemoteAddress $rule.remote -Profile $rule.profile -Enabled True | Out-Null
}
foreach ($rule in $change.remove) {
  Get-NetFirewallRule -PolicyStore PersistentStore -Name $rule -ErrorAction SilentlyContinue | Remove-NetFirewallRule
}";

/// One rule, as the script takes it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct Rule {
    id: String,
    action: &'static str,
    protocol: &'static str,
    port: String,
    remote: Vec<String>,
    profile: Vec<&'static str>,
}

/// What the script does.
#[derive(Serialize)]
struct Change<'change> {
    add: Vec<&'change Rule>,
    remove: Vec<&'change str>,
}

/// The address before and the one after `address`, in its family.
fn neighbors(address: IpAddr) -> (Option<IpAddr>, Option<IpAddr>) {
    match address {
        IpAddr::V4(address) => {
            let bits = address.to_bits();
            let at = |bits: Option<u32>| bits.map(|bits| Ipv4Addr::from_bits(bits).into());
            (at(bits.checked_sub(1)), at(bits.checked_add(1)))
        }
        IpAddr::V6(address) => {
            let bits = address.to_bits();
            let at = |bits: Option<u128>| bits.map(|bits| Ipv6Addr::from_bits(bits).into());
            (at(bits.checked_sub(1)), at(bits.checked_add(1)))
        }
    }
}

/// The first and the last address of `range`, a text such as `10.0.0.0/8`.
fn ends(range: &str) -> Option<(IpAddr, IpAddr)> {
    let (first, prefix) = range.split_once('/')?;
    let (first, prefix) = (first.parse::<IpAddr>().ok()?, prefix.parse::<u32>().ok()?);
    let last = match first {
        IpAddr::V4(first) => Ipv4Addr::from_bits(first.to_bits() | u32::MAX.checked_shr(prefix).unwrap_or(0)).into(),
        IpAddr::V6(first) => Ipv6Addr::from_bits(first.to_bits() | u128::MAX.checked_shr(prefix).unwrap_or(0)).into(),
    };
    Some((first, last))
}

/// Every address of a family but those of `ranges`, in order and none inside another, as pairs.
fn all_but(ranges: &[String], first: IpAddr, last: IpAddr) -> Vec<String> {
    let mut left = Vec::new();
    let mut next = Some(first);
    for (from, to) in ranges.iter().filter_map(|range| ends(range)) {
        if let (Some(start), (Some(end), _)) = (next, neighbors(from))
            && start <= end
        {
            left.push(format!("{start}-{end}"));
        }
        next = neighbors(to).1;
    }
    if let Some(start) = next {
        left.push(format!("{start}-{last}"));
    }
    left
}

/// The rules of `port`: which are allowed, and which refused.
fn rules_of(policy: &Policy, port: &Port) -> Vec<Rule> {
    let base = format!("Ornis-{}-{}", port.transport.as_str(), port.number);
    let rule = |suffix: &str, action, remote, profile| Rule {
        id: format!("{base}-{suffix}"),
        action,
        protocol: match port.transport {
            Transport::Tcp => "TCP",
            Transport::Udp => "UDP",
        },
        port: port.number.to_string(),
        remote,
        profile,
    };
    let any = || vec!["Any".to_owned()];
    let trusted = || vec!["Private", "Domain"];
    let (v4, v6) = (policy.ranges.of_family(true), policy.ranges.of_family(false));
    let mut rules = match port.reach {
        Reach::Nobody => return vec![rule("refuse", "Block", any(), vec!["Any"])],
        Reach::Everybody => vec![rule("allow", "Allow", any(), trusted())],
        Reach::Internal => {
            let mut others = all_but(&v4, Ipv4Addr::UNSPECIFIED.into(), Ipv4Addr::BROADCAST.into());
            let last = Ipv6Addr::from_bits(u128::MAX);
            others.extend(all_but(&v6, Ipv6Addr::UNSPECIFIED.into(), last.into()));
            vec![
                rule("allow", "Allow", [v4, v6].concat(), trusted()),
                rule("refuse", "Block", others, trusted()),
            ]
        }
    };
    if port.transport == Transport::Udp {
        // Other programs share the port of the names (NET-5.9).
        rules.retain(|rule| rule.action == "Allow");
    } else {
        rules.push(rule("refuse-public", "Block", any(), vec!["Public"]));
    }
    rules
}

/// Run the script with `change`.
fn run(change: &Change<'_>) -> Result<(), FirewallError> {
    const TOOL: FirewallError = FirewallError::Tool("powershell");
    let program = system_program(POWERSHELL).ok_or(TOOL)?;
    let modules = program.with_file_name("Modules");
    let input = serde_json::to_vec(change).map_err(|_| TOOL)?;
    let mut command = Command::new(program);
    command
        .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
        // No module of a person takes the place of one of the system.
        .env("PSModulePath", modules)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut running = command.spawn()?;
    if let Some(mut standard_input) = running.stdin.take() {
        // A script that ends before it reads everything says so with its code.
        let _written = standard_input.write_all(&input);
    }
    running.wait()?.success().then_some(()).ok_or(TOOL)
}

/// The policy that was applied, with the rules of `ornis` as the system kept them then.
type Applied = (Policy, BTreeMap<String, String>);

/// The firewall of this computer.
#[derive(Debug, Default)]
pub struct WindowsFirewall {
    applied: Mutex<Option<Applied>>,
}

/// The identifiers of `made`.
fn identifiers<'made>(made: &'made [Made]) -> Vec<&'made str> {
    let of_windows = |made: &'made Made| match made {
        Made::Windows { rule } => Some(rule.as_str()),
        _ => None,
    };
    made.iter().filter_map(of_windows).collect()
}

/// The rules of the system whose identifiers are in `made`.
fn kept(made: &[Made]) -> Result<BTreeMap<String, String>, FirewallError> {
    let own = identifiers(made);
    let mut rules = ornis_windows::firewall_rules()?;
    rules.retain(|identifier, _| own.contains(&identifier.as_str()));
    Ok(rules)
}

/// The rules for `policy`, each with the name that it would like.
fn wanted(policy: &Policy) -> Vec<Rule> {
    policy.ports.iter().flat_map(|port| rules_of(policy, port)).collect()
}

/// `base`, or the first number after it that no rule of `there` has.
fn free_name(base: &str, there: &BTreeMap<String, String>) -> String {
    let mut names = std::iter::once(base.to_owned()).chain((2..=u32::MAX).map(|number| format!("{base}-{number}")));
    names
        .find(|name| !there.contains_key(name))
        .unwrap_or_else(|| base.to_owned())
}

impl HostFirewall for WindowsFirewall {
    /// Every rule gets a name that no other has, also when the same rule is there already: the new one is made
    /// before the old one goes.
    fn plan(&self, policy: &Policy, _recorded: &[Made]) -> Result<Vec<Made>, FirewallError> {
        let there = ornis_windows::firewall_rules()?;
        let names = wanted(policy).into_iter().map(|rule| free_name(&rule.id, &there));
        Ok(names.map(|rule| Made::Windows { rule }).collect())
    }

    fn apply(&self, policy: &Policy, plan: &[Made], recorded: &[Made]) -> Result<(), FirewallError> {
        *self.applied.lock().unwrap_or_else(PoisonError::into_inner) = None;
        let mut rules = wanted(policy);
        let names = identifiers(plan);
        if names.len() != rules.len() {
            return Err(FirewallError::Tool("powershell"));
        }
        for (rule, name) in rules.iter_mut().zip(&names) {
            (*name).clone_into(&mut rule.id);
        }
        // What refuses comes first and goes last.
        let (mut add, allow): (Vec<&Rule>, Vec<&Rule>) = rules.iter().partition(|rule| rule.action == "Block");
        add.extend(allow);
        let old = identifiers(recorded).into_iter().filter(|rule| !names.contains(rule));
        let (mut remove, refuse): (Vec<&str>, Vec<&str>) = old.partition(|rule| rule.contains("-allow"));
        remove.extend(refuse);
        run(&Change { add, remove })?;
        let kept = kept(plan)?;
        if kept.len() != plan.len() {
            return Err(FirewallError::Tool("powershell"));
        }
        *self.applied.lock().unwrap_or_else(PoisonError::into_inner) = Some((policy.clone(), kept));
        Ok(())
    }

    fn is_in_force(&self, policy: &Policy, recorded: &[Made]) -> Result<bool, FirewallError> {
        let kept = kept(recorded)?;
        let applied = self.applied.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(applied
            .as_ref()
            .is_some_and(|(applied, rules)| applied == policy && *rules == kept))
    }

    fn remove(&self, recorded: &[Made]) -> Result<(), FirewallError> {
        *self.applied.lock().unwrap_or_else(PoisonError::into_inner) = None;
        let (mut remove, refuse): (Vec<&str>, Vec<&str>) = identifiers(recorded)
            .into_iter()
            .partition(|rule| rule.contains("-allow"));
        remove.extend(refuse);
        if kept(recorded)?.is_empty() {
            return Ok(());
        }
        run(&Change {
            remove,
            add: Vec::new(),
        })?;
        kept(recorded)?
            .is_empty()
            .then_some(())
            .ok_or(FirewallError::Tool("powershell"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::Ranges;

    #[test]
    fn net_5_1_what_is_refused_is_every_address_but_the_ranges() {
        let ranges = ["10.0.0.0/8", "192.168.0.0/16"].map(str::to_owned);
        let left = all_but(&ranges, Ipv4Addr::UNSPECIFIED.into(), Ipv4Addr::BROADCAST.into());
        assert_eq!(
            left,
            [
                "0.0.0.0-9.255.255.255",
                "11.0.0.0-192.167.255.255",
                "192.169.0.0-255.255.255.255"
            ]
        );
    }

    #[test]
    fn net_5_9_each_rule_has_its_addresses_and_its_profiles() {
        let rules = |transport, reach| {
            let ranges = Ranges::parse(["192.168.0.0/16"]).unwrap_or_else(|_| unreachable!("a private range"));
            let port = Port {
                transport,
                number: 443,
                reach,
            };
            let policy = Policy {
                ranges,
                ports: vec![port],
            };
            let rules = rules_of(&policy, &port).into_iter();
            rules
                .map(|rule| (rule.action, rule.profile, rule.remote == ["Any"]))
                .collect::<Vec<_>>()
        };
        let trusted = || vec!["Private", "Domain"];
        let public = ("Block", vec!["Public"], true);
        assert_eq!(
            rules(Transport::Tcp, Reach::Internal),
            [("Allow", trusted(), false), ("Block", trusted(), false), public.clone()]
        );
        assert_eq!(
            rules(Transport::Tcp, Reach::Everybody),
            [("Allow", trusted(), true), public]
        );
        assert_eq!(rules(Transport::Tcp, Reach::Nobody), [("Block", vec!["Any"], true)]);
        assert_eq!(rules(Transport::Udp, Reach::Internal), [("Allow", trusted(), false)]);
    }
}
