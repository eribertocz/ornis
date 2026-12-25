//! The network adapters of Windows and their addresses (NET-2.8, NET-5.1).

use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use windows_sys::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, ERROR_NO_DATA, NO_ERROR};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST,
    GetAdaptersAddresses, GetIfEntry2, IF_TYPE_ETHERNET_CSMACD, IF_TYPE_IEEE80211, IF_TYPE_SOFTWARE_LOOPBACK,
    IP_ADAPTER_ADDRESSES_LH, MIB_IF_ROW2,
};
use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows_sys::Win32::Networking::WinSock::{
    AF_INET, AF_INET6, AF_UNSPEC, SOCKADDR_IN, SOCKADDR_IN6, SOCKET_ADDRESS,
};

/// How often the list is asked again because it grew meanwhile.
const TRIES: usize = 8;
/// The bit of `MIB_IF_ROW2` that says that an adapter is a device of the computer (`HardwareInterface`).
const HARDWARE: u8 = 1;
/// How the adapters of the virtual switches of Windows describe themselves, in every language.
const SWITCH: &str = "Hyper-V Virtual Ethernet Adapter";

/// What an adapter is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdapterKind {
    /// A device of the computer.
    Physical,
    /// That of a virtual switch, which may have taken the place of a device.
    Virtual,
    /// Any other that a program made: a VPN.
    Tunnel,
    /// The computer itself.
    Loopback,
}

/// One adapter that is connected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Adapter {
    /// The name that a person gave it.
    pub name: String,
    /// Its number.
    pub index: u32,
    /// What it is.
    pub kind: AdapterKind,
    /// Its addresses.
    pub addresses: Vec<IpAddr>,
    /// How far the way to other networks through it is, when it has one.
    pub way_out: Option<u32>,
}

/// The zero-terminated text at `text`.
///
/// # Safety
///
/// `text` is null, or points to a zero-terminated text that lives until the call returns.
// SAFETY: the caller keeps what "Safety" above states; every call says why it does.
unsafe fn text_at(text: *const u16) -> String {
    if text.is_null() {
        return String::new();
    }
    let mut length = 0;
    // SAFETY: every unit up to the final zero may be read, as the caller states.
    while unsafe { *text.add(length) } != 0 {
        length += 1;
    }
    // SAFETY: `text` has `length` units before its zero, as just counted.
    String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(text, length) })
}

/// The address that `address` holds, when it is of IP.
///
/// # Safety
///
/// The pointer of `address` is null, or points to an address of the family that it states, which lives until
/// the call returns.
// SAFETY: the caller keeps what "Safety" above states; every call says why it does.
unsafe fn ip_of(address: &SOCKET_ADDRESS) -> Option<IpAddr> {
    if address.lpSockaddr.is_null() {
        return None;
    }
    // SAFETY: every address begins with its family, as the caller states.
    match unsafe { (*address.lpSockaddr).sa_family } {
        AF_INET => {
            // SAFETY: of that family, it is a `SOCKADDR_IN`, whose union is four bytes in any of its forms.
            let bits = unsafe { (*address.lpSockaddr.cast::<SOCKADDR_IN>()).sin_addr.S_un.S_addr };
            Some(Ipv4Addr::from_bits(u32::from_be(bits)).into())
        }
        AF_INET6 => {
            // SAFETY: of that family, it is a `SOCKADDR_IN6`, whose union is sixteen bytes in any of its forms.
            let bytes = unsafe { (*address.lpSockaddr.cast::<SOCKADDR_IN6>()).sin6_addr.u.Byte };
            Some(Ipv6Addr::from(bytes).into())
        }
        _ => None,
    }
}

/// What the adapter number `index`, of the type `kind` and called `description` by its program, is.
fn kind_of(index: u32, kind: u32, description: &str) -> AdapterKind {
    if kind == IF_TYPE_SOFTWARE_LOOPBACK {
        return AdapterKind::Loopback;
    }
    let mut row = MIB_IF_ROW2 {
        InterfaceIndex: index,
        ..MIB_IF_ROW2::default()
    };
    // SAFETY: `row` says which adapter is asked for, and receives one structure of its own size.
    let is_read = unsafe { GetIfEntry2(&mut row) } == NO_ERROR;
    let is_device = is_read && row.InterfaceAndOperStatusFlags._bitfield & HARDWARE != 0;
    match kind {
        IF_TYPE_ETHERNET_CSMACD | IF_TYPE_IEEE80211 if is_device => AdapterKind::Physical,
        IF_TYPE_ETHERNET_CSMACD if description.starts_with(SWITCH) => AdapterKind::Virtual,
        _ => AdapterKind::Tunnel,
    }
}

/// The list of the system, in units of eight bytes so that its structures are aligned.
fn asked() -> io::Result<Vec<u64>> {
    const WANTED: u32 =
        GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER | GAA_FLAG_INCLUDE_GATEWAYS;
    let mut bytes = 16_384u32;
    for _ in 0..TRIES {
        let mut list = vec![0u64; bytes as usize / 8 + 1];
        let family = u32::from(AF_UNSPEC);
        let (place, reserved) = (list.as_mut_ptr().cast(), std::ptr::null());
        // SAFETY: `list` has at least `bytes` bytes, and the reserved pointer is null.
        let status = unsafe { GetAdaptersAddresses(family, WANTED, reserved, place, &mut bytes) };
        match status {
            NO_ERROR => return Ok(list),
            ERROR_NO_DATA => return Ok(Vec::new()),
            ERROR_BUFFER_OVERFLOW => {}
            status => return Err(io::Error::from_raw_os_error(status.cast_signed())),
        }
    }
    Err(io::ErrorKind::WouldBlock.into())
}

/// Every adapter of this computer that is connected.
pub fn adapters() -> io::Result<Vec<Adapter>> {
    let list = asked()?;
    let mut adapters = Vec::new();
    let mut next: *const IP_ADAPTER_ADDRESSES_LH = if list.is_empty() {
        std::ptr::null()
    } else {
        list.as_ptr().cast()
    };
    while !next.is_null() {
        // SAFETY: the system wrote a list of these structures in `list`, which lives until the end.
        let adapter = unsafe { &*next };
        next = adapter.Next;
        if adapter.OperStatus != IfOperStatusUp {
            continue;
        }
        let mut addresses = Vec::new();
        let mut unicast = adapter.FirstUnicastAddress;
        while !unicast.is_null() {
            // SAFETY: it is one of the list of the addresses of this adapter, in the same buffer.
            let one = unsafe { &*unicast };
            // SAFETY: the address of the structure is in the same buffer, of the family that it states.
            addresses.extend(unsafe { ip_of(&one.Address) });
            unicast = one.Next;
        }
        // SAFETY: the number is in a union whose other form is one number that holds it.
        let index = unsafe { adapter.Anonymous1.Anonymous.IfIndex };
        // SAFETY: both texts are zero-terminated and in the same buffer.
        let (name, description) = unsafe { (text_at(adapter.FriendlyName), text_at(adapter.Description)) };
        adapters.push(Adapter {
            name,
            index,
            kind: kind_of(index, adapter.IfType, &description),
            addresses,
            way_out: (!adapter.FirstGatewayAddress.is_null()).then_some(adapter.Ipv4Metric),
        });
    }
    Ok(adapters)
}
