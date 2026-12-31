//! A request as it came, before anything of it is believed.

use std::fmt;
use std::net::IpAddr;

/// The most bytes that a body may have.
pub const LONGEST_BODY: usize = 64 * 1024;

/// The name of the console, as its browser knows it (NET-4.1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Site {
    /// `Host` of every request: the name with its port.
    pub host: String,
    /// `Origin` of every change.
    pub origin: String,
}

impl Site {
    /// The console `name` on `port`, over HTTPS.
    pub fn new(name: &str, port: u16) -> Self {
        // A browser leaves out the port of the scheme.
        let host = if port == 443 {
            name.to_owned()
        } else {
            format!("{name}:{port}")
        };
        Self {
            origin: format!("https://{host}"),
            host,
        }
    }
}

/// One request.
#[derive(Clone, Default)]
pub struct Asked {
    /// The method.
    pub method: String,
    /// The path, as it was written.
    pub path: String,
    /// What comes after `?`, as it was written.
    pub query: String,
    /// The headers, in lower case, in their order.
    pub headers: Vec<(String, String)>,
    /// The body.
    pub body: Vec<u8>,
    /// The device that sent it.
    pub from: Option<IpAddr>,
}

impl fmt::Debug for Asked {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The query of a return has a code, and the headers a cookie (PRI-6).
        write!(formatter, "Asked({} {})", self.method, self.path)
    }
}

impl Asked {
    /// The value of the header `name`; `None` when it is absent, and when it came twice: nobody knows then which one counts.
    pub fn header(&self, name: &str) -> Option<&str> {
        let mut values = self.headers.iter().filter(|(known, _)| known == name);
        let value = values.next().map(|(_, value)| value.as_str());
        value.filter(|_| values.next().is_none())
    }

    /// Whether it came to the console and not to another name, as a name of somebody else that leads to this computer.
    pub(crate) fn is_to(&self, site: &Site) -> bool {
        self.header("host") == Some(site.host.as_str())
    }

    /// Whether the browser says that another page asked for it (Fetch Metadata). A browser that says nothing is believed: the
    /// `Origin` of a change is asked of every one.
    pub(crate) fn is_from_another_page(&self) -> bool {
        let from = self.headers.iter().filter(|(name, _)| name == "sec-fetch-site");
        from.into_iter()
            .any(|(_, from)| !matches!(from.as_str(), "same-origin" | "none"))
    }

    /// Whether it is a change that a page of the console asked for (ADM-1.4).
    pub(crate) fn is_of(&self, site: &Site) -> bool {
        self.header("origin") == Some(site.origin.as_str()) && !self.is_from_another_page()
    }

    /// Whether the browser opens it as a page of its own (Fetch Metadata), or says nothing of it.
    pub(crate) fn is_opened(&self) -> bool {
        let into = self.headers.iter().filter(|(name, _)| name == "sec-fetch-dest");
        into.into_iter().all(|(_, into)| into == "document")
    }

    /// Whether the page asked by itself, and not the person.
    pub(crate) fn is_background(&self) -> bool {
        self.header("ornis-background") == Some("1")
    }

    /// The value of the cookie `name`; `None` when it came twice, as when another name of the domain put one more.
    pub(crate) fn cookie(&self, name: &str) -> Option<&str> {
        let cookies = self.headers.iter().filter(|(known, _)| known == "cookie");
        let cookies = cookies.flat_map(|(_, value)| value.split(';'));
        let mut values = cookies.filter_map(|pair| pair.trim().split_once('=').filter(|(known, _)| *known == name));
        let value = values.next().map(|(_, value)| value);
        value.filter(|_| values.next().is_none())
    }

    /// The value `name` of the query, decoded; `None` when it is absent, came twice or is not text.
    pub(crate) fn query(&self, name: &str) -> Option<String> {
        let mut values = self.query.split('&').filter_map(|pair| {
            let (known, value) = pair.split_once('=').unwrap_or((pair, ""));
            (known == name).then_some(value)
        });
        let value = values.next().filter(|_| values.next().is_none())?;
        decoded(value)
    }
}

/// `text` without its percent signs, where `+` is a space.
fn decoded(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let [first, following @ ..] = rest {
        rest = following;
        bytes.push(match first {
            b'+' => b' ',
            b'%' => {
                let (digits, after) = following.split_at_checked(2)?;
                rest = after;
                let digit = |byte: u8| char::from(byte).to_digit(16);
                u8::try_from(digit(digits[0])? * 16 + digit(digits[1])?).ok()?
            }
            byte => *byte,
        });
    }
    String::from_utf8(bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::Asked;

    fn with(headers: &[(&str, &str)], query: &str) -> Asked {
        let headers = headers
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()));
        Asked {
            headers: headers.collect(),
            query: query.to_owned(),
            ..Asked::default()
        }
    }

    #[test]
    fn adm_1_4_what_comes_twice_counts_for_nothing() {
        let asked = with(
            &[("host", "a"), ("host", "b"), ("cookie", "x=1; y=2"), ("cookie", "x=3")],
            "a=1&a=2&b=%C3%B1+%2B",
        );
        assert_eq!(
            (asked.header("host"), asked.cookie("x"), asked.cookie("y")),
            (None, None, Some("2"))
        );
        assert_eq!((asked.query("a"), asked.query("b")), (None, Some("ñ +".to_owned())));
        assert_eq!(with(&[], "a=%F1&b=%2&c").query("a"), None);
        assert_eq!(with(&[], "a=%F1&b=%2&c").query("b"), None);
        assert_eq!(with(&[], "a=%F1&b=%2&c").query("c"), Some(String::new()));
    }

    #[test]
    fn adm_1_4_a_request_of_another_page_is_known_by_what_its_browser_says() {
        for (from, is_other) in [
            ("same-origin", false),
            ("none", false),
            ("same-site", true),
            ("cross-site", true),
            ("", true),
        ] {
            assert_eq!(
                with(&[("sec-fetch-site", from)], "").is_from_another_page(),
                is_other,
                "{from}"
            );
        }
        assert!(!with(&[], "").is_from_another_page());
        assert!(with(&[("sec-fetch-site", "none"), ("sec-fetch-site", "same-site")], "").is_from_another_page());
    }
}
