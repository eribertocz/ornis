//! The links of an installation, on the disk before anybody receives or uses one.

use crate::attempts::Attempts;
use crate::document::{Document, Kept, LINKS_FILE, Phase, Purpose};
use crate::link::{Cookie, Digest, Link, Token};
use ornis_clock::{Clock, Lifetime, Monotonic};
use ornis_durable::{Disk, DiskError, DocumentError, FileName, Version, read_document, replace_document};
use ornis_findings::Code;
use ornis_random::Randomness;
use std::collections::BTreeMap;
use std::fmt;
use std::net::IpAddr;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// How far the system clock may go back before every link is void (IDP-8.2, PRC-4.4).
pub const CLOCK_MARGIN: Duration = Duration::from_secs(5 * 60);

/// Why a link does not work, or none was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkError {
    /// It was already used.
    Used,
    /// It expired, a newer one voided it, or it never was one.
    Expired,
    /// This source tried too often (IDP-8.3). Nothing was looked at.
    TooMany,
    /// It was not in the body of the request, where alone it may be (IDP-8.1).
    Misplaced,
    /// The disk failed: nobody received nor used a link.
    Disk(DiskError),
    /// The source of randomness failed.
    Randomness,
}

impl LinkError {
    /// The code of the registry, when it has one.
    pub const fn code(self) -> Option<Code> {
        match self {
            Self::Used => Some(Code::LinkUsed),
            Self::Expired | Self::Misplaced => Some(Code::LinkExpired),
            Self::TooMany | Self::Disk(_) | Self::Randomness => None,
        }
    }
}

impl fmt::Display for LinkError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Used => formatter.write_str("the link was already used"),
            Self::Expired => formatter.write_str("the link expired"),
            Self::TooMany => formatter.write_str("too many attempts"),
            Self::Misplaced => formatter.write_str("the link is not where it has to be"),
            Self::Disk(error) => error.fmt(formatter),
            Self::Randomness => formatter.write_str("the source of randomness failed"),
        }
    }
}

impl std::error::Error for LinkError {}

impl From<DiskError> for LinkError {
    fn from(error: DiskError) -> Self {
        Self::Disk(error)
    }
}

/// A link that was used now, and the browser that used it.
#[derive(Debug)]
pub struct Used {
    /// What is kept of the link.
    pub link: Kept,
    /// The cookie of the browser, which it alone receives.
    pub cookie: Cookie,
}

/// The links of one installation. Whoever holds it does one thing at a time.
pub struct Links {
    disk: Arc<dyn Disk>,
    file: FileName,
    clock: Arc<dyn Clock + Send + Sync>,
    monotonic: Arc<dyn Monotonic + Send + Sync>,
    randomness: Arc<dyn Randomness + Send + Sync>,
    document: Document,
    /// The monotonic time that each link has left, and the moment of the last look.
    lifetimes: BTreeMap<Digest, Lifetime>,
    looked: Duration,
    attempts: Attempts,
}

impl Links {
    /// The links of the folder `disk`. What a restart, a sleep or a clock that went back ends is ended by the first
    /// [`Links::look`], which the caller does before it answers anybody.
    pub fn open(
        disk: Arc<dyn Disk>,
        clock: Arc<dyn Clock + Send + Sync>,
        monotonic: Arc<dyn Monotonic + Send + Sync>,
        randomness: Arc<dyn Randomness + Send + Sync>,
    ) -> Result<Self, DocumentError> {
        let file = FileName::new(LINKS_FILE).ok_or(DiskError::Refused)?;
        let document = read_document(disk.as_ref(), &file)?.unwrap_or(Document {
            version: Version,
            seen: clock.now(),
            links: Vec::new(),
        });
        let lifetime = |link: &Kept| Lifetime::starting_now(monotonic.as_ref(), Duration::from_secs(link.left));
        let alive = document.links.iter().filter(|link| link.is_alive());
        let lifetimes = alive.map(|link| (link.digest.clone(), lifetime(link))).collect();
        let looked = monotonic.elapsed();
        Ok(Self {
            disk,
            file,
            clock,
            monotonic,
            randomness,
            document,
            lifetimes,
            looked,
            attempts: Attempts::default(),
        })
    }

