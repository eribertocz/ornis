//! An exchange over HTTPS with ends that are hostile (IDP-2.1, ENG-1.14).
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

mod support;

use ornis_outbound::http::{Answer, Request as Sent};
use ornis_outbound::{
    Destination, Exchange, ExchangeError, Limits, List, NetworkFault, OtherHosts, Outbound, OutboundError, Request,
    SimulatedNetwork,
};
use std::sync::Arc;
use std::time::Duration;
use support::{TimerClock, block_on_paused, configuration, endpoint, request, server_tls, tls};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const HOST: &str = "id.example.com";
const LIMITS: Limits = Limits {
    time: Duration::from_secs(10),
    body: 1 << 20,
};

/// What the other end does with the connection, once it read the request.
type Behavior = fn(usize) -> Vec<u8>;

/// The answer to one exchange with an end that sends what `parts` gives, one after the other, until one is
/// empty; and then waits. `name` is the name of its certificate.
async fn answered(parts: Behavior, name: &str, trusted: bool) -> Result<Answer, ExchangeError> {
    let (acceptor, client) = server_tls(name);
    let network = SimulatedNetwork::default();
    let configuration = configuration(&format!(
        "[identity]\npath = \"company\"\nissuer = \"https://{HOST}\"\n"
    ));
    let list = List::new(&configuration, OtherHosts::default());
    let clock = Arc::new(TimerClock::new());
    let door = Outbound::over(&configuration, list, tls(), Box::new(network.clone()), clock);
    let to = request(Destination::IdentityProvider, HOST, 443);
    let trust = if trusted { client } else { tls() };
    let asked = Exchange {
        to: &to,
        condition: None,
        server: None,
        tls: &trust,
        limits: LIMITS,
    };
    let sent = Sent::get("/.well-known/openid-configuration");
    // It ends with the runtime of the test.
    let _other = tokio::spawn(async move {
        let end = loop {
            if let Some((_, end)) = network.opened().pop() {
                break end;
            }
            tokio::time::sleep(Duration::from_millis(1)).await;
        };
        let Ok(mut stream) = acceptor.accept(end).await else {
            return;
        };
        let mut head = [0; 1024];
        let read = stream.read(&mut head).await.unwrap_or(0);
        let head = String::from_utf8_lossy(&head[..read]).into_owned();
        if head.contains("host: id.example.com\r\n") {
            for part in (0..).map(parts).take_while(|part| !part.is_empty()) {
                if stream.write_all(&part).await.is_err() {
                    return;
                }
            }
        }
        std::future::pending::<()>().await;
    });
    door.exchange(asked, &sent).await
}

fn once(text: &str, number: usize) -> Vec<u8> {
    if number == 0 {
        text.as_bytes().to_vec()
    } else {
        Vec::new()
    }
}

fn result(parts: Behavior) -> Result<Answer, ExchangeError> {
    block_on_paused(answered(parts, HOST, true))
}

#[test]
fn idp_2_1_an_answer_has_its_status_its_headers_and_its_body() {
    let answer = result(|number| {
        once(
            "HTTP/1.1 302 Found\r\nLocation: https://x\r\nContent-Length: 2\r\n\r\nok",
            number,
        )
    });
    let answer = answer.expect("an answer");
    // A redirect is an answer as any other: it is not followed.
    assert_eq!(
        (answer.status, answer.header("location"), answer.body.as_slice()),
        (302, Some("https://x"), &b"ok"[..])
    );
}

#[test]
fn idp_2_1_a_body_without_end_is_cut_at_its_limit() {
    let endless: Behavior = |number| match number {
        0 => b"HTTP/1.1 200 OK\r\nContent-Length: 104857600\r\n\r\n".to_vec(),
        _ => vec![b' '; 64 * 1024],
    };
    assert_eq!(result(endless), Err(ExchangeError::TooLarge));
    let chunked: Behavior = |number| match number {
        0 => b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n".to_vec(),
        _ => [&b"8000\r\n"[..], &[b' '; 0x8000], b"\r\n"].concat(),
    };
    assert_eq!(result(chunked), Err(ExchangeError::TooLarge));
}

#[test]
fn idp_2_1_a_head_without_end_and_silence_end_too() {
    let headers: Behavior = |number| match number {
        0 => b"HTTP/1.1 200 OK\r\n".to_vec(),
        _ => format!("x-{number}: y\r\n").into_bytes(),
    };
    assert_eq!(result(headers), Err(ExchangeError::Broken));
    assert_eq!(result(|_| Vec::new()), Err(ExchangeError::TimedOut));
    let half: Behavior = |number| once("HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nhalf", number);
    assert_eq!(result(half), Err(ExchangeError::TimedOut));
    assert_eq!(
        result(|number| once("SSH-2.0-x\r\n\r\n", number)),
        Err(ExchangeError::Broken)
    );
}

