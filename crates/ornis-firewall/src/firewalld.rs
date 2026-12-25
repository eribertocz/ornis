//! `firewalld`, the firewall of Fedora, Red Hat and SUSE, when it runs. It refuses by itself, after the
//! table of `ornis`, so the ranges are also allowed there: in every zone in use, now and at its next
//! start, without a reload, which would drop what others added only until then.

use crate::host::{FirewallError, Made};
use crate::policy::{Policy, Reach, Transport};
use crate::tool::run;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const CLIENT: &str = "/usr/bin/firewall-cmd";
/// The client that works while it does not run.
const OFFLINE: &str = "/usr/bin/firewall-offline-cmd";
/// The zones that somebody changed.
const ZONES: &str = "/etc/firewalld/zones";

fn client(arguments: &[&str]) -> Result<String, FirewallError> {
    run(CLIENT, "firewall-cmd", arguments, "")
}

/// Whether it is installed and runs.
pub(crate) fn runs() -> bool {
    Path::new(CLIENT).exists() && client(&["--state"]).is_ok()
}

/// The rich rules for `policy`, as `firewalld` writes them.
pub(crate) fn wanted(policy: &Policy) -> Vec<String> {
    let mut rules = Vec::new();
    for transport in [Transport::Tcp, Transport::Udp] {
        let to = |port: u16| format!("port port=\"{port}\" protocol=\"{}\" accept", transport.as_str());
        let mut internal = policy.numbers(transport, Reach::Internal);
        internal.extend(policy.numbers(transport, Reach::Nobody));
        for port in internal {
            for (family, is_v4) in [("ipv4", true), ("ipv6", false)] {
                let ranges = policy.ranges.of_family(is_v4).into_iter();
                rules.extend(
                    ranges.map(|range| format!("rule family=\"{family}\" source address=\"{range}\" {}", to(port))),
                );
            }
        }
        let open = policy.numbers(transport, Reach::Everybody).into_iter();
        rules.extend(open.map(|port| format!("rule {}", to(port))));
    }
    rules
}

/// The zones of `active`, what `--get-active-zones` writes: a name at the start of a line, and what is in
/// it below, further in.
pub(crate) fn zones_of(active: &str) -> BTreeSet<String> {
    let names = active.lines().filter(|line| !line.starts_with([' ', '\t']));
    let names = names.filter_map(|line| line.split_whitespace().next());
    names.filter(|name| is_zone(name)).map(str::to_owned).collect()
}

/// Whether `name` is the plain name of a zone, so that it is no other option and no path.
fn is_zone(name: &str) -> bool {
    let allowed = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_');
    !name.is_empty() && !name.starts_with('-') && name.bytes().all(allowed)
}

fn file_of(zone: &str) -> PathBuf {
    Path::new(ZONES).join(format!("{zone}.xml"))
}

/// What `ornis` makes in `zone`, where `there` are the rules that it has.
pub(crate) fn plan(zone: &str, wanted: &[String], there: &str, recorded: &[Made]) -> Vec<Made> {
    let there: BTreeSet<&str> = there.lines().map(str::trim).collect();
    let made = |rule: &String| Made::Firewalld {
        zone: zone.to_owned(),
        rule: rule.clone(),
    };
    let rules = wanted.iter().map(|rule| (there.contains(rule.as_str()), made(rule)));
    rules
        .filter(|(is_there, made)| !is_there || recorded.contains(made))
        .map(|(_, made)| made)
        .collect()
}

/// The plan for `policy` on this computer. While it does not run, what was made stays in its files, for
/// its next start.
pub(crate) fn plan_here(policy: &Policy, recorded: &[Made]) -> Result<Vec<Made>, FirewallError> {
    if !runs() {
        return Ok(recorded.iter().filter(|made| is_of_firewalld(made)).cloned().collect());
    }
    let mut zones = zones_of(&client(&["--get-active-zones"])?);
    zones.extend(zones_of(&client(&["--get-default-zone"])?));
    let there = Tool { is_running: true }.zones()?;
    let wanted = wanted(policy);
    let mut made = Vec::new();
    for zone in &zones {
        let in_zone = format!("--zone={zone}");
        // A rule that is there only now, or only at the next start, is of another too.
        let now = client(&[&in_zone, "--list-rich-rules"])?;
        // One that a person deleted for the next start is still in use until then.
        let is_kept = there.later.contains(zone);
        let later = if is_kept {
            client(&["--permanent", &in_zone, "--list-rich-rules"])?
        } else {
            String::new()
        };
        let rules = plan(zone, &wanted, &format!("{now}\n{later}"), recorded);
        if rules.is_empty() {
            continue;
        }
        let known = recorded
            .iter()
            .find(|made| matches!(made, Made::FirewalldZone { zone: known, .. } if known == zone));
        if let Some(known) = known {
            made.push(known.clone());
        } else if is_kept && !file_of(zone).exists() {
            made.push(Made::FirewalldZone {
                zone: zone.clone(),
                before: client(&["--permanent", &format!("--info-zone={zone}")])?,
            });
        }
        made.extend(rules);
    }
    Ok(made)
}