    /// Every link that is remembered, the last one last.
    pub fn all(&self) -> &[Kept] {
        &self.document.links
    }

    /// The link of `subject` that is alive, if there is one.
    pub fn of(&self, subject: &str) -> Option<&Kept> {
        let links = self.document.links.iter();
        let mut alive = links.filter(|link| link.is_alive());
        alive.find(|link| link.subject.as_deref() == Some(subject))
    }

    /// Whether the system clock went back since the last look.
    fn went_back(&self) -> bool {
        let passed = self.monotonic.elapsed().saturating_sub(self.looked);
        let expected = self.document.seen.checked_add(passed).unwrap_or(self.document.seen);
        self.clock
            .now()
            .checked_add(CLOCK_MARGIN)
            .is_some_and(|now| now < expected)
    }

    /// End what the time ended, and keep how much every other link has left. The links that end now are
    /// given, so that what they opened is closed. It is called at the start and every minute.
    pub fn look(&mut self) -> Result<Vec<Kept>, LinkError> {
        let (now, voids) = (self.clock.now(), self.went_back());
        let mut document = self.document.clone();
        let mut ended = Vec::new();
        for link in document.links.iter_mut().filter(|link| link.is_alive()) {
            let left = self.lifetimes.get(&link.digest);
            let left = left.and_then(|lifetime| lifetime.remaining(self.monotonic.as_ref()));
            match left.filter(|_| !voids && now < link.expires) {
                // Whole seconds, never more than there are.
                Some(left) => link.left = left.as_secs(),
                None => {
                    link.phase = Phase::Ended;
                    ended.push(link.clone());
                }
            }
        }
        document.forget(now);
        let forgets = document.links.len() < self.document.links.len();
        let is_needed = forgets || !ended.is_empty() || document.links.iter().any(Kept::is_alive);
        document.seen = now;
        self.looked = self.monotonic.elapsed();
        if is_needed {
            self.keep(document)?;
        } else {
            self.document.seen = now;
        }
        Ok(ended)
    }

    /// Put `document` on the disk. When that fails, what the disk has is what counts (PRC-7.7); when nobody
    /// can say what it has, every link that differs is ended.
    fn keep(&mut self, document: Document) -> Result<(), LinkError> {
        let Err(error) = replace_document(self.disk.as_ref(), &self.file, &document) else {
            self.document = document;
            return Ok(());
        };
        let found = read_document::<Document>(self.disk.as_ref(), &self.file);
        let is_as_before = match &found {
            Ok(Some(found)) => *found == self.document,
            Ok(None) => self.document.links.is_empty(),
            Err(_) => false,
        };
        if !is_as_before {
            let before = std::mem::replace(&mut self.document.links, document.links);
            let is_same = |link: &Kept| {
                let mut same = before.iter().filter(|kept| kept.digest == link.digest);
                same.any(|kept| kept.phase == link.phase)
            };
            for link in self.document.links.iter_mut().filter(|link| link.is_alive()) {
                if !is_same(link) {
                    link.phase = Phase::Ended;
                }
            }
        }
        Err(match error {
            DocumentError::Disk(error) => error.into(),
            DocumentError::Format => LinkError::Disk(DiskError::Refused),
        })
    }

    /// A new link for `purpose`, on the disk when it is given. It voids the one before for the same person,
    /// or for the same purpose when it is for nobody yet.
    pub fn make(&mut self, purpose: Purpose, subject: Option<&str>) -> Result<Link, LinkError> {
        let link = Token::draw(self.randomness.as_ref()).map_err(|_| LinkError::Randomness)?;
        let (now, length) = (self.clock.now(), purpose.length());
        let mut document = self.document.clone();
        let replaces = |kept: &Kept| match subject {
            Some(subject) => kept.subject.as_deref() == Some(subject),
            None => kept.subject.is_none() && kept.purpose == purpose,
        };
        for kept in document
            .links
            .iter_mut()
            .filter(|kept| kept.is_alive() && replaces(kept))
        {
            kept.phase = Phase::Ended;
        }
        document.links.push(Kept {
            digest: link.digest(),
            purpose,
            subject: subject.map(str::to_owned),
            created: now,
            expires: now + length,
            left: length.as_secs(),
            phase: Phase::Open,
        });
        self.keep(document)?;
        let lifetime = Lifetime::starting_now(self.monotonic.as_ref(), length);
        self.lifetimes.insert(link.digest(), lifetime);
        Ok(link)
    }