#[test]
fn idp_2_1_another_name_or_an_unknown_authority_gives_no_answer() {
    let ok: Behavior = |number| once("HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n", number);
    assert_eq!(
        block_on_paused(answered(ok, "other.example.com", true)),
        Err(ExchangeError::Broken)
    );
    assert_eq!(block_on_paused(answered(ok, HOST, false)), Err(ExchangeError::Broken));
    assert!(result(ok).is_ok());
}

#[test]
fn cfg_3_4_an_exchange_with_a_host_outside_the_list_opens_nothing() {
    let configuration = configuration("");
    let network = SimulatedNetwork::default();
    let list = List::new(&configuration, OtherHosts::default());
    let clock = Arc::new(TimerClock::new());
    let door = Outbound::over(&configuration, list, tls(), Box::new(network.clone()), clock);
    let trust = tls();
    let ask = |door: &Outbound, to: Request| {
        let asked = Exchange {
            to: &to,
            condition: None,
            server: None,
            tls: &trust,
            limits: LIMITS,
        };
        block_on_paused(door.exchange(asked, &Sent::get("/")))
    };
    let to = request(Destination::IdentityProvider, HOST, 443);
    assert_eq!(ask(&door, to), Err(ExchangeError::Outbound(OutboundError::NotAllowed)));
    assert!(network.opened().is_empty() && network.resolved().is_empty());
    let other = OtherHosts {
        identity_provider: vec![endpoint(HOST, 443)],
        ..OtherHosts::default()
    };
    let list = List::new(&configuration, other);
    let clock = Arc::new(TimerClock::new());
    let door = Outbound::over(&configuration, list, tls(), Box::new(network.clone()), clock);
    network.faults([Some(NetworkFault::Refuse)]);
    let to = request(Destination::IdentityProvider, HOST, 443);
    assert!(matches!(
        ask(&door, to),
        Err(ExchangeError::Outbound(OutboundError::Failed(_)))
    ));
}

/// Row 6 alone may use HTTP, because what it answers is signed.
#[test]
fn bkp_4_7_only_the_time_stamps_are_asked_without_tls_and_only_the_hosts_of_the_list() {
    let configuration = configuration("");
    let network = SimulatedNetwork::default();
    let others = OtherHosts {
        time_stamps: vec![endpoint("stamp.example.com", 80)],
        identity_provider: vec![endpoint("stamp.example.com", 80)],
        ..OtherHosts::default()
    };
    let list = List::new(&configuration, others);
    let clock = Arc::new(TimerClock::new());
    let door = Outbound::over(&configuration, list, tls(), Box::new(network.clone()), clock);
    let sent = Sent {
        method: "POST".to_owned(),
        target: "/tsa".to_owned(),
        body: b"question".to_vec(),
        ..Sent::default()
    };
    let refused = Err(ExchangeError::Outbound(OutboundError::NotAllowed));
    for (destination, host) in [
        (Destination::IdentityProvider, "stamp.example.com"),
        (Destination::TimeStamps, "other.example.com"),
    ] {
        let to = request(destination, host, 80);
        assert_eq!(block_on_paused(door.exchange_signed(&to, &sent, LIMITS)), refused);
    }
    assert!(network.opened().is_empty() && network.resolved().is_empty());
    let to = request(Destination::TimeStamps, "stamp.example.com", 80);
    let answered = block_on_paused(async {
        let other = tokio::spawn(async move {
            let (_, mut end) = loop {
                if let Some(opened) = network.opened().pop() {
                    break opened;
                }
                tokio::time::sleep(Duration::from_millis(1)).await;
            };
            let mut head = Vec::new();
            while !head.ends_with(b"question") {
                let read = end.read_buf(&mut head).await.expect("read");
                assert!(read > 0);
            }
            let answer = b"HTTP/1.1 302 Found\r\nLocation: http://other.example.com/\r\nContent-Length: 2\r\n\r\nok";
            end.write_all(answer).await.expect("written");
            String::from_utf8(head).expect("text")
        });
        let answered = door.exchange_signed(&to, &sent, LIMITS).await;
        (answered, other.await.expect("it ends"))
    });
    let (answer, head) = answered;
    assert_eq!(answer.expect("an answer").status, 302, "nobody follows it");
    assert!(head.starts_with("POST /tsa HTTP/1.1\r\n") && head.contains("host: stamp.example.com\r\n"));
}
