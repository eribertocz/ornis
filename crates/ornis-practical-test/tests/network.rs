//! The category of the network of Windows (PRT-2.12).

use ornis_practical_test::network::{NetworkCategory, category_script, parse_category};
use std::net::{IpAddr, Ipv4Addr};

#[test]
fn prt_2_12_the_category_is_a_number_whatever_the_language_of_windows() {
    assert_eq!(parse_category(b"0\r\n"), Some(NetworkCategory::Public));
    assert_eq!(parse_category(b"1\r\n"), Some(NetworkCategory::Private));
    assert_eq!(parse_category(b"2\r\n"), Some(NetworkCategory::Domain));
    for unread in [&b""[..], b"3", b"1\r\n0\r\n", b"Privada", b"\xFF"] {
        assert_eq!(parse_category(unread), None);
    }
}

#[test]
fn prt_2_12_the_category_asked_is_that_of_the_interface_of_the_address() {
    let script = category_script(IpAddr::V4(Ipv4Addr::new(192, 0, 2, 10)));
    assert!(script.contains("IPAddress = ''192.0.2.10''"));
}

#[cfg(windows)]
#[test]
fn prt_2_12_an_address_of_no_interface_has_no_category() {
    let address = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 10));
    assert_eq!(ornis_practical_test::network::system_network_category(address), None);
}
