//! The way to the mail server of the customer, through the one door of the outbound connections (row 7).

use ornis_clock::Clock;
use ornis_configuration::{Configuration, MailSecurity, MailServer};
use ornis_durable::{Disk, FileName};
use ornis_mail::{Addresses, Connection, Opening, Password, Security, Server, SmtpMail, Way};
use ornis_module::own_secret;
use ornis_outbound::{Destination, Endpoint, Outbound, Request, secure};
use rustls::ClientConfig;
use std::io::{Error, ErrorKind};
use std::sync::Arc;

/// The mail server at one address, which proves its name with a public authority or one of this computer.
pub struct MailWay {
    outbound: Arc<Outbound>,
    server: Endpoint,
    tls: Arc<ClientConfig>,
}

impl MailWay {
    /// The way to `server` through `outbound`, whose name `tls` proves.
    pub fn new(outbound: Arc<Outbound>, server: &MailServer, tls: Arc<ClientConfig>) -> Self {
        let server = Endpoint {
            host: server.host.clone(),
            port: server.port,
        };
        Self { outbound, server, tls }
    }
}

impl Way for MailWay {
    fn open(&self) -> Opening<'_> {
        Box::pin(async {
            let request = Request {
                destination: Destination::MailServer,
                endpoint: self.server.clone(),
                action: None,
            };
            let opened = self.outbound.open(&request).await;
            let stream = opened.map_err(|_| Error::from(ErrorKind::NotConnected))?;
            Ok(Box::new(stream) as Box<dyn Connection>)
        })
    }

    fn secure(&self, connection: Box<dyn Connection>) -> Opening<'_> {
        Box::pin(async {
            let secured = secure(Box::new(connection), &self.server.host, &self.tls).await;
            let secured = secured.map_err(|_| Error::from(ErrorKind::ConnectionRefused))?;
            Ok(Box::new(secured) as Box<dyn Connection>)
        })
    }
}

/// The mail of `configuration`, whose password is in the secret folder `secrets`; `None` while no server, or no
/// address that sends, is configured. A user without a password sends nothing: the server would refuse it.
pub fn mail_of(
    configuration: &Configuration,
    secrets: &dyn Disk,
    way: impl FnOnce(&MailServer) -> Arc<dyn Way>,
    addresses: Addresses,
    clock: Arc<dyn Clock + Send + Sync>,
) -> Option<SmtpMail> {
    let mail = &configuration.mail;
    let (address, sender) = (mail.server.as_ref()?, mail.sender.clone()?);
    let account = match &mail.user {
        None => None,
        Some(user) => {
            let password = secrets.read(&FileName::new(own_secret::MAIL_PASSWORD)?).ok()??;
            Some((user.clone(), Password::new(String::from_utf8(password).ok()?)))
        }
    };
    let server = Server {
        security: match mail.security {
            MailSecurity::Tls => Security::Tls,
            MailSecurity::StartTls => Security::StartTls,
        },
        sender,
        account,
    };
    SmtpMail::new(server, way(address), addresses, clock).ok()
}
