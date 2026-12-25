//! What a mail server says (ACS-6.2), before and inside TLS, on any bytes: the letter is sent or it is not, and without
//! TLS nothing of it was said.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_clock::SystemClock;
use ornis_mail::{Connection, Opening, Security, Server, SmtpMail, Way};
use ornis_notices::{Letter, Mail, Person};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

/// It says the bytes of the fuzzer, and keeps what it hears before TLS.
#[derive(Clone)]
struct Hostile {
    says: Arc<Mutex<Vec<u8>>>,
    heard: Arc<Mutex<Vec<u8>>>,
    is_secured: Arc<AtomicBool>,
}

impl AsyncRead for Hostile {
    fn poll_read(self: Pin<&mut Self>, _: &mut Context<'_>, buffer: &mut ReadBuf<'_>) -> Poll<std::io::Result<()>> {
        let mut says = self.says.lock().expect("no panic");
        // One answer for each read, as a server that waits for the next line.
        let line = says
            .iter()
            .position(|byte| *byte == b'\n')
            .map_or(says.len(), |end| end + 1);
        let part: Vec<u8> = says.drain(..line.min(buffer.remaining())).collect();
        buffer.put_slice(&part);
        Poll::Ready(Ok(()))
    }
}

impl AsyncWrite for Hostile {
    fn poll_write(self: Pin<&mut Self>, _: &mut Context<'_>, bytes: &[u8]) -> Poll<std::io::Result<usize>> {
        if !self.is_secured.load(Ordering::SeqCst) {
            self.heard.lock().expect("no panic").extend_from_slice(bytes);
        }
        Poll::Ready(Ok(bytes.len()))
    }

    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}

impl Way for Hostile {
    fn open(&self) -> Opening<'_> {
        Box::pin(async { Ok(Box::new(self.clone()) as Box<dyn Connection>) })
    }

    fn secure(&self, connection: Box<dyn Connection>) -> Opening<'_> {
        self.is_secured.store(true, Ordering::SeqCst);
        Box::pin(async { Ok(connection) })
    }
}

fuzz_target!(|data: &[u8]| {
    let Some((first, says)) = data.split_first() else {
        return;
    };
    let server = Hostile {
        says: Arc::new(Mutex::new(says.to_vec())),
        heard: Arc::default(),
        is_secured: Arc::default(),
    };
    let settings = Server {
        security: if first % 2 == 0 {
            Security::Tls
        } else {
            Security::StartTls
        },
        sender: "ornis@example.com".to_owned(),
        account: None,
    };
    let addresses = Arc::new(|_: &Person| Some("ana@example.com".to_owned()));
    let mail = SmtpMail::new(settings, Arc::new(server.clone()), addresses, Arc::new(SystemClock)).expect("a runtime");
    let person = Person {
        issuer: "i".to_owned(),
        subject: "s".to_owned(),
    };
    let letter = Letter {
        subject: "a".to_owned(),
        text: "the text".to_owned(),
    };
    let _sent = mail.send(&person, &letter);
    let heard = server.heard.lock().expect("no panic");
    assert!([&b""[..], b"EHLO localhost\r\n", b"EHLO localhost\r\nSTARTTLS\r\n"].contains(&heard.as_slice()));
});
