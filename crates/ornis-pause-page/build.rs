//! Writes the style of the page from the design tokens of the console, so that no value of it is a literal (ENG-1.12).

use serde_json::Value;
use std::error::Error;
use std::fmt::Write;
use std::path::Path;
use std::{env, fs};

/// The tokens, which the console has too.
const TOKENS: &str = "../../console/tokens/ceyx.design_tokens.json";
/// The style, where `{name}` is a variable of [`COLORS`] or a token of [`PLAIN`].
const STYLE: &str = "src/page.css";
/// The colors, which change with the theme.
const COLORS: [&str; 5] = ["action", "focus", "surface", "text", "text-dimmed"];
/// The themes, each with the question that chooses it.
const THEMES: [(&str, &str); 4] = [
    ("light", ""),
    ("dark", "(prefers-color-scheme:dark)"),
    ("high-contrast-light", "(prefers-contrast:more)"),
    (
        "high-contrast-dark",
        "(prefers-contrast:more) and (prefers-color-scheme:dark)",
    ),
];
/// The lengths, by their place in the document.
const PLAIN: [&str; 7] = [
    "/space/2",
    "/space/8",
    "/space/16",
    "/space/24",
    "/space/48",
    "/stroke/focus",
    "/stroke/focus-offset",
];
/// The sizes of the letters.
const FONTS: [&str; 3] = ["title", "text", "table-value"];

/// The value of the token at `pointer`.
fn token<'tokens>(tokens: &'tokens Value, pointer: &str) -> Result<&'tokens Value, String> {
    tokens
        .pointer(&format!("{pointer}/$value"))
        .ok_or_else(|| format!("no token {pointer}"))
}

/// A length as CSS writes it.
fn length(value: &Value) -> Result<String, String> {
    let parts = value["value"].as_f64().zip(value["unit"].as_str());
    parts
        .map(|(number, unit)| format!("{number}{unit}"))
        .ok_or_else(|| format!("not a length: {value}"))
}

/// The colors of `theme`, as variables.
fn colors(tokens: &Value, theme: &str) -> Result<String, Box<dyn Error>> {
    let mut variables = String::new();
    for color in COLORS {
        let value = token(tokens, &format!("/{theme}/color/{color}"))?;
        let value = value["hex"].as_str().ok_or("a color without its digits")?;
        write!(variables, "--{color}:{value};")?;
    }
    Ok(variables)
}

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed={TOKENS}");
    println!("cargo::rerun-if-changed={STYLE}");
    let folder = env::var("CARGO_MANIFEST_DIR")?;
    let read = |file: &str| fs::read_to_string(Path::new(&folder).join(file));
    let tokens: Value = serde_json::from_str(&read(TOKENS)?)?;
    let mut style = String::new();
    for (theme, question) in THEMES {
        let variables = format!(":root{{{}}}", colors(&tokens, theme)?);
        if question.is_empty() {
            style += &variables;
        } else {
            write!(style, "@media {question}{{{variables}}}")?;
        }
    }
    let mut rules = read(STYLE)?;
    for pointer in PLAIN {
        let value = length(token(&tokens, pointer)?)?;
        rules = rules.replace(&format!("{{{pointer}}}"), &value);
    }
    for font in FONTS {
        let value = token(&tokens, &format!("/font/size/{font}"))?;
        let size = length(&value["fontSize"])?;
        let short = format!(
            "{} {size}/{} system-ui,sans-serif",
            value["fontWeight"], value["lineHeight"]
        );
        rules = rules.replace(&format!("{{font/{font}}}"), &short);
    }
    if let Some(left) = rules.find("{/").or_else(|| rules.find("{font/")) {
        return Err(format!("a token that nothing gives, at byte {left} of {STYLE}").into());
    }
    style.extend(rules.lines().map(str::trim));
    fs::write(Path::new(&env::var("OUT_DIR")?).join("page.css"), style)?;
    Ok(())
}
