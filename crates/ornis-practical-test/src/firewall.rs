//! The rules of the firewall of Windows that the test needs (PRT-2.10); Linux is unchanged.

use crate::candidate::CandidateName;
use ornis_firewall::{Firewall, Protocol, Rule};
use std::path::Path;

/// The name of the rule of the test client and the root pages.
const CLIENT_RULE: &str = "ornis-practical-test";
/// The ports of the test client and the root pages.
const CLIENT_PORTS: &str = "80,443";
/// The name of the rule of the own responder (NET-2.1).
const NAMES_RULE: &str = "ornis-practical-test-names";
/// The port of multicast DNS (RFC 6762).
const NAMES_PORT: &str = "5353";
/// The port of the candidate (NET-4.2).
const CANDIDATE_PORT: &str = "8443";

/// The three rules of PRT-2.10: that of `candidate`, whose program is `candidate_program`, and
/// those of the test client and of the names, for `own_program`, the program `start` runs from.
pub fn test_rules<'a>(candidate: CandidateName, candidate_program: &'a Path, own_program: &'a Path) -> [Rule<'a>; 3] {
    [
        Rule {
            name: candidate.service_name(),
            protocol: Protocol::Tcp,
            ports: CANDIDATE_PORT,
            program: candidate_program,
        },
        Rule {
            name: CLIENT_RULE.to_owned(),
            protocol: Protocol::Tcp,
            ports: CLIENT_PORTS,
            program: own_program,
        },
        Rule {
            name: NAMES_RULE.to_owned(),
            protocol: Protocol::Udp,
            ports: NAMES_PORT,
            program: own_program,
        },
    ]
}

/// Remove every rule of the test, whichever candidate it was started with.
pub fn close_test_rules(firewall: &dyn Firewall) {
    for candidate in CandidateName::ALL {
        firewall.close(&candidate.service_name());
    }
    firewall.close(CLIENT_RULE);
    firewall.close(NAMES_RULE);
}
