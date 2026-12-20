//! The name constraints of the root and the intermediate (NET-2.3).

use ornis_names::ServiceName;
use rcgen::{CidrSubnet, GeneralSubtree, NameConstraints};

/// The constraints that permit only the names of NET-4.1 under the installation and exclude every
/// IPv4 and IPv6 address. rcgen writes the extension as critical (RFC 5280, section 4.2.1.10).
pub fn installation_constraints(names: &[ServiceName]) -> NameConstraints {
    NameConstraints {
        permitted_subtrees: names.iter().map(|name| GeneralSubtree::DnsName(name.host())).collect(),
        excluded_subtrees: vec![
            GeneralSubtree::IpAddress(CidrSubnet::V4([0; 4], [0; 4])),
            GeneralSubtree::IpAddress(CidrSubnet::V6([0; 16], [0; 16])),
        ],
    }
}
