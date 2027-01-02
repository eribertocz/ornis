//! The language of a person (ADM-1.11): a choice of its browser, that a cookie of its own keeps for a year.

use crate::asked::Asked;
use crate::console::Console;
use crate::entering::cookie;
use crate::problem::Refusal;
use crate::program::{Call, Program};
use ornis_catalog::Language;
use serde_json::Value;

/// The cookie, with the code of the language and nothing else.
const CHOICE: &str = "__Host-ornis-language";
/// How long it lasts [Default].
const A_YEAR: u64 = 365 * 24 * 60 * 60;

impl<P: Program> Console<P> {
    /// The language of who asks: the one that its browser keeps, or that of the installation. Any other value of the cookie is
    /// ignored.
    pub(crate) fn language_of(&self, asked: &Asked) -> Result<Language, Refusal> {
        if let Some(chosen) = asked.cookie(CHOICE).and_then(Language::of_code) {
            return Ok(chosen);
        }
        Ok(self.program()?.language())
    }
}

/// The language in which whoever sent `asked` reads before anybody knows its session: the one that its browser keeps, or the one
/// that it asks for.
pub(crate) fn read_in(asked: &Asked) -> Language {
    let kept = asked.cookie(CHOICE).and_then(Language::of_code);
    kept.unwrap_or_else(|| Language::of_browser(asked.header("accept-language").unwrap_or_default()))
}

/// The cookie of the language that `call`, of `setLanguage`, chooses.
pub(crate) fn chosen_by(call: &Call) -> Result<String, Refusal> {
    let body = call.body.as_ref().and_then(Value::as_object);
    let body = body.filter(|body| body.len() == 1).ok_or(Refusal::malformed())?;
    let language = body.get("language").and_then(Value::as_str);
    let language = language.and_then(Language::of_code).ok_or(Refusal::malformed())?;
    Ok(cookie(CHOICE, language.code(), "Strict", Some(A_YEAR)))
}
