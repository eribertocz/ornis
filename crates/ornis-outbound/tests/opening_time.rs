//! How the time to open a connection is shared between the addresses of a host.

mod support;

use ornis_outbound::{Destination, NetworkFault, OtherHosts, OutboundError};
use std::io::ErrorKind;
use std::time::Duration;
use support::{address, block_on_paused, request, simulated};

#[test]
fn arc_4_4_an_address_that_never_answers_leaves_time_for_the_next() {
    block_on_paused(async {
        let (door, network) = simulated("", OtherHosts::default());
        let allowed = request(Destination::Table, "github.com", 443);
        let addresses = ["198.51.100.7", "198.51.100.8", "198.51.100.9"].map(address);
        network.answers("github.com", [addresses.into()]);
        let never = Some(NetworkFault::Delay(Duration::from_secs(3_600)));
        network.faults([never, never, None]);
        assert!(door.open(&allowed).await.is_ok());
        assert_eq!(network.opened()[0].0.ip(), addresses[2]);
        network.faults([never, never, never]);
        let timed_out = Some(OutboundError::Failed(ErrorKind::TimedOut));
        assert_eq!(door.open(&allowed).await.err(), timed_out);
    });
}

#[test]
fn arc_4_4_the_time_that_an_address_did_not_use_is_for_the_next_ones() {
    block_on_paused(async {
        let after = |seconds| Some(NetworkFault::Delay(Duration::from_secs(seconds)));
        let refused = Some(NetworkFault::Refuse);
        let (three, two) = (
            ["198.51.100.7", "198.51.100.8", "198.51.100.9"],
            ["198.51.100.7", "198.51.100.8"],
        );
        // Of 30 s: all of it after a refusal; a half each of what a refusal left; and the first
        // that never answers takes only its part.
        for (addresses, faults, reached) in [
            (&two[..], &[refused, after(16)][..], Some(1)),
            (&two, &[refused, after(29)], Some(1)),
            (&two, &[refused, after(31)], None),
            (&three, &[refused, after(14), None], Some(1)),
            (&three, &[refused, after(16), after(14)], Some(2)),
            (&three, &[refused, refused, after(29)], Some(2)),
            (&two, &[after(16), after(14)], Some(1)),
            (&two, &[after(16), after(16)], None),
        ] {
            let (door, network) = simulated("", OtherHosts::default());
            let allowed = request(Destination::Table, "github.com", 443);
            network.answers("github.com", [addresses.iter().copied().map(address).collect()]);
            network.faults(faults.iter().copied());
            let opened = door.open(&allowed).await;
            let timed_out = Some(OutboundError::Failed(ErrorKind::TimedOut));
            assert_eq!(
                opened.err(),
                if reached.is_some() { None } else { timed_out },
                "{faults:?}"
            );
            let last = network.opened().last().map(|(reached, _)| reached.ip());
            assert_eq!(
                last,
                reached.map(|position: usize| address(addresses[position])),
                "{faults:?}"
            );
        }
    });
}
