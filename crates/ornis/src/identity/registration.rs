//! What a person does with its link, and what `ornis` sees of its passkeys (IDP-4.5, IDP-4.11, IDP-8.5, ACS-6.6).

use crate::identity::codes::CODE_LENGTH;
use crate::identity::confirming::Confirmed;
use crate::identity::service::{PeopleError, PeopleService};
use ornis_access::{Assignment, ConfirmedAction, People, Seen, Standing, Subject};
use ornis_identity::ProviderError;
use ornis_one_time_link::{Cookie, Kept, LinkError, Phase};
use ornis_record::{Action, Actor, Target, TargetMember};
use std::fmt;
use std::net::IpAddr;
use zeroize::Zeroizing;

/// The address of the page of the provider that the browser opens. It holds a login code: it is given to that
/// browser and written nowhere (IDP-8.5).
pub struct ProviderPage(Zeroizing<String>);

impl ProviderPage {
    /// The address.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for ProviderPage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ProviderPage(..)")
    }
}

/// What the use of a link gives to its browser.
#[derive(Debug)]
pub struct Registering {
    /// The cookie that lets it go on.
    pub cookie: Cookie,
    /// What is kept of the link.
    pub link: Kept,
    /// The page of the provider, or why there is none yet: "Try again" asks for it. A link that is for nobody
    /// yet has no page: the first start and the rescue go on by themselves.
    pub page: Option<Result<ProviderPage, PeopleError>>,
}

/// How far a registration is, as the page of the link asks (ACS-6.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    /// The passkey does not exist yet.
    Waiting,
    /// It exists, the person is in its group, and the page goes on to the sign-in.
    Done,
}

impl PeopleService {
    /// Use `link`, asked from `source` by a browser. A link for nobody yet, that of the first start or of
    /// the rescue, is used too, and its caller goes on.
    pub fn use_link(&self, link: &str, source: IpAddr) -> Result<Registering, PeopleError> {
        let _turn = self.turn();
        let used = self.links().redeem(link, source)?;
        let subject = subject_of(&used.link);
        let (actor, target) = match &subject {
            Some(subject) => (self.actor(subject), self.target(subject)),
            None => (Actor::ORNIS, Target::new()),
        };
        let recorded = self.record(actor, Action::LinkUsed, target);
        let page = subject.map(|subject| recorded.and_then(|()| self.open_registration(&subject)));
        Ok(Registering {
            cookie: used.cookie,
            link: used.link,
            page,
        })
    }

    fn open_registration(&self, subject: &Subject) -> Result<ProviderPage, PeopleError> {
        let now = self.shared.clock.now();
        let opened = |people: &mut People| people.open_registration(subject, now, now + CODE_LENGTH);
        self.shared.file.change(opened)??;
        self.new_page(subject)
    }

    /// Another page for the same browser, with another code: the one before is void (IDP-8.5).
    pub fn try_again(&self, cookie: &str) -> Result<ProviderPage, PeopleError> {
        let _turn = self.turn();
        let link = self.links().of_browser(cookie)?;
        let subject = subject_of(&link).ok_or(LinkError::Expired)?;
        // The passkey may already exist, made with the code before; and a cut may have come before its link was finished.
        self.look_at(&subject)?;
        self.finish_registered(&subject)?;
        self.links().of_browser(cookie)?;
        let now = self.shared.clock.now();
        self.shared.file.change(|people| {
            let extended = people.extend_registration(&subject, now + CODE_LENGTH);
            extended.or_else(|_| people.open_registration(&subject, now, now + CODE_LENGTH))
        })??;
        self.new_page(&subject)
    }

    /// A page of the provider for `subject`, which is in no group and whose other codes are void.
    fn new_page(&self, subject: &Subject) -> Result<ProviderPage, PeopleError> {
        if let Err(error) = self.shared.tell(subject) {
            return Err(told_error(error));
        }
        self.void_codes_of(subject)?;
        // Somebody else may have used the code of before: its session would have the role with the next passkey.
        self.shared.provider.end_sessions(subject)?;
        let ends = self.shared.clock.now() + CODE_LENGTH;
        let code = self.shared.provider.login_code(subject, CODE_LENGTH)?;
        self.codes().add(subject, &code, ends)?;
        let issuer = self.people().issuer().to_owned();
        Ok(ProviderPage(Zeroizing::new(format!("{issuer}/lc/{}", code.expose()))))
    }

