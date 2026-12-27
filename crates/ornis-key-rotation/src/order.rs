//! The order of a rotation (SEC-5.3): what can come back first, what cannot after it, and only then what is forgotten.

use crate::door::{Changed, Done, Finished, KeyError, Pause};
use ornis_random::TaskIdentifier;
use std::sync::Arc;

/// What one step does.
#[derive(Clone)]
enum Kind {
    /// The modules stop.
    Pause(Arc<dyn Pause>),
    /// One kind of key changes, and can come back.
    Change(Arc<dyn Changed>),
    /// Something is done that cannot be brought back.
    Finish(Arc<dyn Finished>),
    /// Every earlier value is forgotten: each new one works.
    Forget(Vec<Arc<dyn Changed>>),
    /// The modules start.
    Resume(Arc<dyn Pause>),
}

/// One step of a rotation.
#[derive(Clone)]
pub struct Part {
    kind: Kind,
    /// The names of the modules that are held during it.
    held: Vec<String>,
    is_only_finished: bool,
}

/// The steps of a rotation, while they are put in order.
pub struct Order {
    parts: Vec<Part>,
    pause: Option<Arc<dyn Pause>>,
    finish_from: Option<usize>,
    changed: Vec<Arc<dyn Changed>>,
}

impl Order {
    /// Begin with the pause of the modules, when there is one.
    pub fn new(pause: Option<Arc<dyn Pause>>) -> Self {
        let mut order = Self {
            parts: Vec::new(),
            finish_from: None,
            changed: Vec::new(),
            pause: pause.clone(),
        };
        if let Some(pause) = pause {
            order.add(Kind::Pause(pause), false);
        }
        order
    }

    fn add(&mut self, kind: Kind, is_only_finished: bool) {
        let is_last = matches!(kind, Kind::Resume(_));
        let held = self.pause.as_ref().filter(|_| !is_last);
        self.parts.push(Part {
            held: held.map(|pause| pause.services()).unwrap_or_default(),
            kind,
            is_only_finished,
        });
    }

    /// From here on, a task that a cut interrupted is finished: each part after this says by itself how far it came.
    pub fn finish_from_here(&mut self) {
        self.finish_from.get_or_insert(self.parts.len());
    }

    /// Change `key`, which can come back.
    pub fn change(&mut self, key: Arc<dyn Changed>) {
        self.changed.push(key.clone());
        self.add(Kind::Change(key), false);
    }

    /// Do `last`: from it on nothing is undone, unless it says that it did nothing.
    pub fn finish(&mut self, last: Arc<dyn Finished>) {
        self.finish_from_here();
        self.add(Kind::Finish(last), true);
    }

    /// Forget the earlier values, and start the modules: the parts in order, and the position of the first one from which an
    /// interrupted task is finished.
    pub fn end(mut self) -> (Vec<Part>, usize) {
        self.finish_from_here();
        let changed = std::mem::take(&mut self.changed);
        if !changed.is_empty() {
            self.add(Kind::Forget(changed), true);
        }
        if let Some(pause) = self.pause.clone() {
            self.add(Kind::Resume(pause), true);
        }
        let finish_from = self.finish_from.unwrap_or(self.parts.len());
        (self.parts, finish_from)
    }
}

impl Part {
    /// Its identifier.
    pub fn identifier(&self) -> &'static str {
        match &self.kind {
            Kind::Pause(_) => "pause",
            Kind::Change(key) => key.identifier(),
            Kind::Finish(last) => last.identifier(),
            Kind::Forget(_) => "forget-earlier",
            Kind::Resume(_) => "resume",
        }
    }

    /// The names of the modules that it holds.
    pub fn held(&self) -> &[String] {
        &self.held
    }

    /// Whether the modules are given back when it begins: every key is one that they know.
    pub const fn gives_back(&self) -> bool {
        matches!(self.kind, Kind::Resume(_))
    }

    /// Whether the rotation is not undone any more once it began.
    pub const fn is_only_finished(&self) -> bool {
        self.is_only_finished
    }

    /// Whether nothing of it happened, although it failed or was cut.
    pub fn did_nothing(&self, task: TaskIdentifier) -> bool {
        matches!(&self.kind, Kind::Finish(last) if last.did_nothing(task))
    }

    /// What keeps it from being done.
    pub fn check(&self, task: TaskIdentifier) -> Vec<KeyError> {
        match &self.kind {
            Kind::Change(key) => key.check(task),
            _ => Vec::new(),
        }
    }

    /// Do it.
    pub fn apply(&self, task: TaskIdentifier) -> Done {
        match &self.kind {
            Kind::Pause(pause) => pause.begin(task),
            Kind::Change(key) => key.change(task),
            Kind::Finish(last) => last.finish(task),
            Kind::Forget(keys) => keys.iter().try_for_each(|key| key.forget(task)),
            Kind::Resume(pause) => pause.end(task),
        }
    }

    /// Prove that a new key works.
    pub fn verify(&self, task: TaskIdentifier) -> Done {
        match &self.kind {
            Kind::Change(key) => key.verify(task),
            _ => Ok(()),
        }
    }

    /// Bring back what was before it. The modules start once nothing holds them.
    pub fn undo(&self, task: TaskIdentifier) -> Done {
        match &self.kind {
            Kind::Change(key) => key.undo(task),
            _ => Ok(()),
        }
    }
}
