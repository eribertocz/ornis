//! One letter, from the first word to the last (RFC 5321).

use crate::greeting::{Connection, Heard};
use crate::starting::ask_for_tls;
use lettre::message::header::ContentType;
use lettre::message::{Mailbox, Message};
use lettre::transport::smtp::authentication::{Credentials, Mechanism};
use lettre::transport::smtp::client::AsyncSmtpConnection;
use lettre::transport::smtp::extension::ClientId;
use ornis_notices::{Letter, Mail, MailError, Person};
use std::fmt;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::runtime::Runtime;
use zeroize::Zeroizing;

/// The longest time of one letter, the connection included.
const LONGEST: Duration = Duration::from_secs(60);
/// What the server hears as the name of this computer: nothing of the installation.
const HELLO: &str = "localhost";
/// The greeting of a server that already greeted before TLS.
const GREETING: &[u8] = b"220 ready\r\n";

/// How the connection becomes a secure one (CFG-2, `mail.security`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Security {
    /// TLS from the first byte.
    Tls,
    /// SMTP asks for TLS first; a server that does not offer it receives nothing.
    StartTls,
}

/// The password of a mail server. It is never shown.
#[derive(Clone)]
pub struct Password(Zeroizing<String>);

impl Password {
    /// The password `text`.
    pub fn new(text: impl Into<String>) -> Self {
        Self(Zeroizing::new(text.into()))
    }
}

impl fmt::Debug for Password {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Password")
    }
}

/// The mail server of the customer.
#[derive(Clone, Debug)]
pub struct Server {
    /// How the connection is secured.
    pub security: Security,
    /// The address that sends.
    pub sender: String,
    /// Who signs in, and with what; nobody without it.
    pub account: Option<(String, Password)>,
}

/// A connection being opened or secured.
pub type Opening<'a> = Pin<Box<dyn Future<Output = std::io::Result<Box<dyn Connection>>> + Send + 'a>>;

/// The way to the mail server, which the program gives.
pub trait Way: Send + Sync {
    /// Open a connection to it.
    fn open(&self) -> Opening<'_>;

    /// Put `connection` inside TLS, once the server proved its name. No setting turns this off (CFG-2).
    fn secure(&self, connection: Box<dyn Connection>) -> Opening<'_>;
}

/// The mail address of a person, when it has one.
pub type Addresses = Arc<dyn Fn(&Person) -> Option<String> + Send + Sync>;

/// The mail server of the customer as the door of the mail.
pub struct SmtpMail {
    server: Server,
    way: Arc<dyn Way>,
    addresses: Addresses,
    runtime: Mutex<Runtime>,
}

fn not_sent<T>(_cause: T) -> MailError {
    // What a server says may hold an address or more: it is never kept.
    MailError
}

impl SmtpMail {
    /// The mail through `server`, which `way` reaches, to the persons whose addresses `addresses` knows.
    pub fn new(server: Server, way: Arc<dyn Way>, addresses: Addresses) -> std::io::Result<Self> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .enable_io()
            .build()?;
        Ok(Self {
            server,
            way,
            addresses,
            runtime: Mutex::new(runtime),
        })
    }

    /// `letter` for the address `to`, as it travels. A line end in an address or in a subject is not one of the
    /// message.
    fn message(&self, to: &str, letter: &Letter) -> Result<Message, MailError> {
        let mailbox = |address: &str| address.parse::<Mailbox>().map_err(not_sent);
        let message = Message::builder()
            .from(mailbox(&self.server.sender)?)
            .to(mailbox(to)?)
            .subject(letter.subject.as_str())
            .header(ContentType::TEXT_PLAIN);
        message.body(letter.text.clone()).map_err(not_sent)
    }

    async fn deliver(&self, message: &Message) -> Result<(), MailError> {
        let mut connection = self.way.open().await.map_err(not_sent)?;
        let greeting = match self.server.security {
            Security::Tls => &b""[..],
            Security::StartTls => {
                ask_for_tls(connection.as_mut(), HELLO).await.map_err(not_sent)?;
                GREETING
            }
        };
        let secured = self.way.secure(connection).await.map_err(not_sent)?;
        let stream = Box::new(Heard::new(secured, greeting));
        let hello = ClientId::Domain(HELLO.to_owned());
        let mut smtp = AsyncSmtpConnection::connect_with_transport(stream, &hello).await;
        let smtp = smtp.as_mut().map_err(not_sent)?;
        if let Some((user, password)) = &self.server.account {
            let credentials = Credentials::new(user.clone(), password.0.as_str().to_owned());
            let known = [Mechanism::Plain, Mechanism::Login];
            smtp.auth(&known, &credentials).await.map_err(not_sent)?;
        }
        smtp.send(message.envelope(), &message.formatted())
            .await
            .map_err(not_sent)?;
        // The server has the letter: how the conversation ends changes nothing.
        let _ended = smtp.quit().await;
        Ok(())
    }
}

impl Mail for SmtpMail {
    fn send(&self, person: &Person, letter: &Letter) -> Result<(), MailError> {
        let to = (self.addresses)(person).ok_or(MailError)?;
        let message = self.message(&to, letter)?;
        let runtime = self.runtime.lock().unwrap_or_else(PoisonError::into_inner);
        let sent = runtime.block_on(async { tokio::time::timeout(LONGEST, self.deliver(&message)).await });
        sent.map_err(not_sent)?
    }
}
