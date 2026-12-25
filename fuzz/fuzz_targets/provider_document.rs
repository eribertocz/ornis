//! What a server at the address that a person wrote answers (IDP-2): the document of OpenID Connect Discovery and
//! its keys, on any bytes. They never panic, and what is accepted has the issuer of the address and only `https`
//! addresses.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_configuration::HttpsAddress;
use ornis_identity::exchange::{Answer, AnyProvider, NoAnswer, Request};
use ornis_identity::{Document, Keys, recognize, test_client};
use std::net::{IpAddr, Ipv4Addr};

const ISSUER: &str = "https://login.example.com";

/// A server that answers `document`, then `keys`, and `document` again as the header of a redirect.
struct Hostile<'a> {
    document: &'a [u8],
    keys: &'a [u8],
}

impl AnyProvider for Hostile<'_> {
    fn exchange(
        &self,
        address: &HttpsAddress,
        condition: &(dyn Fn(IpAddr) -> bool + Sync),
        request: &Request,
    ) -> Result<Answer, NoAnswer> {
        assert!(condition(IpAddr::V4(Ipv4Addr::new(203, 0, 113, 1))));
        assert!(request.target.starts_with('/') && !request.target.contains(['\r', '\n', ' ']));
        let is_first = address.host.to_string() == "login.example.com" && request.target.contains("/.well-known/");
        Ok(Answer {
            status: if request.target.contains("prompt=none") {
                302
            } else {
                200
            },
            headers: vec![(
                "location".to_owned(),
                String::from_utf8_lossy(self.document).into_owned(),
            )],
            body: if is_first { self.document } else { self.keys }.to_vec(),
        })
    }
}

/// Whether a browser goes to `address` over TLS: a scheme is the same in capitals (RFC 3986, 3.1).
fn is_https(address: &str) -> bool {
    let scheme = address.get(..8);
    scheme.is_some_and(|scheme| scheme.eq_ignore_ascii_case("https://"))
}

fuzz_target!(|data: &[u8]| {
    let split = data.iter().position(|byte| *byte == 0).unwrap_or(data.len());
    let (document, keys) = data.split_at(split);
    let server = Hostile {
        document,
        keys: keys.get(1..).unwrap_or_default(),
    };
    let _document = Document::read(document);
    let _keys = Keys::read(document);
    if let Ok(found) = recognize(&server, ISSUER) {
        assert_eq!(found.issuer.trim_end_matches('/'), ISSUER);
        assert!(is_https(&found.authorization));
        assert!(found.sign_out.as_deref().is_none_or(is_https));
        let allowed = |_: IpAddr| true;
        let _known = test_client(&server, &found, ("a", None), "https://a.example/b", &allowed);
    }
});
