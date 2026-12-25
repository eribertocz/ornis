//! One letter through servers that are right, hostile or silent (NTC-1.2, ACS-3.7, ACS-6.2).
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

use ornis_clock::FixedClock;
use ornis_mail::{Connection, Opening, Password, Security, Server, SmtpMail, Way};
use ornis_notices::{Letter, Mail, MailError, Person};
use std::sync::{Arc, Mutex, PoisonError};
use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream};

/// What a server answers to a line, or nothing.
type Script = fn(&str) -> &'static str;

/// What a script is asked for before any line.
const GREETING: &str = "\0";

fn right(line: &str) -> &'static str {
    match line {
        GREETING => "220 mail.example.com\r\n",
        "EHLO localhost" => "250-mail.example.com\r\n250-AUTH PLAIN LOGIN\r\n250-8BITMIME\r\n250 STARTTLS\r\n",
        "STARTTLS" => "220 go ahead\r\n",
        "DATA" => "354 go on\r\n",
        "QUIT" => "221 bye\r\n",
        line if line.starts_with("AUTH PLAIN ") => "235 welcome\r\n",
        line if line.starts_with("MAIL FROM:") || line.starts_with("RCPT TO:") => "250 ok\r\n",
        "." => "250 kept\r\n",
        _ => "",
    }
}

/// A server in memory. "TLS" is a mark here: what is said before and after it is kept apart.
#[derive(Clone)]
struct Memory {
    script: Script,
    before: Arc<Mutex<Vec<String>>>,
    after: Arc<Mutex<Vec<String>>>,
    is_secured: Arc<Mutex<bool>>,
    can_be_secured: bool,
}

impl Memory {
    fn new(script: Script) -> Self {
        Self {
            script,
            before: Arc::default(),
            after: Arc::default(),
            is_secured: Arc::default(),
            can_be_secured: true,
        }
    }

    fn lines(kept: &Arc<Mutex<Vec<String>>>) -> Vec<String> {
        kept.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    async fn serve(self, mut stream: DuplexStream, greets: bool) {
        if greets && stream.write_all((self.script)(GREETING).as_bytes()).await.is_err() {
            return;
        }
        let mut heard = String::new();
        let mut bytes = [0; 4096];
        while let Ok(read) = stream.read(&mut bytes).await {
            if read == 0 {
                return;
            }
            heard.push_str(&String::from_utf8_lossy(&bytes[..read]));
            while let Some((line, rest)) = heard.clone().split_once("\r\n") {
                heard = rest.to_owned();
                let is_secured = *self.is_secured.lock().unwrap_or_else(PoisonError::into_inner);
                let kept = if is_secured { &self.after } else { &self.before };
                kept.lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(line.to_owned());
                if stream.write_all((self.script)(line).as_bytes()).await.is_err() {
                    return;
                }
            }
        }
    }
}

struct Path {
    memory: Memory,
    starts_plain: bool,
}

impl Way for Path {
    fn open(&self) -> Opening<'_> {
        Box::pin(async {
            let (near, far) = tokio::io::duplex(1 << 16);
            tokio::spawn(self.memory.clone().serve(far, self.starts_plain));
            Ok(Box::new(near) as Box<dyn Connection>)
        })
    }

    fn secure(&self, mut connection: Box<dyn Connection>) -> Opening<'_> {
        Box::pin(async move {
            if !self.memory.can_be_secured {
                return Err(std::io::ErrorKind::ConnectionRefused.into());
            }
            *self.memory.is_secured.lock().unwrap_or_else(PoisonError::into_inner) = true;
            if !self.starts_plain {
                // With TLS from the first byte the server greets inside it.
                drop(connection);
                let (near, far) = tokio::io::duplex(1 << 16);
                tokio::spawn(self.memory.clone().serve(far, true));
                connection = Box::new(near);
            }
            Ok(connection)
        })
    }
}

fn person(subject: &str) -> Person {
    Person {
        issuer: "https://id.example.com".to_owned(),
        subject: subject.to_owned(),
    }
}

fn letter(text: &str) -> Letter {
    Letter {
        subject: "Su invitaci\u{f3}n a Ornis".to_owned(),
        text: text.to_owned(),
    }
}

fn mail(memory: &Memory, security: Security, account: bool) -> SmtpMail {
    let server = Server {
        security,
        sender: "ornis@example.com".to_owned(),
        account: account.then(|| ("ornis".to_owned(), Password::new("the-password"))),
    };
    let way = Path {
        memory: memory.clone(),
        starts_plain: security == Security::StartTls,
    };
    let addresses = |person: &Person| match person.subject.as_str() {
        "ana" => Some("ana@example.com".to_owned()),
        "bad" => Some("bad@example.com>\r\nRCPT TO:<other@example.com".to_owned()),
        _ => None,
    };
    SmtpMail::new(
        server,
        Arc::new(way),
        Arc::new(addresses),
        Arc::new(FixedClock::at_unix_seconds(1_800_000_000)),
    )
    .expect("a runtime")
}

