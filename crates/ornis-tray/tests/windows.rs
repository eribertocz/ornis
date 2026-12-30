//! The icon of Windows in the session of the test (PRC-3.1). One without a notification area, such as that of a service, shows no
//! icon: there the launcher does the same.
#![cfg(windows)]
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_catalog::{Catalogs, Language};
use ornis_tray::{Computer, Desktop, IconError, Shown, State, WindowsComputer, WindowsDesktop};
use std::time::{Duration, Instant};

#[test]
fn prc_3_1_and_arc_2_2_one_icon_in_a_session_which_waits_without_being_asked() {
    let catalogs = Catalogs::read().expect("catalogs");
    let catalog = catalogs
        .of(Language::of_code("es").expect("a language"))
        .expect("a catalog");
    let mut desktop = WindowsDesktop::connect().expect("the first");
    assert!(matches!(WindowsDesktop::connect(), Err(IconError::Over)));
    for state in [Some(State::Paused), Some(State::NotPaused), None] {
        let showed = desktop.show(&Shown::of(state, catalog));
        assert!(matches!(showed, Ok(()) | Err(IconError::NoIcons)), "{showed:?}");
        let (began, longest) = (Instant::now(), Duration::from_millis(200));
        assert_eq!(desktop.chosen(longest), Ok(None));
        assert!(began.elapsed() >= longest);
    }
    drop(desktop);
    assert!(WindowsDesktop::connect().is_ok(), "the one before ended");
}

#[test]
fn prc_3_1_a_computer_without_an_installation_says_nothing_of_a_pause() {
    assert_eq!((WindowsComputer.state(), WindowsComputer.console()), (None, None));
}
