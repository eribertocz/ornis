//! What a chain of a firewall does with a new connection of TCP over IPv4 from another device, when its rules can be
//! decided. A rule with any condition that is not known here is never guessed.

/// What a rule does with what it matches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    /// It lets it in.
    Accept,
    /// It refuses it.
    Refuse,
    /// It decides nothing, as one that only counts.
    Nothing,
    /// Nobody can say it here, as with a jump to another chain.
    Unknown,
}

/// A condition of a rule for one port: whether it holds, or `None` when nobody can say it here.
type Holds = Option<bool>;

/// A rule, whose condition depends on the port alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Rule {
    /// The ranges of ports of TCP that it matches, each with both ends; `None` for every port.
    pub ports: Option<PortSet>,
    /// Whether the rest of its conditions hold.
    pub rest: Holds,
    /// What it does.
    pub action: Action,
}

/// Some ports, or every other one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PortSet {
    /// Ranges with both ends.
    pub ranges: Vec<(u16, u16)>,
    /// Whether it is all but these.
    pub is_inverted: bool,
}

impl PortSet {
    fn has(&self, port: u16) -> bool {
        self.ranges.iter().any(|(first, last)| (*first..=*last).contains(&port)) != self.is_inverted
    }
}

impl Rule {
    fn holds(&self, port: u16) -> Holds {
        match &self.ports {
            Some(ports) if !ports.has(port) => Some(false),
            _ => self.rest,
        }
    }
}

/// One chain that every packet for this computer passes.
#[derive(Debug, Default)]
pub(crate) struct Chain {
    /// Whether it refuses what no rule of it decides.
    pub drops: bool,
    /// Its rules, in order.
    pub rules: Vec<Rule>,
}

impl Chain {
    /// Whether a device may not arrive at `port`, or `None` when it cannot be decided.
    pub(crate) fn refuses(&self, port: u16) -> Option<bool> {
        let policy = Rule {
            ports: None,
            rest: Some(true),
            action: if self.drops { Action::Refuse } else { Action::Accept },
        };
        // What the rules before may have done already, when nobody can say whether they hold.
        let (mut may_accept, mut may_refuse) = (false, false);
        for rule in self.rules.iter().chain([&policy]) {
            let holds = rule.holds(port);
            if holds == Some(false) || rule.action == Action::Nothing {
                continue;
            }
            match (rule.action, holds) {
                (Action::Accept, Some(true)) => return (!may_refuse).then_some(false),
                (Action::Refuse, Some(true)) => return (!may_accept).then_some(true),
                (Action::Accept, _) => may_accept = true,
                (Action::Refuse, _) => may_refuse = true,
                _ => return None,
            }
        }
        None
    }
}

/// The range of ports `text`, `80` or `80-90`, whose ends `between` separates.
pub(crate) fn range(text: &str, between: char) -> Option<(u16, u16)> {
    let (first, last) = text.split_once(between).unwrap_or((text, text));
    Some((first.parse().ok()?, last.parse().ok()?))
}

/// Whether one of the states of a connection in `states` is that of a new one.
pub(crate) fn is_of_a_new_one<'state>(mut states: impl Iterator<Item = &'state str>) -> bool {
    states.any(|state| state.eq_ignore_ascii_case("new"))
}

/// The words of `line`, where what is between quotes is one word, with its first quote.
pub(crate) fn words(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    for (number, part) in line.split('"').enumerate() {
        if number % 2 == 1 {
            words.push(format!("\"{part}"));
        } else {
            words.extend(part.split_whitespace().map(str::to_owned));
        }
    }
    words
}
