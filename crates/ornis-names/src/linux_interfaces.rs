//! The network adapters of Linux, as its kernel shows them in files that every account reads.

use crate::interfaces::{Interface, InterfaceKind};
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};
use std::path::Path;

/// Where every adapter has a folder.
const ADAPTERS: &str = "/sys/class/net";
/// The routes of IPv4. Under `self`, because the unit of `ornis` sees nothing else of `/proc`.
const ROUTES: &str = "/proc/self/net/route";
/// The addresses of IPv6.
const SIXTHS: &str = "/proc/self/net/if_inet6";
/// The kinds of the kernel (`ARPHRD_ETHER` and `ARPHRD_LOOPBACK`).
const ETHERNET: &str = "1";
/// The computer itself.
const LOOPBACK: &str = "772";
/// The bit of a route that is in use.
const IN_USE: u32 = 1;

/// A route of IPv4.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Route {
    interface: String,
    destination: u32,
    mask: u32,
    metric: u32,
}

/// The routes of `table`, the text of [`ROUTES`], that are in use.
fn routes_of(table: &str) -> Vec<Route> {
    let of_line = |line: &str| {
        let fields: Vec<&str> = line.split_whitespace().collect();
        // The kernel writes an address in the order of the processor.
        let address = |field: usize| Some(u32::from_be(u32::from_str_radix(fields.get(field)?, 16).ok()?));
        let flags = u32::from_str_radix(fields.get(3)?, 16).ok()?;
        (flags & IN_USE != 0).then_some(())?;
        Some(Route {
            interface: (*fields.first()?).to_owned(),
            destination: address(1)?,
            mask: address(7)?,
            metric: fields.get(6)?.parse().ok()?,
        })
    };
    table.lines().skip(1).filter_map(of_line).collect()
}

/// The addresses of IPv6 of `table`, the text of [`SIXTHS`], each with the name of its adapter.
fn sixths_of(table: &str) -> Vec<(String, IpAddr)> {
    let of_line = |line: &str| {
        let mut fields = line.split_whitespace();
        let bits = u128::from_str_radix(fields.next()?, 16).ok()?;
        Some((fields.nth(4)?.to_owned(), Ipv6Addr::from_bits(bits).into()))
    };
    table.lines().filter_map(of_line).collect()
}

/// The address of this computer in the network of `route`. A socket only chooses its address when it is
/// given another one: no packet is sent.
fn address_in(route: &Route) -> Option<Ipv4Addr> {
    let other = Ipv4Addr::from_bits(route.destination.checked_add(1)?);
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect(SocketAddr::from((other, 9))).ok()?;
    match socket.local_addr().ok()?.ip() {
        // A VPN may take what goes to that network: then the address is not one of it.
        IpAddr::V4(own) if own.to_bits() & route.mask == route.destination => Some(own),
        _ => None,
    }
}

/// What the adapter in `folder` is, from its files.
fn kind_of(folder: &Path) -> InterfaceKind {
    let read = |file: &str| std::fs::read_to_string(folder.join(file)).unwrap_or_default();
    let is_tunnel = folder.join("tun_flags").exists() || read("uevent").contains("DEVTYPE=wireguard");
    match read("type").trim() {
        LOOPBACK => InterfaceKind::Loopback,
        ETHERNET if folder.join("device").exists() => InterfaceKind::Physical,
        ETHERNET if !is_tunnel => InterfaceKind::Virtual,
        // Any other kind joins two ends: PPP, IP inside IP, WireGuard.
        _ => InterfaceKind::Tunnel,
    }
}

/// Every adapter of this computer that is connected.
pub(crate) fn list() -> io::Result<Vec<Interface>> {
    let routes = routes_of(&std::fs::read_to_string(ROUTES)?);
    // Without IPv6 there is no such file.
    let sixths = sixths_of(&std::fs::read_to_string(SIXTHS).unwrap_or_default());
    let mut interfaces = Vec::new();
    for entry in std::fs::read_dir(ADAPTERS)?.flatten() {
        let (folder, name) = (entry.path(), entry.file_name().to_string_lossy().into_owned());
        let read = |file: &str| std::fs::read_to_string(folder.join(file)).unwrap_or_default();
        // `unknown` is what an adapter without a cable says, such as a tunnel.
        if !matches!(read("operstate").trim(), "up" | "unknown") {
            continue;
        }
        let own = routes.iter().filter(|route| route.interface == name);
        let way_out = own
            .clone()
            .filter(|route| route.mask == 0)
            .map(|route| route.metric)
            .min();
        let near = own.filter(|route| route.mask != 0 && route.mask != u32::MAX);
        let mut addresses: Vec<IpAddr> = near.filter_map(address_in).map(IpAddr::V4).collect();
        addresses.dedup();
        addresses.extend(sixths.iter().filter(|(of, _)| *of == name).map(|(_, address)| *address));
        interfaces.push(Interface {
            kind: kind_of(&folder),
            index: read("ifindex").trim().parse().unwrap_or(0),
            name,
            addresses,
            way_out,
        });
    }
    interfaces.sort_by_key(|interface| interface.index);
    Ok(interfaces)
}

#[cfg(test)]
#[allow(clippy::expect_used, reason = "tests: a failed expectation is a failed test")]
mod tests {
    use super::*;

    #[test]
    fn net_2_8_the_routes_and_the_addresses_that_the_kernel_writes() {
        let table = "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT\n\
                     wlan0\t00000000\t0101A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0\n\
                     wlan0\t0001A8C0\t00000000\t0001\t0\t0\t600\t00FFFFFF\t0\t0\t0\n\
                     old\t0002A8C0\t00000000\t0000\t0\t0\t600\t00FFFFFF\t0\t0\t0\n\
                     damaged\tx\n";
        let network = Ipv4Addr::new(192, 168, 1, 0).to_bits();
        let mask = Ipv4Addr::new(255, 255, 255, 0).to_bits();
        let route = |destination, mask| Route {
            interface: "wlan0".into(),
            destination,
            mask,
            metric: 600,
        };
        if cfg!(target_endian = "little") {
            assert_eq!(routes_of(table), [route(0, 0), route(network, mask)]);
        }
        let sixths = "20010db8000000000000000000000007 03 40 00 80    wlan0\nx\n";
        let expected = ("wlan0".to_owned(), "2001:db8::7".parse().expect("an address"));
        assert_eq!(sixths_of(sixths), [expected]);
        assert!(routes_of("").is_empty() && sixths_of("").is_empty());
    }
}
