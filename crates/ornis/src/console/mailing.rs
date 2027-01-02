//! A one-time link by mail too, to the person whom it is for and to nobody else (ACS-6.2, ACS-6.5).

use super::behind::Behind;
use ornis_access::Person;
use ornis_catalog::{Key, Message};
use ornis_notices::Letter;
use serde_json::Value;
use std::sync::mpsc::channel;
use std::time::Duration;

/// How long the answer waits for the mail server. The browser waits twice as long for the link, which is in that answer alone.
const PATIENCE: Duration = Duration::from_secs(5);

/// What the mail of a link says: who gives it, until when it works, and the link itself.
pub(super) struct Says<'a> {
    /// `invitation` or `registration`, as the document names them.
    pub kind: &'a str,
    /// The name of the administrator.
    pub actor: &'a str,
    /// The end of the link, as a person reads it.
    pub until: &'a str,
    /// The link.
    pub link: &'a str,
    /// The guide that prepares the device, with the local authority.
    pub guide: Option<&'a Value>,
}

impl Says<'_> {
    /// Its subject and its text, in paragraphs: a device that does not trust the certificate is prepared first.
    fn letter(&self, render: impl Fn(&Message) -> String) -> Letter {
        let (subject, text) = if self.kind == "registration" {
            (Key::MAIL_REGISTRATION_SUBJECT, Key::MAIL_REGISTRATION)
        } else {
            (Key::MAIL_INVITATION_SUBJECT, Key::MAIL_INVITATION)
        };
        let guide = self.guide.map(|guide| {
            let word = |name: &str| guide[name].as_str().unwrap_or_default().to_owned();
            Message::new(Key::MAIL_LINK_GUIDE)
                .with("guide", word("address"))
                .with("fingerprint", word("fingerprint"))
        });
        let text = Message::new(text)
            .with("actor", self.actor)
            .with("time", self.until)
            .with("link", self.link);
        let paragraphs: Vec<String> = guide.iter().chain([&text]).map(&render).collect();
        Letter {
            subject: render(&Message::new(subject)),
            text: paragraphs.join("\n\n"),
        }
    }
}

impl Behind {
    /// Send what `says` to `person`: the address where it was sent. `None` without an address, without a mail server, and when that
    /// did not take it in time: then it may still be sent, and nobody is told that it was nor that it was not.
    pub(super) fn mail_link(&self, person: &Person, issuer: &str, says: &Says<'_>) -> Option<String> {
        let (way, address) = (self.mail.clone()?, person.mail.clone()?);
        let catalog = self.catalogs.of(self.facts.language)?;
        let letter = says.letter(|message| catalog.render(message));
        let receiver = ornis_notices::Person {
            issuer: issuer.to_owned(),
            subject: person.subject.to_string(),
        };
        let (sender, sent) = channel();
        let send = move || {
            // Nobody hears it once the answer went without it.
            let _heard = sender.send(way.send(&receiver, &letter).is_ok());
        };
        std::thread::Builder::new()
            .name("mail-link".to_owned())
            .spawn(send)
            .ok()?;
        sent.recv_timeout(PATIENCE).ok()?.then_some(address)
    }
}
