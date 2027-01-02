//! The console: everything that it remembers, and the first look at each request.

use crate::answer::Answer;
use crate::asked::{Asked, Site};
use crate::attempts::Attempts;
use crate::choice::read_in;
use crate::document::{Document, Form, Operation};
use crate::files::Files;
use crate::gate::COOKIE;
use crate::log::Unheard;
use crate::orders::Orders;
use crate::pages::Pages;
use crate::places::Places;
use crate::problem::Refusal;
use crate::program::Program;
use crate::sessions::{SessionKey, Sessions};
use crate::turns::{Turn, Turns};
use ornis_catalog::{Catalogs, Language};
use ornis_clock::{Clock, Monotonic};
use ornis_random::{Randomness, TaskIdentifier};
use serde_json::Value;
use std::sync::{Arc, PoisonError, RwLock};

/// The headers of every answer (NET-4.6), which are those that the tests of the console use too.
const HEADERS: &str = include_str!("../../../console/security-headers.json");

/// The console of one program. It outlives what is behind it: a task that nothing may follow puts another in its place.
pub struct Console<P: Program> {
    pub(crate) document: Document,
    pub(crate) sessions: Sessions,
    pub(crate) orders: Orders,
    pub(crate) attempts: Attempts<P::Attempt>,
    pub(crate) clock: Arc<dyn Clock + Send + Sync>,
    pub(crate) site: Site,
    /// Who asks the provider for something without a session at this moment.
    pub(crate) entering: Places,
    /// Who confirms an order.
    pub(crate) confirming: Places,
    pub(crate) unheard: Unheard,
    turns: Turns,
    files: Files,
    catalogs: Catalogs,
    headers: Vec<(String, String)>,
    pub(crate) randomness: Arc<dyn Randomness + Send + Sync>,
    program: RwLock<Option<Arc<P>>>,
}

impl<P: Program> Console<P> {
    /// The console at `site`, with the pages of `files`. `None` when the document of this version states no permission for an
    /// operation: it never serves then.
    pub fn new(
        site: Site,
        files: Files,
        (clock, monotonic): (Arc<dyn Clock + Send + Sync>, Arc<dyn Monotonic + Send + Sync>),
        randomness: Arc<dyn Randomness + Send + Sync>,
    ) -> Option<Self> {
        let headers: Value = serde_json::from_str(HEADERS).ok()?;
        let headers = headers.as_object()?.iter();
        let catalogs = Catalogs::read().ok()?;
        let opening = |files: &Files, language| Some(Pages::new((&catalogs, files), language)?.opening());
        let files = files.with_opening(opening);
        Some(Self {
            document: Document::read()?,
            sessions: Sessions::new(monotonic.clone(), randomness.clone()),
            orders: Orders::new(monotonic.clone()),
            attempts: Attempts::new(monotonic, randomness.clone()),
            clock,
            site,
            entering: Places::default(),
            confirming: Places::default(),
            unheard: Unheard::default(),
            turns: Turns::default(),
            files,
            catalogs,
            headers: headers
                .map(|(name, value)| Some((name.to_ascii_lowercase(), value.as_str()?.to_owned())))
                .collect::<Option<_>>()?,
            randomness,
            program: RwLock::default(),
        })
    }

    /// Put `program` behind the console from now on; with `None` it answers that it cannot.
    pub fn put(&self, program: Option<Arc<P>>) {
        *self.program.write().unwrap_or_else(PoisonError::into_inner) = program;
    }

    /// The pages of the server in the language of the browser of `asked`.
    pub(crate) fn pages(&self, asked: &Asked) -> Result<Pages<'_>, Refusal> {
        let language = Language::of_browser(asked.header("accept-language").unwrap_or_default());
        Pages::new((&self.catalogs, &self.files), language).ok_or(Refusal::failed())
    }

    pub(crate) fn program(&self) -> Result<Arc<P>, Refusal> {
        let program = self.program.read().unwrap_or_else(PoisonError::into_inner);
        program.clone().ok_or(Refusal::failed())
    }

    /// The headers that every answer has.
    pub fn headers(&self) -> &[(String, String)] {
        &self.headers
    }

    /// Answer `asked`. It may wait for a disk or for a provider.
    pub fn answer(&self, asked: &Asked) -> Answer {
        let Ok(identifier) = TaskIdentifier::draw(self.randomness.as_ref()) else {
            return Answer::empty(500);
        };
        if !asked.is_to(&self.site) {
            return Answer::refused(Refusal::of_another_origin(), identifier);
        }
        if let Some((operation, path)) = self.document.find(&asked.method, &asked.path) {
            return self.operate(asked, (operation, path), identifier);
        }
        self.file(asked)
            .unwrap_or_else(|| Answer::refused(Refusal::absent(), identifier))
    }

    /// The page or the file that `asked` names, from the memory: it waits for nothing.
    pub(crate) fn file(&self, asked: &Asked) -> Option<Answer> {
        let is_read = asked.method == "GET" || asked.method == "HEAD";
        let is_one = is_read && !asked.path.starts_with("/api/") && asked.is_to(&self.site);
        let is_file = is_one && self.document.find(&asked.method, &asked.path).is_none();
        is_file.then(|| self.files.answer(asked, read_in(asked))).flatten()
    }

    /// The session of `asked`, when it still is.
    pub(crate) fn session_of(&self, asked: &Asked) -> Option<SessionKey> {
        self.sessions.find(asked.cookie(COOKIE)).ok().map(|(key, _)| key)
    }

    /// The answer to `asked`, of a person that asks for too much at a time.
    pub(crate) fn too_many(&self, asked: &Asked) -> Answer {
        let Ok(identifier) = TaskIdentifier::draw(self.randomness.as_ref()) else {
            return Answer::empty(500);
        };
        let refused = Answer::refused(Refusal::new(429), identifier);
        let operation = self
            .document
            .find(&asked.method, &asked.path)
            .map(|(operation, _)| operation);
        let is_opened = |operation: &&Operation| matches!(operation.form, Form::Page | Form::Address);
        let Some(operation) = operation.filter(is_opened) else {
            return refused;
        };
        // What the browser itself opens answers a person with a page (ADM-1.9), whose identifier is in the log.
        self.tell(
            identifier,
            (&operation.name, "429"),
            self.sessions.works(asked.cookie(COOKIE)),
        );
        self.pages(asked)
            .map_or(refused, |pages| pages.not_signed_in(500, identifier))
    }

    /// The turn of one more request of the person of `session`; `None` when it has too many at this moment.
    pub(crate) fn turn_of(&self, session: Option<SessionKey>) -> Option<Turn> {
        let person = session
            .and_then(|session| self.sessions.get(session).ok())
            .map(|seen| seen.person);
        self.turns.take(person.map(|person| (person.issuer, person.subject)))
    }

    /// Whether the session `session` still is: what is kept for one that ended is of nobody. It is no use of it.
    pub fn lasts(&self, session: SessionKey) -> bool {
        self.sessions.lasts(session)
    }

    /// The task `task` as the person of `session` sees it now; `None` when nobody may see it any more (ARC-3.3). It is no use of
    /// the session.
    pub(crate) fn progress(&self, task: &str, session: SessionKey) -> Option<Value> {
        let known = self.sessions.get(session).ok()?;
        let operation = self.document.operations().iter().find(|one| one.name == "watchTask")?;
        let program = self.program().ok()?;
        let person = self.look(&program, (session, &known), operation).ok()?;
        program.task(task, (&person, session))
    }
}