    /// Use `link`, asked from `source`. It is on the disk as used when the browser receives its cookie, so of
    /// two at once only one is answered (IDP-8.2).
    pub fn redeem(&mut self, link: &str, source: IpAddr) -> Result<Used, LinkError> {
        if !self.attempts.allows(source, self.monotonic.as_ref()) {
            return Err(LinkError::TooMany);
        }
        let link = Token::parse(link).ok_or(LinkError::Expired)?;
        let digest = link.digest();
        // The time is looked at now, not at the last minute.
        self.look()?;
        let known = self.document.links.iter().position(|kept| kept.digest == digest);
        let position = known.ok_or(LinkError::Expired)?;
        match self.document.links[position].phase {
            Phase::Open => {}
            Phase::Used { .. } | Phase::Done => return Err(LinkError::Used),
            Phase::Ended => return Err(LinkError::Expired),
        }
        let cookie = Token::draw(self.randomness.as_ref()).map_err(|_| LinkError::Randomness)?;
        let mut document = self.document.clone();
        document.links[position].phase = Phase::Used {
            cookie: cookie.digest(),
        };
        let link = document.links[position].clone();
        self.keep(document)?;
        Ok(Used { link, cookie })
    }

    /// The link that the browser with `cookie` used, while it lives: it may ask again (IDP-8.5).
    pub fn of_browser(&mut self, cookie: &str) -> Result<Kept, LinkError> {
        let digest = Token::parse(cookie).ok_or(LinkError::Expired)?.digest();
        self.look()?;
        let is_own = |kept: &&Kept| matches!(&kept.phase, Phase::Used { cookie } if *cookie == digest);
        self.document
            .links
            .iter()
            .find(is_own)
            .cloned()
            .ok_or(LinkError::Expired)
    }

    /// Say whom the link `digest` is for: the person that the first start or the rescue made.
    pub fn belongs_to(&mut self, digest: &Digest, subject: &str) -> Result<(), LinkError> {
        self.change(
            |kept| kept.digest == *digest,
            |kept| kept.subject = Some(subject.to_owned()),
        )
    }

    /// What the link `digest` was for is done.
    pub fn finish(&mut self, digest: &Digest) -> Result<(), LinkError> {
        self.change(|kept| kept.digest == *digest, |kept| kept.phase = Phase::Done)
    }

    /// Void every link of `subject` that is alive.
    pub fn void(&mut self, subject: &str) -> Result<(), LinkError> {
        self.change(
            |kept| kept.subject.as_deref() == Some(subject),
            |kept| kept.phase = Phase::Ended,
        )
    }

    /// Void every link that is alive: after a restore, one that was used since the backup would be open again (IDP-8.8).
    pub fn void_all(&mut self) -> Result<(), LinkError> {
        self.change(|_| true, |kept| kept.phase = Phase::Ended)
    }

    /// Change every link that is alive and `is_meant`; nothing is written when there is none.
    fn change(&mut self, is_meant: impl Fn(&Kept) -> bool, change: impl Fn(&mut Kept)) -> Result<(), LinkError> {
        let mut document = self.document.clone();
        document
            .links
            .iter_mut()
            .filter(|kept| kept.is_alive() && is_meant(kept))
            .for_each(change);
        if document == self.document {
            return Ok(());
        }
        self.keep(document)
    }

    /// The instant of the last look, by the system clock.
    pub const fn seen(&self) -> SystemTime {
        self.document.seen
    }
}
