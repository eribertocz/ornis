//! What the icon does on every desktop (PRC-3.1), against the desktop and the computer in memory.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_catalog::{Catalog, Catalogs, Key, Language, Message};
use ornis_tray::{Entry, Event, IconError, SimulatedComputer, SimulatedDesktop, State, follow, is_console, open};
use std::cell::RefCell;

fn catalog(code: &str) -> Catalog {
    let language = Language::of_code(code).expect("a language");
    Catalogs::read()
        .expect("catalogs")
        .of(language)
        .expect("a catalog")
        .clone()
}

fn computer(states: &[Option<State>]) -> SimulatedComputer {
    SimulatedComputer {
        states: RefCell::new(states.iter().copied().collect()),
        console: Some("tejidos-admin.local".to_owned()),
        ..SimulatedComputer::default()
    }
}

/// The words of the icon and of the entries that can be chosen, one time for each time that it changed.
fn shown(desktop: &SimulatedDesktop) -> Vec<(String, Vec<String>)> {
    let shown = desktop.shown.iter().map(|shown| {
        let open = shown.entries.iter().filter(|(_, is_open)| *is_open);
        (shown.title.clone(), open.map(|(label, _)| label.clone()).collect())
    });
    shown.collect()
}

#[test]
fn prc_3_1_the_icon_says_the_state_and_offers_to_pause_or_to_resume() {
    let states = [None, Some(State::NotPaused), Some(State::Paused), Some(State::Paused)];
    let row = |title: &str, open: &[&str]| (title.to_owned(), open.iter().map(|label| (*label).to_owned()).collect());
    for code in ["en", "es"] {
        let text = |key| catalog(code).render(&Message::new(key));
        let [paused, pause, resume] = [Key::HOME_PAUSED, Key::ICON_PAUSE, Key::ICON_RESUME].map(text);
        let mut desktop = SimulatedDesktop::new([Event::Nothing; 4]);
        assert_eq!(
            follow(&mut desktop, &computer(&states), &catalog(code)),
            IconError::Over
        );
        // Nobody knows the state: the console does. It is shown again only when it changes.
        let expected = [
            row("Ornis", &[&pause, &resume]),
            row("Ornis", &[&pause]),
            row(&paused, &[&resume]),
        ];
        assert_eq!(shown(&desktop), expected);
    }
}

#[test]
fn prc_3_1_cases_5_and_22_3_without_a_sign_in_the_icon_only_opens_the_page_of_the_console() {
    for (state, entry) in [(State::NotPaused, Entry::Pause), (State::Paused, Entry::Resume)] {
        let computer = computer(&[Some(state)]);
        let mut desktop = SimulatedDesktop::new([Event::Chosen(entry), Event::Nothing]);
        follow(&mut desktop, &computer, &catalog("en"));
        assert_eq!(*computer.opened.borrow(), ["https://tejidos-admin.local:7443/pause"]);
        // Nothing changed: what it shows is still the state of before.
        assert_eq!(desktop.shown.len(), 1);
    }
    let computer = computer(&[Some(State::NotPaused)]);
    let mut desktop = SimulatedDesktop::new([Event::Chosen(Entry::Resume)]);
    follow(&mut desktop, &computer, &catalog("en"));
    assert!(computer.opened.borrow().is_empty(), "there is nothing to resume");
}

#[test]
fn prc_3_1_where_the_desktop_shows_no_icon_the_launcher_does_the_same() {
    let computer = computer(&[Some(State::Paused)]);
    let mut desktop = SimulatedDesktop::new([Event::ShowsIcons(false), Event::Nothing, Event::ShowsIcons(true)]);
    follow(&mut desktop, &computer, &catalog("en"));
    // Shown again once the desktop shows icons.
    assert_eq!(desktop.shown.len(), 2);
    assert!(open(&computer));
    assert_eq!(*computer.opened.borrow(), ["https://tejidos-admin.local:7443/pause"]);
}

#[test]
fn prc_3_1_case_22_3_the_browser_is_given_nothing_but_the_address_of_the_console() {
    for host in [
        "",
        "a b",
        "-x",
        "a.local/x",
        "a@b",
        "a:1",
        "a.local\n",
        "..",
        "file:///etc/passwd",
        "ñ.local",
        "tejidos.local",
        "-admin.local",
        "TEJIDOS-admin.local",
        "admin.local",
        "admin.example",
        "www.example.com",
        "admin.example..com",
        "admin.example-.com",
    ] {
        assert!(!is_console(host), "{host}");
        let computer = SimulatedComputer {
            console: Some(host.to_owned()),
            ..SimulatedComputer::default()
        };
        assert!(!open(&computer) && computer.opened.borrow().is_empty());
    }
    assert!(is_console("admin.ornis.example.com") && !open(&SimulatedComputer::default()));
}

#[test]
fn eng_1_9_the_launcher_has_the_words_of_the_catalog() {
    let entry = include_str!("../desktop/ornis-pause.desktop");
    for language in Language::all() {
        let words = catalog(language.code()).render(&Message::new(Key::ICON_LAUNCHER));
        let name = match language.code() {
            "en" => format!("Name={words}"),
            code => format!("Name[{code}]={words}"),
        };
        assert!(entry.lines().any(|line| line == name), "{name}");
    }
}