    /// Void every code of `subject` that is open.
    pub(super) fn void_codes_of(&self, subject: &Subject) -> Result<(), PeopleError> {
        let codes = self.codes().of(subject);
        for code in codes {
            self.shared.void(&code).map_err(told_error)?;
        }
        Ok(())
    }

    /// How far the registration of the browser with `cookie` is.
    pub fn progress(&self, cookie: &str) -> Result<Progress, PeopleError> {
        let _turn = self.turn();
        let link = self.links().of_browser(cookie)?;
        let subject = subject_of(&link).ok_or(LinkError::Expired)?;
        let seen = self.look_at(&subject)?;
        let person = self.person(&subject)?;
        if seen.was_admitted || person.standing == Standing::Active {
            // It is in its group only once the provider was told (IDP-4.5).
            return Ok(if person.pending.is_none() {
                Progress::Done
            } else {
                Progress::Waiting
            });
        }
        // Two passkeys for one link: it is void.
        let is_void = seen.unknown > 0;
        if is_void {
            Err(LinkError::Expired.into())
        } else {
            Ok(Progress::Waiting)
        }
    }

    /// The page of the provider where whoever confirmed it with a fresh sign-in makes its second passkey (ADM-5.1): with
    /// only an open session somebody else could make one that `ornis` takes as known (IDP-4.11).
    pub fn second_passkey(&self, confirmed: &Confirmed) -> Result<String, PeopleError> {
        let _turn = self.turn();
        let subject = confirmed.by();
        confirmed.spend(ConfirmedAction::AddPasskey, Some(subject))?;
        self.look_at(subject)?;
        let now = self.shared.clock.now();
        self.shared
            .file
            .change(|people| people.open_second_passkey(subject, now, now + CODE_LENGTH))??;
        Ok(format!("{}/signup/add-passkey", self.people().issuer()))
    }

    /// Look at the passkeys of `subject` now (IDP-4.11). The one of its link puts it in its group; any
    /// other is removed at once, its sessions end and its link is void.
    pub(super) fn look_at(&self, subject: &Subject) -> Result<Seen, PeopleError> {
        let before = self.person(subject)?;
        if before.is_removed || before.pending.as_ref().is_some_and(|pending| pending.makes) {
            return Ok(Seen::default());
        }
        let observed = self.shared.provider.passkeys(subject)?;
        let now = self.shared.clock.now();
        // What is found is in the record before anything changes: the notices are made from it, so that whoever looked,
        // and whatever is cut, nobody misses one.
        let mut people = self.people();
        let seen = people.passkeys_seen(subject, &observed, now);
        if seen.unknown > 0 {
            let count = seen.unknown.to_string();
            let target = self.target(subject).with(TargetMember::Item, count);
            self.record(Actor::ORNIS, Action::PasskeyRemoved, target)?;
        }
        let admitted = match before.standing {
            _ if !seen.was_admitted => None,
            Standing::Invited => Some((Action::PersonJoined, TargetMember::Role, before.role.key().to_owned())),
            Standing::Active => Some((Action::PasskeyAdded, TargetMember::Item, admitted_by(&people, subject))),
            Standing::Registering => None,
        };
        if let Some((action, member, value)) = admitted {
            let target = self.target(subject).with(member, value);
            self.record(self.actor(subject), action, target)?;
        }
        self.shared
            .file
            .change(|people| people.passkeys_seen(subject, &observed, now))?;
        if seen.unknown > 0 {
            self.links().void(subject.as_str())?;
        }
        self.finish_registered(subject)?;
        // What fails now is told by the watch, which goes on until it is done.
        let _left = self.shared.tell(subject);
        Ok(seen)
    }

