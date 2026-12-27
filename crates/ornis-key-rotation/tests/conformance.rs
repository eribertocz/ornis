//! The suite that every door of a key that can come back passes (ARC-2.2): the one in memory here, and the real ones in
//! `crates/ornis/tests/`.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "test support, not used whole by every test program; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_key_rotation::Changed;
use ornis_random::TaskIdentifier;
use std::fmt::Debug;

fn task(first: u8) -> TaskIdentifier {
    TaskIdentifier::parse(&format!("{first:02x}0102030405060708090a0b0c0d0e0f")).expect("an identifier")
}

/// Everything that the suite asks. `value` says which values are in force and which are kept beside them, and `is_new`
/// whether each one is another than in a value of before.
pub fn passes<Value: PartialEq + Debug>(
    key: &dyn Changed,
    value: &dyn Fn() -> Value,
    is_new: &dyn Fn(&Value, &Value) -> bool,
) {
    comes_back(key, value, is_new);
    only_its_task(key, value, is_new);
    is_forgotten(key, value, is_new);
}

/// What a task changed comes back, however often it is asked.
pub fn comes_back<Value: PartialEq + Debug>(
    key: &dyn Changed,
    value: &dyn Fn() -> Value,
    is_new: &dyn Fn(&Value, &Value) -> bool,
) {
    let (before, one) = (value(), task(1));
    assert_eq!(key.check(one), Vec::new());
    assert_eq!(value(), before, "a check changes nothing");
    // Nothing was changed: nothing comes back, and nothing is forgotten.
    assert_eq!((key.undo(one), key.forget(one)), (Ok(()), Ok(())));
    assert_eq!(value(), before);
    // Changed and brought back, each more than once, as after a cut.
    assert_eq!((key.change(one), key.verify(one)), (Ok(()), Ok(())));
    assert!(is_new(&before, &value()));
    for _ in 0..2 {
        assert_eq!(key.undo(one), Ok(()));
        assert_eq!(value(), before, "it came back");
    }
}

/// A task never brings back what another one changed. The provider knows no task, and its part is not asked for it: the engine
/// has one task at a time.
pub fn only_its_task<Value: PartialEq + Debug>(
    key: &dyn Changed,
    value: &dyn Fn() -> Value,
    is_new: &dyn Fn(&Value, &Value) -> bool,
) {
    let before = value();
    assert_eq!((key.change(task(2)), key.verify(task(2))), (Ok(()), Ok(())));
    assert_eq!(key.undo(task(1)), Ok(()));
    assert!(is_new(&before, &value()), "only its own task brings it back");
    assert_eq!(key.undo(task(2)), Ok(()));
    assert_eq!(value(), before);
}

/// What is forgotten never comes back. The issuing helper forgets a permission with the first use of the new one, and not with
/// the end of the task.
pub fn is_forgotten<Value: PartialEq + Debug>(
    key: &dyn Changed,
    value: &dyn Fn() -> Value,
    is_new: &dyn Fn(&Value, &Value) -> bool,
) {
    let (before, last) = (value(), task(3));
    assert_eq!((key.change(last), key.verify(last)), (Ok(()), Ok(())));
    for _ in 0..2 {
        assert_eq!(key.forget(last), Ok(()));
    }
    let after = value();
    assert!(is_new(&before, &after));
    assert_eq!(key.undo(last), Ok(()));
    assert_eq!(value(), after);
}
