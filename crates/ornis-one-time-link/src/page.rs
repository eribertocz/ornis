//! What the page of a link answers and accepts (IDP-8.1, IDP-8.5, IDP-8.6).

use crate::links::LinkError;
use serde::Deserialize;
use zeroize::Zeroizing;

/// The headers of the page of a link and of every answer about one: the address goes to nobody, and nothing
/// of it is kept.
pub const HEADERS: [(&str, &str); 2] = [("referrer-policy", "no-referrer"), ("cache-control", "no-store")];

/// The most bytes of the request that uses a link.
const LONGEST: usize = 256;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Posted {
    link: String,
}

/// The link of the request that the button of the page sends: `{"link":"<fragment>"}` in the body of a `POST`,
/// and never in the address. Looking at the page sends nothing, so it uses nothing (IDP-8.6).
pub fn posted(method: &str, query: Option<&str>, body: &[u8]) -> Result<Zeroizing<String>, LinkError> {
    if method != "POST" || query.is_some() || body.len() > LONGEST {
        return Err(LinkError::Misplaced);
    }
    let posted: Posted = serde_json::from_slice(body).map_err(|_| LinkError::Misplaced)?;
    Ok(Zeroizing::new(posted.link))
}
