//! What waits for the answers of a provider, one at a time.

use std::sync::{Mutex, PoisonError};
use tokio::runtime::Runtime;

/// A runtime of its own. It may end anywhere, also where the program itself waits: nothing waits for it then.
pub(super) struct Waiting(Mutex<Option<Runtime>>);

impl Waiting {
    pub fn new() -> std::io::Result<Self> {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
        Ok(Self(Mutex::new(Some(runtime))))
    }

    /// Wait for `answer`; `None` when this has ended.
    pub fn wait<T>(&self, answer: impl Future<Output = T>) -> Option<T> {
        let runtime = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        runtime.as_ref().map(|runtime| runtime.block_on(answer))
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        let runtime = self.0.get_mut().unwrap_or_else(PoisonError::into_inner);
        // To drop it alone waits for its threads, which the runtime of the program does not allow.
        runtime.take().into_iter().for_each(Runtime::shutdown_background);
    }
}

#[cfg(test)]
mod tests {
    use super::Waiting;

    #[test]
    fn prc_7_5_what_waits_for_a_provider_may_end_where_the_program_waits() {
        let program = tokio::runtime::Builder::new_current_thread().build();
        let waited = program.map(|program| {
            program.block_on(async {
                let of_a_provider =
                    std::thread::spawn(|| Waiting::new().map(|waiting| (waiting.wait(async { 7 }), waiting)));
                of_a_provider
                    .join()
                    .map(|made| made.map(|(answer, _ends_here)| answer).ok())
            })
        });
        assert!(matches!(waited, Ok(Ok(Some(Some(7))))));
    }
}