    /// After a restore, before the provider answers outside loopback (IDP-8.8): every link of before is void, and so is every
    /// login code that the restored folder holds. Until it is done, the provider stays closed.
    pub fn end_what_was_open(&self) -> Result<(), PeopleError> {
        let _turn = self.turn();
        self.links().void_all()?;
        let codes = self.codes().all();
        for code in codes {
            self.shared.void(&code).map_err(told_error)?;
        }
        for person in self.people().present() {
            if person.admission.is_some() {
                self.close_registration(&person.subject)?;
            }
        }
        Ok(())
    }

    /// Create the administrator `name`, whom `actor` names while a restore waits for one (BKP-5.6): who it is, and the page of
    /// the provider where it makes its passkey.
    pub(crate) fn create_administrator(
        &self,
        actor: Actor,
        name: &str,
    ) -> Result<(Subject, ProviderPage), PeopleError> {
        let _turn = self.turn();
        let invited = self.new_person(name, None, Assignment::Administrator)?;
        let subject = invited.subject.clone();
        let target = self
            .target(&subject)
            .with(TargetMember::Role, Assignment::Administrator.key());
        self.record(actor, Action::PersonInvited, target)?;
        let now = self.shared.clock.now();
        self.shared
            .file
            .change(|people| people.add_administrator(invited, now))??;
        self.shared.tell(&subject).map_err(told_error)?;
        let page = self.open_registration(&subject)?;
        Ok((subject, page))
    }

    /// Take `subject` back, whom the same `actor` created a moment ago. Whether it is gone: one that has its passkey stays.
    pub(crate) fn take_back_administrator(&self, actor: Actor, subject: &Subject) -> Result<bool, PeopleError> {
        let _turn = self.turn();
        self.look_at(subject)?;
        let person = self.person(subject)?;
        if person.is_removed {
            return Ok(true);
        }
        if person.standing == Standing::Active {
            return Ok(false);
        }
        self.close_registration(subject)?;
        self.record(actor, Action::PersonRemoved, self.target_with_role(subject)?)?;
        self.shared.file.change(|people| people.remove(subject))??;
        self.shared.tell(subject).map_err(told_error)?;
        Ok(true)
    }

    /// Look whether `subject`, whose page is open, has its passkey.
    pub(crate) fn admit(&self, subject: &Subject) -> Result<(), PeopleError> {
        let _turn = self.turn();
        self.look_at(subject).map(drop)
    }

    /// Finish the link with which `subject` registered. A cut between its passkey and this leaves it alive, for somebody who
    /// is already in its group: it is done again at each look.
    pub(super) fn finish_registered(&self, subject: &Subject) -> Result<(), PeopleError> {
        let person = self.person(subject)?;
        let has_registered = person.standing == Standing::Active
            && person
                .admission
                .as_ref()
                .is_some_and(|admission| admission.passkey.is_some());
        let link = self.links().of(subject.as_str()).cloned();
        match link.filter(|link| has_registered && matches!(link.phase, Phase::Used { .. })) {
            Some(link) => Ok(self.links().finish(&link.digest)?),
            None => Ok(()),
        }
    }

    /// The registration of `subject` ends: a new link takes its place, or its time ended.
    pub(super) fn close_registration(&self, subject: &Subject) -> Result<(), PeopleError> {
        self.shared.file.change(|people| people.close_registration(subject))?;
        self.shared.tell(subject).map_err(told_error)
    }
}

/// The identifier of the passkey that the open registration of `subject` admitted.
fn admitted_by(people: &People, subject: &Subject) -> String {
    let admission = people.person(subject).and_then(|person| person.admission.clone());
    admission.and_then(|admission| admission.passkey).unwrap_or_default()
}

/// The person that a link is for.
fn subject_of(link: &Kept) -> Option<Subject> {
    link.subject.clone().and_then(|subject| Subject::try_from(subject).ok())
}

/// Why the provider was not told, as the error of a change.
pub(super) fn told_error(error: crate::identity::telling::NotTold) -> PeopleError {
    use crate::identity::telling::NotTold;
    match error {
        NotTold::Provider(error) => error.into(),
        NotTold::Disk(error) => error.into(),
        NotTold::Differs => ProviderError::Unintelligible.into(),
    }
}
