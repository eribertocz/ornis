//! The check of an answer (BKP-4.2, BKP-4.7): real ones that were recorded, right ones, and every change of one.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/authority.rs"]
mod authority;

use authority::{Authority, Wish, now, tagged, time_stamps, written};
use ornis_random::CountingRandomness;
use ornis_seals::{LONGEST_ANSWER, Question, Refused, answered, proved};
use rcgen::ExtendedKeyUsagePurpose;
use std::time::{Duration, SystemTime};

const QUESTION: &[u8] = include_bytes!("recorded/nonce.tsq");
const ANSWER: &[u8] = include_bytes!("recorded/nonce.tsr");
const ISSUER: &[u8] = include_bytes!("recorded/issuer.der");
const PUBLIC: &[u8] = include_bytes!("recorded/public-root.tst");
const PUBLIC_ROOT: &[u8] = include_bytes!("recorded/globalsign-root-r3.der");

/// The question that these bytes write.
fn read(question: &[u8]) -> Question {
    let digest = question[24..56].try_into().expect("a digest");
    let read = Question::new(digest, question[58..66].try_into().expect("a nonce"));
    assert_eq!(read.written(), question);
    read
}

fn at(seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
}

#[test]
fn bkp_4_2_real_answers_that_were_recorded_are_right() {
    let question = read(QUESTION);
    let stamp = answered(ANSWER, &question, &vec![ISSUER.to_vec()]).expect("right");
    // 2017-04-19T06:29:53Z.
    assert_eq!(stamp.instant, at(1_492_583_393));
    let proof = proved(&stamp.token).expect("it proves");
    assert_eq!((&proof.digest[..], proof.instant), (&QUESTION[24..56], stamp.instant));
    // A chain to a root that every system trusts: the token of another service, as its answer had it.
    let proof = proved(PUBLIC).expect("it proves");
    let question = Question::new(proof.digest, [0x3F, 0x2B, 0x95, 0xD0, 0x72, 0x8B, 0xED, 0x57]);
    let answer = tagged(0x30, &[&[0x30, 0x03, 0x02, 0x01, 0x00], PUBLIC].concat());
    let stamp = answered(&answer, &question, &vec![ISSUER.to_vec(), PUBLIC_ROOT.to_vec()]).expect("right");
    assert_eq!((stamp.instant, stamp.token.as_slice()), (at(1_485_963_590), PUBLIC));
    assert_eq!(
        answered(&answer, &question, &vec![ISSUER.to_vec()]),
        Err(Refused::Untrusted)
    );
}

#[test]
fn bkp_4_2_case_17_a_recorded_answer_of_anything_else_is_refused() {
    let question = read(QUESTION);
    let roots = vec![ISSUER.to_vec()];
    assert_eq!(answered(ANSWER, &question, &Vec::new()), Err(Refused::Untrusted));
    let mut other = QUESTION.to_vec();
    other[30] ^= 1;
    assert_eq!(answered(ANSWER, &read(&other), &roots), Err(Refused::OtherDigest));
    let mut other = QUESTION.to_vec();
    other[60] ^= 1;
    assert_eq!(answered(ANSWER, &read(&other), &roots), Err(Refused::OtherNonce));
    let without_nonce = include_bytes!("recorded/without-nonce.tsr");
    assert_eq!(answered(without_nonce, &question, &roots), Err(Refused::OtherNonce));
    let without_certificates = include_bytes!("recorded/without-certificates.tsr");
    assert_eq!(
        answered(without_certificates, &question, &roots),
        Err(Refused::Unreadable)
    );
    let rejected = include_bytes!("recorded/rejected.tsr");
    assert_eq!(answered(rejected, &question, &roots), Err(Refused::NotGranted));
}

/// Each byte of a real answer changed, and each cut of it: nothing of it is ever another right answer.
#[test]
fn bkp_4_7_case_17b_a_recorded_answer_with_any_other_byte_or_a_cut_never_proves_something_else() {
    let question = read(QUESTION);
    let roots = vec![ISSUER.to_vec()];
    let right = answered(ANSWER, &question, &roots).expect("right");
    for place in 0..ANSWER.len() {
        let mut altered = ANSWER.to_vec();
        altered[place] ^= 0x01;
        // What is signed by nobody, such as an extra certificate, may change: what it proves may not.
        if let Ok(stamp) = answered(&altered, &question, &roots) {
            assert_eq!(stamp.instant, right.instant, "the byte {place}");
        }
        assert!(answered(&ANSWER[..place], &question, &roots).is_err(), "cut at {place}");
    }
    let longer = [ANSWER, &[0]].concat();
    assert_eq!(answered(&longer, &question, &roots), Err(Refused::Unreadable));
    assert_eq!(
        answered(&vec![0x30; LONGEST_ANSWER + 1], &question, &roots),
        Err(Refused::Unreadable)
    );
}

