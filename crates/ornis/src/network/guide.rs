//! The page `/guide` of port 80 (NET-4.5): how to install the root on a device that does not trust it yet (NET-2.4). It is
//! made once for each language, before anybody asks. It has no script, no secret, no name of a person, nothing that comes
//! from another address, and no fingerprint, because it would vouch for itself: it only says where the fingerprint is.

use aws_lc_rs::digest::{SHA256, digest};
use ornis_authority::ROOT_PATH;
use ornis_catalog::{Catalog, CatalogError, Catalogs, Key, Language, Message};
use ornis_identity::encoding::base64;
use std::collections::BTreeMap;

/// The official mark, for a light page and for a dark one (EXP-7.7).
const MARK: [(&str, &str); 2] = [
    (
        "on-light",
        include_str!("../../../../spec/behavior/brand/ornis-mark.svg"),
    ),
    (
        "on-dark",
        include_str!("../../../../spec/behavior/brand/ornis-mark-dark.svg"),
    ),
];
/// What the folded steps of Windows show beside its words, as the console draws it.
const ARROW: &str = r#"<svg class="icon small" viewBox="0 0 24 24" aria-hidden="true"><path d="m9 18 6-6-6-6"/></svg>"#;

/// A step: its title, and what to do.
type Step = (Key, Option<Key>);

const ANDROID: [Step; 2] = [
    (Key::GUIDE_ANDROID_INSTALL, Some(Key::GUIDE_ANDROID_INSTALL_HOW)),
    (Key::GUIDE_COMPARE, Some(Key::GUIDE_ANDROID_COMPARE_HOW)),
];
const WINDOWS: [Step; 4] = [
    (Key::GUIDE_WINDOWS_OPEN, Some(Key::GUIDE_WINDOWS_OPEN_HOW)),
    (Key::GUIDE_WINDOWS_PLACE, Some(Key::GUIDE_WINDOWS_PLACE_HOW)),
    (Key::GUIDE_COMPARE, Some(Key::GUIDE_WINDOWS_COMPARE_HOW)),
    (Key::GUIDE_WINDOWS_ACCEPT, Some(Key::GUIDE_WINDOWS_ACCEPT_HOW)),
];

/// The page in every language.
#[derive(Clone, Debug)]
pub struct Guide {
    headers: String,
    pages: BTreeMap<Language, Vec<u8>>,
}

/// The text of `key`, where only `<b>` and `</b>` mean something in a document.
fn text(catalog: &Catalog, key: Key) -> String {
    let text = catalog.render(&Message::new(key));
    let escaped = text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    escaped.replace("&lt;b&gt;", "<b>").replace("&lt;/b&gt;", "</b>")
}

/// One step of the list.
fn step(title: &str, how: &str) -> String {
    format!(r#"<li><p class="strong">{title}</p>{how}</li>"#)
}

/// The steps of a system, from the download to the invitation.
fn list(catalog: &Catalog, steps: &[Step]) -> String {
    let say = |key| text(catalog, key);
    let paragraph = |key| format!("<p>{}</p>", say(key));
    let download = format!(
        r#"<div><a class="button primary" href="{ROOT_PATH}"><span class="words">{}</span></a></div>"#,
        say(Key::GUIDE_DOWNLOAD_BUTTON)
    );
    let mut list = step(&say(Key::GUIDE_DOWNLOAD), &download);
    for (title, how) in steps {
        list += &step(&say(*title), &how.map(paragraph).unwrap_or_default());
    }
    let last = paragraph(Key::GUIDE_INVITATION_HOW) + &paragraph(Key::GUIDE_WARNING);
    list += &step(&say(Key::GUIDE_INVITATION), &last);
    format!(r#"<ol class="numbers">{list}</ol>"#)
}

/// The page in the language of `catalog`.
fn page(catalog: &Catalog, language: Language, styles: &str) -> String {
    let (title, lead) = (text(catalog, Key::GUIDE_TITLE), text(catalog, Key::GUIDE_LEAD));
    let marks = MARK.map(|(ground, mark)| format!(r#"<span class="{ground}">{}</span>"#, mark.trim()));
    let (android, windows) = (text(catalog, Key::GUIDE_ANDROID), text(catalog, Key::GUIDE_WINDOWS));
    let (phone, computer) = (list(catalog, &ANDROID), list(catalog, &WINDOWS));
    let systems = format!(
        r#"<section class="stack-16"><h2>{android}</h2>{phone}</section><details><summary class="link">{ARROW}<span>{windows}</span></summary>{computer}</details>"#
    );
    format!(
        r#"<!doctype html><html lang="{language}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><meta name="color-scheme" content="light dark"><title>{title} · Ornis</title><style>{styles}</style></head><body><main class="still"><div class="stack-24"><p class="brand" translate="no"><span class="logo large" aria-hidden="true">{}</span>Ornis</p><div class="stack-4"><h1>{title}</h1><p class="muted">{lead}</p></div>{systems}</div></main></body></html>"#,
        marks.concat()
    )
}

impl Guide {
    /// The guide with `styles`, the stylesheet of the console.
    pub fn new(styles: &str) -> Result<Self, CatalogError> {
        let catalogs = Catalogs::read()?;
        let pages = Language::all().filter_map(|language| {
            let catalog = catalogs.of(language)?;
            Some((language, page(catalog, language, styles).into_bytes()))
        });
        let style = base64(digest(&SHA256, styles.as_bytes()).as_ref());
        Ok(Self {
            pages: pages.collect(),
            headers: format!(
                "Content-Security-Policy: default-src 'none'; style-src 'sha256-{style}'; base-uri 'none'; \
                 form-action 'none'; frame-ancestors 'none'\r\nReferrer-Policy: no-referrer\r\nVary: Accept-Language\r\n"
            ),
        })
    }

    /// The headers of its own.
    pub fn headers(&self) -> &str {
        &self.headers
    }

    /// The page in `language`.
    pub fn page(&self, language: Language) -> &[u8] {
        self.pages.get(&language).map_or(&[], Vec::as_slice)
    }
}
