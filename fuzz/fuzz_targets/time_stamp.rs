//! The answer of a time-stamping service, which anybody on the way may have written (BKP-4.7): any bytes are refused, or prove the
//! one digest and the one instant that were signed.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_seals::{Question, answered, proved};
use std::time::{Duration, SystemTime};

const QUESTION: &[u8] = include_bytes!("../../crates/ornis-seals/tests/recorded/nonce.tsq");
const ISSUER: &[u8] = include_bytes!("../../crates/ornis-seals/tests/recorded/issuer.der");
/// The instant of the recorded answer, 2017-04-19T06:29:53Z.
const INSTANT: u64 = 1_492_583_393;

fuzz_target!(|data: &[u8]| {
    let part = |from: usize, to: usize| QUESTION.get(from..to).expect("the recorded question");
    let digest = part(24, 56).try_into().expect("a digest");
    let question = Question::new(digest, part(58, 66).try_into().expect("a nonce"));
    let signed = SystemTime::UNIX_EPOCH + Duration::from_secs(INSTANT);
    if let Ok(stamp) = answered(data, &question, &vec![ISSUER.to_vec()]) {
        assert_eq!(stamp.instant, signed);
        let proved = proved(&stamp.token).expect("a right one proves");
        assert_eq!((proved.digest, proved.instant), (digest, signed));
    }
    let _proved = proved(data);
});
