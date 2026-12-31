//! The two small pages that the server itself writes, around a sign-in (ADM-1.9). They have no script and no style: the policy of
//! every answer is the same, and nothing of what came with the request is ever in them.

use crate::answer::Answer;
use ornis_catalog::{Catalog, Catalogs, ErrorKey, ErrorMessage, Key, Language, Message};
use ornis_random::TaskIdentifier;

const HTML: &str = "text/html; charset=utf-8";
const TITLE: &str = "Ornis";

/// Writes them in the language of the browser that asked.
pub(crate) struct Pages<'a> {
    catalog: &'a Catalog,
    language: Language,
}

impl<'a> Pages<'a> {
    /// Those for a browser whose header `Accept-Language` is `accept`.
    pub fn new(catalogs: &'a Catalogs, accept: Option<&str>) -> Option<Self> {
        let language = Language::of_browser(accept.unwrap_or_default());
        let catalog = catalogs.of(language)?;
        Some(Self { catalog, language })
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

    /// The page of a sign-in that did not end well, in the request `identifier`.
    pub fn not_signed_in(&self, status: u16, identifier: TaskIdentifier) -> Answer {
        let error = self
            .catalog
            .render_error(&ErrorMessage::new(ErrorKey::SIGN_IN_FAILED, None));
        let (again, named) = (self.text(Key::SIGN_IN_AGAIN), self.text(Key::SIGN_IN_IDENTIFIER));
        let (happened, next) = (error.happened, error.next);
        let body = format!(
            r#"<h1>{happened}</h1><p>{next}</p><p><a href="/sign-in">{again}</a></p><p><small>{named} {identifier}</small></p>"#
        );
        self.page(status, "", &body)
    }

    fn page(&self, status: u16, head: &str, body: &str) -> Answer {
        let language = self.language;
        let page = format!(
            r#"<!doctype html><html lang="{language}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><meta name="color-scheme" content="light dark">{head}<title>{TITLE}</title></head><body><main>{body}</main></body></html>"#
        );
        Answer::whole(status, HTML, page)
    }
}