/// Whether `made` is of `firewalld`.
pub(crate) const fn is_of_firewalld(made: &Made) -> bool {
    matches!(made, Made::Firewalld { .. } | Made::FirewalldZone { .. })
}

/// The rules among `made`, by their zone.
fn by_zone<'made>(made: &[&'made Made]) -> BTreeMap<&'made str, Vec<&'made str>> {
    let mut zones: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for made in made {
        if let Made::Firewalld { zone, rule } = made {
            zones.entry(zone).or_default().push(rule);
        }
    }
    zones
}

/// The names of the zones, now and at the next start.
struct Zones {
    now: BTreeSet<String>,
    later: BTreeSet<String>,
}

/// What changes the zones: the daemon while it runs, or its files while it does not.
struct Tool {
    is_running: bool,
}

impl Tool {
    /// The one that works now.
    fn here() -> Self {
        Self { is_running: runs() }
    }

    /// Do `arguments` for its next start.
    fn later(&self, arguments: &[&str]) -> Result<String, FirewallError> {
        if self.is_running {
            client(&[&["--permanent"], arguments].concat())
        } else {
            run(OFFLINE, "firewall-offline-cmd", arguments, "")
        }
    }

    /// The zones that there are, now and at its next start. A person may have deleted one with a rule of `ornis`:
    /// nothing is left to change in it (NET-5.9).
    fn zones(&self) -> Result<Zones, FirewallError> {
        let words = |text: &str| text.split_whitespace().map(str::to_owned).collect::<BTreeSet<String>>();
        let later = words(&self.later(&["--get-zones"])?);
        let now = if self.is_running {
            words(&client(&["--get-zones"])?)
        } else {
            BTreeSet::new()
        };
        Ok(Zones { now, later })
    }

    /// Do `option` with every rule of `made`, now and for its next start.
    fn change(&self, option: &str, made: &[&Made]) -> Result<(), FirewallError> {
        let zones = self.zones()?;
        for (zone, rules) in by_zone(made) {
            let in_zone = format!("--zone={zone}");
            let rules: Vec<String> = rules.iter().map(|rule| format!("{option}={rule}")).collect();
            let mut arguments = vec![in_zone.as_str()];
            arguments.extend(rules.iter().map(String::as_str));
            if zones.now.contains(zone) {
                client(&arguments)?;
            }
            if zones.later.contains(zone) {
                self.later(&arguments)?;
            }
        }
        Ok(())
    }

    /// Bring `zone` back to the file of the system, when it says the same as `before`.
    fn forget_zone(&self, zone: &str, before: &str) -> Result<(), FirewallError> {
        let is_as_before = self.later(&[&format!("--info-zone={zone}")])?.trim() == before.trim();
        if is_as_before && file_of(zone).exists() {
            if self.is_running {
                self.later(&[&format!("--load-zone-defaults={zone}")])?;
            } else {
                // Nobody has it open, and it says the same as that of the system.
                std::fs::remove_file(file_of(zone))?;
            }
            // The copy that it keeps of a file that was never there.
            let _removed = std::fs::remove_file(Path::new(ZONES).join(format!("{zone}.xml.old")));
        }
        Ok(())
    }
}

/// Add the rules of `made`.
pub(crate) fn add(made: &[&Made]) -> Result<(), FirewallError> {
    if !by_zone(made).is_empty() && runs() {
        Tool::here().change("--add-rich-rule", made)?;
    }
    Ok(())
}

/// Whether every rule of `made` is in force now. While it does not run it refuses nothing.
pub(crate) fn has(made: &[Made]) -> Result<bool, FirewallError> {
    let made: Vec<&Made> = made.iter().collect();
    let zones = by_zone(&made);
    if zones.is_empty() || !runs() {
        return Ok(true);
    }
    let there = Tool { is_running: true }.zones()?;
    for (zone, rules) in zones {
        if !there.now.contains(zone) {
            // A person deleted it: another zone is in use, and gets its rules.
            return Ok(false);
        }
        let there = client(&[&format!("--zone={zone}"), "--list-rich-rules"])?;
        if !rules.iter().all(|rule| there.lines().any(|line| line.trim() == *rule)) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Remove `made`, also while it does not run. The file of a zone that did not exist, and in which nobody
/// else changed anything, goes too.
pub(crate) fn remove(made: &[&Made]) -> Result<(), FirewallError> {
    if made.is_empty() || !Path::new(CLIENT).exists() {
        return Ok(());
    }
    let tool = Tool::here();
    tool.change("--remove-rich-rule", made)?;
    let zones = tool.zones()?;
    for made in made {
        if let Made::FirewalldZone { zone, before } = made
            && zones.later.contains(zone)
        {
            tool.forget_zone(zone, before)?;
        }
    }
    Ok(())
}
