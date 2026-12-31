//! The progress of a task as server-sent events (ARC-3.3): the whole task at each change, and a sign of life between them.

use crate::console::Console;
use crate::program::Program;
use crate::sessions::SessionKey;
use bytes::Bytes;
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc::{Receiver, Sender, channel};
use tokio::time::Instant;

/// How often the task is looked at.
const LOOK: Duration = Duration::from_millis(500);
/// How long without an event before a sign of life: half of what the document promises.
const ALIVE: Duration = Duration::from_secs(5);

/// The events of `task` for `session`, until it ends, or until the session or the role of its person does.
pub(crate) fn events<P: Program>(console: Arc<Console<P>>, task: String, session: SessionKey) -> Receiver<Bytes> {
    // One that nobody takes holds the next: a browser that reads slowly receives fewer.
    let (sender, receiver) = channel(1);
    let _following = tokio::spawn(follow(console, task, session, sender));
    receiver
}

/// The task as `console` shows it now.
async fn look<P: Program>(console: &Arc<Console<P>>, task: &str, session: SessionKey) -> Option<Value> {
    let (console, task) = (console.clone(), task.to_owned());
    let looked = tokio::task::spawn_blocking(move || console.progress(&task, session));
    looked.await.ok().flatten()
}

async fn follow<P: Program>(console: Arc<Console<P>>, task: String, session: SessionKey, sender: Sender<Bytes>) {
    let mut told: Option<Value> = None;
    let mut last = Instant::now();
    while let Some(state) = look(&console, &task, session).await {
        let is_new = told
            .as_ref()
            .is_none_or(|told| without_clock(told) != without_clock(&state));
        let is_over = state.get("state").is_some_and(|state| state != "running");
        let event = if is_new {
            told = Some(state.clone());
            Some(format!("event: task\ndata: {state}\n\n"))
        } else {
            (last.elapsed() >= ALIVE).then(|| "event: alive\ndata: {}\n\n".to_owned())
        };
        if let Some(event) = event {
            if sender.send(event.into()).await.is_err() {
                return;
            }
            last = Instant::now();
        }
        if is_over {
            return;
        }
        // Until the next look, unless the browser leaves before.
        if tokio::time::timeout(LOOK, sender.closed()).await.is_ok() {
            return;
        }
    }
}

/// `task` without the instant at which it was asked and what is counted from it: alone they are no news.
fn without_clock(task: &Value) -> Value {
    let mut task = task.clone();
    if let Some(members) = task.as_object_mut() {
        members.remove("clock");
        members.remove("seconds_left");
    }
    task
}
