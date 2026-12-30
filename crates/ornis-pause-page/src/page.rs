//! The page: one document without a script, a cookie nor anything that comes from another address (NET-4.4).

use crate::request::Asked;
use crate::settings::{Settings, Shown};
use aws_lc_rs::digest::{SHA256, digest};
use ornis_catalog::{Catalog, CatalogError, Catalogs, Key, Language, Message};

/// The style, from the design tokens.
const STYLE: &str = include_str!(concat!(env!("OUT_DIR"), "/page.css"));
/// The official mark, for a light page and for a dark one (EXP-7.7).
const MARK: [(&str, &str); 2] = [
    ("light", include_str!("../../../spec/behavior/brand/ornis-mark.svg")),
    ("dark", include_str!("../../../spec/behavior/brand/ornis-mark-dark.svg")),
];
/// The port of the console (NET-4.2).
const CONSOLE_PORT: u16 = 7443;

/// The answers to every request, made once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    whole: Vec<u8>,
    head: usize,
}

/// `text` where nothing of it means anything in a document.
fn escaped(text: &str) -> String {
    let mut written = String::with_capacity(text.len());
    for letter in text.chars() {
        match letter {
            '&' => written.push_str("&amp;"),
            '<' => written.push_str("&lt;"),
            '>' => written.push_str("&gt;"),
            '"' => written.push_str("&quot;"),
            other => written.push(other),
        }
    }
    written
}

/// `bytes` in base 64, as a security policy names a digest.
fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::new();
    for part in bytes.chunks(3) {
        let bits = (0..3).fold(0_usize, |bits, place| {
            bits << 8 | part.get(place).copied().map_or(0, usize::from)
        });
        for place in 0..4 {
            let letter = LETTERS
                .get(bits >> (18 - 6 * place) & 63)
                .filter(|_| place <= part.len());
            text.push(letter.map_or('=', |letter| char::from(*letter)));
        }
    }
    text
}

/// The title of the page in the language of `catalog`.
fn title(catalog: &Catalog, shown: &Shown) -> String {
    let message = match shown {
        Shown::Paused => Message::new(Key::PAGE_PAUSED_TITLE),
        Shown::Maintenance { until, .. } => Message::new(Key::PAGE_MAINTENANCE_TITLE).with("time", until),
    };
    escaped(&catalog.render(&message))
}

/// What the page says in one language.
fn section(catalog: &Catalog, language: Language, settings: &Settings, level: u8) -> String {
    let text = |message: &Message| escaped(&catalog.render(message));
    let (zone, next, console) = match &settings.shown {
        Shown::Paused => (String::new(), Key::PAGE_PAUSED_NEXT, Key::PAGE_PAUSED_CONSOLE),
        Shown::Maintenance { zone, .. } => {
            let zone = text(&Message::new(Key::PAGE_MAINTENANCE_ZONE).with("zone", zone));
            let zone = format!("<p class=\"small\">{zone}</p>");
            (zone, Key::PAGE_MAINTENANCE_NEXT, Key::PAGE_MAINTENANCE_CONSOLE)
        }
    };
    let title = title(catalog, &settings.shown);
    let (next, console) = (text(&Message::new(next)), text(&Message::new(console)));
    let manage = text(&Message::new(Key::PAGE_PAUSED_MANAGE));
    let address = escaped(&settings.console);
    format!(
        "<section lang=\"{language}\"><h{level}>{title}</h{level}>{zone}<p>{next}</p><p class=\"small\">{manage} \
         <a href=\"https://{address}:{CONSOLE_PORT}/\">{console}</a></p></section>"
    )
}

/// The document of `settings`: every language, that of the installation first, because nothing of a request says which one
/// a person reads.
fn document(settings: &Settings) -> Result<String, CatalogError> {
    let catalogs = Catalogs::read()?;
    let others = Language::all().filter(|language| *language != settings.language);
    let mut sections = String::new();
    for (position, language) in std::iter::once(settings.language).chain(others).enumerate() {
        if let Some(catalog) = catalogs.of(language) {
            sections += &section(catalog, language, settings, if position == 0 { 1 } else { 2 });
        }
    }
    let title = catalogs
        .of(settings.language)
        .map(|catalog| title(catalog, &settings.shown));
    let marks = MARK.map(|(theme, mark)| format!("<div class=\"{theme}\">{}</div>", mark.trim()));
    Ok(format!(
        "<!doctype html><html lang=\"{}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" \
         content=\"width=device-width,initial-scale=1\"><title>{}</title><style>{STYLE}</style></head>\
         <body><main>{}{sections}</main></body></html>",
        settings.language,
        title.unwrap_or_default(),
        marks.concat(),
    ))
}

impl Page {
    /// The page of `settings`.
    pub fn new(settings: &Settings) -> Result<Self, CatalogError> {
        let document = document(settings)?;
        let style = base64(digest(&SHA256, STYLE.as_bytes()).as_ref());
        // A browser that comes back later asks again, and finds Ceyx.
        let head = format!(
            "HTTP/1.1 503 Service Unavailable\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
             Cache-Control: no-store\r\nConnection: close\r\n\
             Content-Security-Policy: default-src 'none'; style-src 'sha256-{style}'; base-uri 'none'; \
             form-action 'none'; frame-ancestors 'none'\r\n\
             Cross-Origin-Opener-Policy: same-origin\r\nCross-Origin-Resource-Policy: same-origin\r\n\
             Referrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\n\r\n",
            document.len()
        );
        Ok(Self {
            head: head.len(),
            whole: (head + &document).into_bytes(),
        })
    }
}

/// The bytes that answer `asked`.
pub fn answer(page: &Page, asked: Asked) -> &[u8] {
    match asked {
        Asked::Page => &page.whole,
        Asked::Head => page.whole.get(..page.head).unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn net_4_4_the_digest_of_the_style_is_written_as_a_policy_reads_it() {
        for (bytes, text) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
        ] {
            assert_eq!(base64(bytes.as_bytes()), text);
        }
        assert_eq!(base64(&[0xff, 0xef, 0xbe]), "/+++");
    }
}
