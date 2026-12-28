//! The authority that a rotation may still undo (SEC-5.3): it stays beside the new one, closed as it was, until the task that
//! kept it brings it back or forgets it. Neither needs the recovery key, which nobody has any more after a cut.

use crate::helper::Refusal;
use crate::kept::{EarlierAuthority, Kept, KeptAuthority};
use ornis_random::TaskIdentifier;

/// Whether `before` is of `task`.
fn is_of(before: &EarlierAuthority, task: TaskIdentifier) -> bool {
    before.task == task.to_string()
}

/// Keep the authority as it is now for `task`. The same task again keeps the first; one that another task left is
/// replaced, because that task has ended.
pub(crate) fn keep(kept: &Kept, task: TaskIdentifier) -> Result<(), Refusal> {
    let authority = kept.authority()?.ok_or(Refusal::Absent)?;
    if authority.before.as_ref().is_some_and(|before| is_of(before, task)) {
        return Ok(());
    }
    let before = EarlierAuthority {
        task: task.to_string(),
        installation: authority.installation.clone(),
        root: authority.root.clone(),
        intermediate: authority.intermediate.clone(),
        intermediate_key: authority.intermediate_key.clone(),
        // The open key of a root is never beside another one.
        sealed_root_key: authority.sealed_root_key.clone().ok_or(Refusal::Open)?,
    };
    Ok(kept.write_authority(&KeptAuthority {
        before: Some(before),
        ..authority
    })?)
}

/// Bring back the authority that `task` kept. When it kept none, nothing changes.
pub(crate) fn bring_back(kept: &Kept, task: TaskIdentifier) -> Result<(), Refusal> {
    let Some(mut authority) = kept.authority()? else {
        return Ok(());
    };
    let Some(before) = authority.before.take_if(|before| is_of(before, task)) else {
        return Ok(());
    };
    Ok(kept.write_authority(&KeptAuthority {
        version: authority.version,
        installation: before.installation,
        root: before.root,
        intermediate: before.intermediate,
        intermediate_key: before.intermediate_key,
        sealed_root_key: Some(before.sealed_root_key),
        before: None,
    })?)
}

/// Forget the authority that `task` kept.
pub(crate) fn forget(kept: &Kept, task: TaskIdentifier) -> Result<(), Refusal> {
    let Some(mut authority) = kept.authority()? else {
        return Ok(());
    };
    if authority.before.take_if(|before| is_of(before, task)).is_some() {
        kept.write_authority(&authority)?;
    }
    Ok(())
}

/// The task that kept an authority and sealed another root key in its place, if one did.
pub(crate) fn replaced_by(kept: &Kept) -> Result<Option<String>, Refusal> {
    let authority = kept.authority()?.ok_or(Refusal::Absent)?;
    let sealed = authority.sealed_root_key;
    let is_new = |before: &EarlierAuthority| sealed.as_ref().is_some_and(|sealed| *sealed != before.sealed_root_key);
    Ok(authority.before.filter(is_new).map(|before| before.task))
}