/// The one suite of the door (ARC-2.2).
#[test]
fn arc_2_2_acs_6_2_a_letter_arrives_inside_tls_in_both_ways() {
    for security in [Security::Tls, Security::StartTls] {
        let memory = Memory::new(right);
        assert_eq!(
            mail(&memory, security, true).send(&person("ana"), &letter("A text.")),
            Ok(())
        );
        let (before, after) = (Memory::lines(&memory.before), Memory::lines(&memory.after));
        let expected: &[&str] = match security {
            Security::Tls => &[],
            Security::StartTls => &["EHLO localhost", "STARTTLS"],
        };
        // Before TLS, nothing but the request of it.
        assert_eq!(before, expected);
        assert_eq!(after.iter().filter(|line| line.starts_with("AUTH PLAIN ")).count(), 1);
        for line in [
            "MAIL FROM:<ornis@example.com>",
            "RCPT TO:<ana@example.com>",
            "To: <ana@example.com>",
            ".",
        ] {
            assert!(after.iter().any(|said| said.starts_with(line)), "{line}: {after:?}");
        }
        assert!(after.iter().any(|line| line == "QSB0ZXh0Lg=="));
    }
}

#[test]
fn cfg_2_without_a_user_ornis_signs_in_to_no_server() {
    let memory = Memory::new(right);
    assert_eq!(
        mail(&memory, Security::Tls, false).send(&person("ana"), &letter("x")),
        Ok(())
    );
    assert!(!Memory::lines(&memory.after).iter().any(|line| line.starts_with("AUTH")));
}

#[test]
fn cfg_2_a_server_without_tls_receives_nothing() {
    let without: Script = |line| match line {
        "EHLO localhost" => "250-mail.example.com\r\n250 AUTH PLAIN\r\n",
        other => right(other),
    };
    let injected: Script = |line| match line {
        // Words that a person in the middle puts there, to be read as if they came inside TLS.
        "STARTTLS" => "220 go ahead\r\n250 AUTH PLAIN\r\n",
        other => right(other),
    };
    let refused: Script = |line| {
        if line == "STARTTLS" {
            "454 not now\r\n"
        } else {
            right(line)
        }
    };
    let endless: Script = |line| {
        if line == "EHLO localhost" {
            const LINE: &str = "250-xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\r\n";
            Box::leak(LINE.repeat(10_000).into_boxed_str())
        } else {
            right(line)
        }
    };
    for script in [without, injected, refused, endless] {
        let memory = Memory::new(script);
        let sent = mail(&memory, Security::StartTls, true).send(&person("ana"), &letter("secret text"));
        assert_eq!(sent, Err(MailError));
        let said = [Memory::lines(&memory.before), Memory::lines(&memory.after)]
            .concat()
            .join("\n");
        assert!(
            !said.contains("AUTH") && !said.contains("MAIL FROM") && !said.contains("secret text"),
            "{said}"
        );
    }
    // One that does not prove its name.
    let mut memory = Memory::new(right);
    memory.can_be_secured = false;
    for security in [Security::Tls, Security::StartTls] {
        assert_eq!(
            mail(&memory, security, true).send(&person("ana"), &letter("x")),
            Err(MailError)
        );
    }
    assert!(Memory::lines(&memory.after).is_empty());
}

#[test]
fn acs_6_2_who_has_no_address_and_a_refusal_are_errors_that_say_nothing() {
    let memory = Memory::new(right);
    let door = mail(&memory, Security::Tls, true);
    assert_eq!(door.send(&person("nobody"), &letter("x")), Err(MailError));
    // An address that would add another person to the letter.
    assert_eq!(door.send(&person("bad"), &letter("x")), Err(MailError));
    assert!(Memory::lines(&memory.after).is_empty(), "nothing was opened");
    for refuses in ["AUTH", "RCPT", "DATA", "."] {
        let script: Script = match refuses {
            "AUTH" => |line| {
                if line.starts_with("AUTH") {
                    "535 the-password is wrong\r\n"
                } else {
                    right(line)
                }
            },
            "RCPT" => |line| {
                if line.starts_with("RCPT") {
                    "550 nobody\r\n"
                } else {
                    right(line)
                }
            },
            "DATA" => |line| if line == "DATA" { "451 later\r\n" } else { right(line) },
            _ => |line| if line == "." { "554 no\r\n" } else { right(line) },
        };
        let sent = mail(&Memory::new(script), Security::Tls, true).send(&person("ana"), &letter("x"));
        assert_eq!(sent, Err(MailError), "{refuses}");
        assert!(!format!("{sent:?}").contains("the-password"));
    }
}

/// A line end in a subject or in the text never begins another header.
#[test]
fn ntc_1_6_a_letter_has_only_its_own_headers() {
    let memory = Memory::new(right);
    let strange = Letter {
        subject: "One\r\nBcc: other@example.com".to_owned(),
        text: "First\r\n.\r\nMAIL FROM:<other@example.com>\r\n".to_owned(),
    };
    assert_eq!(
        mail(&memory, Security::Tls, false).send(&person("ana"), &strange),
        Ok(())
    );
    let after = Memory::lines(&memory.after);
    let said = after.join("\n");
    assert!(
        !said.contains("Bcc") && !said.contains("other@example.com"),
        "{after:?}"
    );
    assert_eq!(after.iter().filter(|line| *line == ".").count(), 1);
}

#[test]
fn eng_1_15_neither_the_password_nor_the_text_is_shown() {
    let server = Server {
        security: Security::Tls,
        sender: "ornis@example.com".to_owned(),
        account: Some(("ornis".to_owned(), Password::new("the-password"))),
    };
    let shown = format!("{server:?} {:?}", letter("https://office.local/link#the-link"));
    assert!(
        !shown.contains("the-password") && !shown.contains("the-link"),
        "{shown}"
    );
}
