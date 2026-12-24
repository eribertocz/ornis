//! What the second computer of a test runs: with nothing but the standard library, so that the smallest system runs
//! it. `asker ask <question>` sends a question of multicast DNS, given in hexadecimal, and writes every answer with
//! its sender; `asker reach <address>` says whether a connection is accepted.

use std::net::{TcpStream, UdpSocket};
use std::time::{Duration, Instant};

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    match (arguments[1].as_str(), arguments[2].as_str()) {
        ("ask", question) => ask(question),
        ("reach", address) => {
            let address = address.parse().expect("an address");
            if TcpStream::connect_timeout(&address, Duration::from_secs(2)).is_ok() {
                println!("reached");
            }
        }
        _ => std::process::exit(2),
    }
    println!("end");
}

fn ask(question: &str) {
    let digits = (0..question.len()).step_by(2).map(|start| &question[start..start + 2]);
    let question: Vec<u8> = digits
        .map(|two| u8::from_str_radix(two, 16).expect("hexadecimal"))
        .collect();
    let socket = UdpSocket::bind("0.0.0.0:0").expect("a socket");
    let mut message = [0; 9000];
    for _ in 0..3 {
        socket.send_to(&question, "224.0.0.251:5353").expect("sent");
        let asked = Instant::now();
        while let Some(left) = Duration::from_secs(1)
            .checked_sub(asked.elapsed())
            .filter(|left| !left.is_zero())
        {
            socket.set_read_timeout(Some(left)).expect("a limit");
            if let Ok((length, sender)) = socket.recv_from(&mut message) {
                let digits: String = message[..length].iter().map(|byte| format!("{byte:02x}")).collect();
                println!("heard {} {digits}", sender.ip());
            }
        }
    }
}
