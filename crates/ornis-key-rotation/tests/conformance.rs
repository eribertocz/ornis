//! The suite that every door of a key that can come back passes (ARC-2.2): the one in memory here, and the real ones in
//! `crates/ornis/tests/`.

use ornis_key_rotation::Changed;
use ornis_random::TaskIdentifier;
use std::fmt::Debug;

fn task(first: u8) -> TaskIdentifier {
    TaskIdentifier::parse(&format!("{first:02x}0102030405060708090a0b0c0d0e0f")).expect("an identifier")
}

/// `value` says which values are in force and which are kept beside them, and `is_new` whether each one is another than in a
/// value of before.
pub fn passes<Value: PartialEq + Debug>(
    key: &dyn Changed,
    value: &dyn Fn() -> Value,
    is_new: &dyn Fn(&Value, &Value) -> bool,
) {
    let before = value();
    let (one, other) = (task(1), task(2));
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
    // Another task changes it, and keeps what it made.
    assert_eq!((key.change(other), key.verify(other)), (Ok(()), Ok(())));
    assert_eq!(key.undo(one), Ok(()));
    assert!(is_new(&before, &value()), "only its own task brings it back");
    for _ in 0..2 {
        assert_eq!(key.forget(other), Ok(()));
    }
    let after = value();
    assert!(is_new(&before, &after));
    assert_eq!(key.undo(other), Ok(()));
    assert_eq!(value(), after, "what is forgotten never comes back");
}
