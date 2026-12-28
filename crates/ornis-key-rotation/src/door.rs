//! The doors of a rotation (ARC-2.2).

use ornis_catalog::ErrorMessage;
use ornis_random::TaskIdentifier;

/// Why who holds a key did not do its part: what a person reads, when it can do something.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyError(pub Option<ErrorMessage>);

/// What a call to a door gives.
pub type Done = Result<(), KeyError>;

/// One kind of key that can be brought back. Each call may be made again, also by a program that starts again after a cut, and
/// brings the same end: whoever holds the keys remembers of which task they are.
pub trait Changed: Send + Sync {
    /// The identifier of its step: stable, because the journal names it.
    fn identifier(&self) -> &'static str;

    /// What keeps it from being changed. It changes nothing.
    fn check(&self, task: TaskIdentifier) -> Vec<KeyError>;

    /// Make the new value, use it, and keep the earlier one.
    fn change(&self, task: TaskIdentifier) -> Done;

    /// Prove that the new value works.
    fn verify(&self, task: TaskIdentifier) -> Done;

    /// Bring the earlier value back, however far the change came.
    fn undo(&self, task: TaskIdentifier) -> Done;

    /// Forget the earlier value.
    fn forget(&self, task: TaskIdentifier) -> Done;
}

/// Something that cannot be brought back, or that harms nobody when it is done alone.
pub trait Finished: Send + Sync {
    /// The identifier of its step.
    fn identifier(&self) -> &'static str;

    /// Do it. The same again brings the same end.
    fn finish(&self, task: TaskIdentifier) -> Done;

    /// Whether nothing of it happened, although it failed or was cut: the rotation is then undone. Who cannot say it for sure says
    /// no.
    fn did_nothing(&self, _task: TaskIdentifier) -> bool {
        false
    }
}

/// The services of the modules, which stop while their keys change (EXP-2.3).
pub trait Pause: Send + Sync {
    /// The names by which they are held.
    fn services(&self) -> Vec<String>;

    /// Stop them, once it is written which ones have to start again.
    fn begin(&self, task: TaskIdentifier) -> Done;

    /// Start those again. One that does not start is asked for again later, and stops nothing.
    fn end(&self, task: TaskIdentifier) -> Done;
}
