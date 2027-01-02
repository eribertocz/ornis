//! What the server itself writes for a person: the small pages around a sign-in (ADM-1.9), and the text of a console whose
//! program has not arrived. They have no script: only the stylesheet and
//! the drawings of the console, when this program has its pages. Nothing of what came with the request is ever in them.

use crate::answer::Answer;
use crate::files::Files;
use ornis_catalog::{Catalog, Catalogs, ErrorKey, ErrorMessage, Key, Language, Message};
use ornis_random::TaskIdentifier;

const HTML: &str = "text/html; charset=utf-8";
const TITLE: &str = "Ornis";
/// The mark in one ink, for high contrast and for paper, which takes the color of the text and so is no file.
const INK: &str = include_str!("../../../spec/behavior/brand/ornis-mark-ink.svg");

/// Writes them in the language of the browser that asked.
pub(crate) struct Pages<'a> {
    catalog: &'a Catalog,
    files: &'a Files,
    language: Language,
}

impl<'a> Pages<'a> {
    /// Those in `language`.
    pub fn new((catalogs, files): (&'a Catalogs, &'a Files), language: Language) -> Option<Self> {
        let catalog = catalogs.of(language)?;
        Some(Self {
            catalog,
            files,
            language,
        })
    }

    fn text(&self, key: Key) -> String {
        self.catalog.render(&Message::new(key))
    }

    /// The page that goes on to `address`, one of the console, from the console's own origin (ADM-1.4): the return from the
    /// provider comes from another site, and a browser would not send the cookie of the session with it.
    pub fn going_on(&self, address: &str) -> Answer {
        let refresh = format!(r#"<meta http-equiv="refresh" content="0;url={address}">"#);
        let go_on = self.text(Key::SIGN_IN_GO_ON);
        self.page(200, &refresh, &format!(r#"<p><a href="{address}">{go_on}</a></p>"#))
    }

    /// The page of a return that was used already for a session that lasts: the way to `address`, one of the console, and to no new
    /// sign-in, which would end that session.
    pub fn used_before(&self, address: &str) -> Answer {
        let go_on = self.text(Key::SIGN_IN_GO_ON);
        let way = format!(r#"<a class="button primary" href="{address}"><span class="words">{go_on}</span></a>"#);
        self.page(400, "", &format!(r#"<div class="buttons">{way}</div>"#))
    }

    /// What the page of the console has until its program arrives, which takes its place: a short text, and the way to open it
    /// again. It waits a moment to be seen, so that nothing blinks where the program arrives at once.
    pub fn opening(&self) -> String {
        let (opening, again) = (self.text(Key::OPENING_TEXT), self.text(Key::OPENING_AGAIN));
        let brand = self.brand();
        format!(
            r#"<main class="still opening"><div class="stack-24">{brand}<p>{opening}</p><div class="buttons"><a class="button primary" href="/"><span class="words">{again}</span></a></div></div></main>"#
        )
    }

    /// The page of a sign-in that did not end well, in the request `identifier`.
    pub fn not_signed_in(&self, status: u16, identifier: TaskIdentifier) -> Answer {
        let error = self
            .catalog
            .render_error(&ErrorMessage::new(ErrorKey::SIGN_IN_FAILED, None));
        let (again, named) = (self.text(Key::SIGN_IN_AGAIN), self.text(Key::SIGN_IN_IDENTIFIER));
        // A title has no period, as in every page of the console.
        let (happened, next) = (error.happened.trim_end_matches('.'), error.next);
        let body = format!(
            r#"<h1>{happened}</h1><p>{next}</p><div class="buttons"><a class="button primary" href="/sign-in"><span class="words">{again}</span></a></div><p class="small muted">{named} {identifier}</p>"#
        );
        self.page(status, "", &body)
    }

    /// The bird beside the written name (EXP-7.7), as `Still.svelte` draws both.
    fn brand(&self) -> String {
        let drawing = |(class, name): (&str, &str)| {
            let address = self.files.drawing(name)?;
            Some(format!(r#"<img class="{class}" src="{address}" alt="">"#))
        };
        let grounds = [("on-light", "ornis-mark"), ("on-dark", "ornis-mark-dark")];
        let drawings: Option<String> = grounds.into_iter().map(drawing).collect();
        let ink = INK.trim().replacen("<svg ", r#"<svg class="ink" "#, 1);
        let logo = drawings.map(|both| format!(r#"<span class="logo large" aria-hidden="true">{both}{ink}</span>"#));
        format!(
            r#"<p class="brand" translate="no">{}{TITLE}</p>"#,
            logo.unwrap_or_default()
        )
    }

    fn page(&self, status: u16, head: &str, body: &str) -> Answer {
        let language = self.language;
        let style = |address: String| format!(r#"<link rel="stylesheet" href="{address}">"#);
        let styles: String = self.files.styles().map(style).collect();
        let icon = self.files.drawing("ornis-favicon");
        let icon = icon.map(|address| format!(r#"<link rel="icon" type="image/svg+xml" href="{address}">"#));
        let (icon, brand) = (icon.unwrap_or_default(), self.brand());
        let page = format!(
            r#"<!doctype html><html lang="{language}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><meta name="color-scheme" content="light dark">{icon}{styles}{head}<title>{TITLE}</title></head><body><main class="still"><div class="stack-24">{brand}{body}</div></main></body></html>"#
        );
        Answer::whole(status, HTML, page)
    }
}
