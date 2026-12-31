//! The two small pages that the server itself writes, around a sign-in. They have no script and no style: the policy of every
//! answer is the same, and nothing of what came with the request is ever in them.

use crate::answer::Answer;

const HTML: &str = "text/html; charset=utf-8";
const TITLE: &str = "Ornis";

/// The page that goes on to `address`, one of the console, from the console's own origin (ADM-1.4): the return from the provider
/// comes from another site, and a browser would not send the cookie of the session with it.
pub(crate) fn going_on(address: &str) -> Answer {
    let refresh = format!(r#"<meta http-equiv="refresh" content="0;url={address}">"#);
    let body = format!(r#"<p><a href="{address}">{TITLE}</a></p>"#);
    Answer::whole(200, HTML, page(&refresh, &body))
}

/// The page of a sign-in that did not end well.
pub(crate) fn not_signed_in(status: u16) -> Answer {
    Answer::whole(
        status,
        HTML,
        page("", &format!(r#"<h1>{TITLE}</h1><p><a href="/sign-in">{TITLE}</a></p>"#)),
    )
}

fn page(head: &str, body: &str) -> String {
    format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><meta name="color-scheme" content="light dark">{head}<title>{TITLE}</title></head><body><main>{body}</main></body></html>"#
    )
}
