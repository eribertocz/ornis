//! The console: everything that it remembers, and the first look at each request.

use crate::answer::Answer;
use crate::asked::{Asked, Site};
use crate::attempts::Attempts;
use crate::document::Document;
use crate::files::Files;
use crate::orders::Orders;
use crate::pages::Pages;
use crate::problem::Refusal;
use crate::program::Program;
use crate::sessions::{SessionKey, Sessions};
use ornis_catalog::Catalogs;
use ornis_clock::{Clock, Monotonic};
use ornis_random::{Randomness, TaskIdentifier};
use serde_json::Value;
use std::sync::atomic::AtomicUsize;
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
    /// How many ask for something without a session at this moment.
    pub(crate) entering: AtomicUsize,
    files: Files,
    catalogs: Catalogs,
    headers: Vec<(String, String)>,
    randomness: Arc<dyn Randomness + Send + Sync>,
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
        Some(Self {
            document: Document::read()?,
            sessions: Sessions::new(monotonic.clone(), randomness.clone()),
            orders: Orders::new(monotonic.clone()),
            attempts: Attempts::new(monotonic, randomness.clone()),
            clock,
            site,
            entering: AtomicUsize::new(0),
            files,
            catalogs: Catalogs::read().ok()?,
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
        Pages::new((&self.catalogs, &self.files), asked.header("accept-language")).ok_or(Refusal::failed())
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
        let is_read = asked.method == "GET" || asked.method == "HEAD";
        let file = || self.files.answer(asked);
        let found = (is_read && !asked.path.starts_with("/api/")).then(file).flatten();
        found.unwrap_or_else(|| Answer::refused(Refusal::absent(), identifier))
    }

    /// The task `task` as the person of `session` sees it now; `None` when nobody may see it any more (ARC-3.3). It is no use of
    /// the session.
    pub(crate) fn progress(&self, task: &str, session: SessionKey) -> Option<Value> {
        let known = self.sessions.get(session).ok()?;
        let operation = self.document.operations().iter().find(|one| one.name == "watchTask")?;
        let program = self.program().ok()?;
        let person = self.look(&program, (session, &known), operation).ok()?;
        program.task(task, &person)
    }
}
