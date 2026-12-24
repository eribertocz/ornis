//! Whether this computer can listen on a port (PRT-2.11).

use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use tokio::net::TcpSocket;

/// Whether `port` is free on `listen` and on the loopback address, where the program reaches the
/// candidate: Windows gives the first even when another program holds the second.
pub fn is_free(listen: IpAddr, port: u16) -> bool {
    [listen, IpAddr::V4(Ipv4Addr::LOCALHOST)]
        .into_iter()
        .all(|address| bind_once(SocketAddr::new(address, port)).is_ok())
}

/// Take `address` and free it again. The socket never listens: no rule of the firewall exists yet,
/// and Windows would ask the person about a program that listens without one (PRT-2.10).
fn bind_once(address: SocketAddr) -> io::Result<()> {
    let socket = match address {
        SocketAddr::V4(_) => TcpSocket::new_v4(),
        SocketAddr::V6(_) => TcpSocket::new_v6(),
    }?;
    // As a listener of the servers does: the closed connections of the run before hold no port.
    #[cfg(unix)]
    socket.set_reuseaddr(true)?;
    socket.bind(address)
}