#[test]
fn bkp_4_7_case_17b_every_part_of_an_answer_is_checked() {
    let authority = Authority::new();
    let question = Question::draw([7; 32], &CountingRandomness::starting_at(1)).expect("a question");
    let written_question = question.written();
    let check = |change: &dyn Fn(&mut Wish)| {
        let mut wish = Wish::at(now());
        change(&mut wish);
        let answer = authority.answer(&written_question, &wish);
        answered(&answer, &question, &vec![authority.root()]).map(|stamp| stamp.instant)
    };
    assert_eq!(check(&|_| ()), Ok(now()));
    assert_eq!(check(&|wish| wish.status = 1), Ok(now()));
    assert_eq!(check(&|wish| wish.status = 2), Err(Refused::NotGranted));
    assert_eq!(check(&|wish| wish.digest = Some([8; 32])), Err(Refused::OtherDigest));
    assert_eq!(
        check(&|wish| wish.nonce = Some(Some(vec![0x41; 8]))),
        Err(Refused::OtherNonce)
    );
    assert_eq!(check(&|wish| wish.nonce = Some(None)), Err(Refused::OtherNonce));
    assert_eq!(check(&|wish| wish.has_certificates = false), Err(Refused::Unreadable));
    assert_eq!(check(&|wish| wish.is_altered = true), Err(Refused::Signature));
    assert_eq!(check(&|wish| wish.is_weak = true), Err(Refused::Weak));
    let other = Authority::new().root();
    assert_eq!(
        check(&|wish| wish.bound_to = Some(other.clone())),
        Err(Refused::Signature)
    );
    // Any instant is a proof (BKP-4.7), with a fraction or without one, while its certificate was valid then.
    let day = Duration::from_secs(86_400);
    assert_eq!(check(&|wish| wish.instant = written(now() + day)), Ok(now() + day));
    let with = |instant: &'static str| check(&|wish| wish.instant = instant.to_owned());
    assert_eq!(with("20270115080000.125Z"), Ok(now()));
    for wrong in [
        "20270115080000",
        "20270115080000.Z",
        "20271315080000Z",
        "2027011508000Z",
        "20270115080000+0100",
        "",
    ] {
        assert_eq!(with(wrong), Err(Refused::Unreadable), "{wrong}");
    }
    assert_eq!(with("19690101000000Z"), Err(Refused::Unreadable));
    assert_eq!(
        with("19710101000000Z"),
        Err(Refused::Untrusted),
        "before its certificate"
    );
}

#[test]
fn bkp_4_7_case_17b_a_certificate_for_anything_else_is_refused() {
    let question = Question::draw([7; 32], &CountingRandomness::starting_at(1)).expect("a question");
    for purposes in [
        vec![],
        vec![ExtendedKeyUsagePurpose::ServerAuth],
        vec![time_stamps(), ExtendedKeyUsagePurpose::ServerAuth],
        vec![ExtendedKeyUsagePurpose::Any],
    ] {
        let authority = Authority::with(purposes);
        let answer = authority.answer(&question.written(), &Wish::at(now()));
        assert_eq!(
            answered(&answer, &question, &vec![authority.root()]),
            Err(Refused::OtherPurpose)
        );
    }
}

#[test]
fn bkp_4_7_a_question_has_only_a_digest_and_a_nonce_and_asks_for_the_certificates() {
    let question = Question::draw([7; 32], &CountingRandomness::starting_at(0xF0)).expect("a question");
    let written = question.written();
    assert_eq!((written.len(), &written[24..56]), (69, [7; 32].as_slice()));
    assert!((0x40..0x80).contains(&written[58]), "a positive integer of eight bytes");
    assert!(written.ends_with(&[0x01, 0x01, 0xFF]));
    assert_ne!(
        question,
        Question::draw([7; 32], &CountingRandomness::starting_at(1)).expect("a question")
    );
    assert!(!format!("{question:?}").contains('7'));
}
