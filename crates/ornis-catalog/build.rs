//! Lists the languages of `catalog/`: each file named with the two letters of a language is one,
//! so that a new language is a new file and no change of code (ENG-1.9).

use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::{env, error::Error, fs};

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed=catalog");
    let folder = Path::new(&env::var("CARGO_MANIFEST_DIR")?).join("catalog");
    let mut languages: Vec<(String, PathBuf)> = Vec::new();
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        let code = path.file_stem().and_then(|stem| stem.to_str()).unwrap_or_default();
        if code.len() == 2 && path.extension().is_some_and(|extension| extension == "toml") {
            languages.push((code.to_owned(), path));
        }
    }
    languages.sort();
    let mut code = String::from("&[\n");
    for (language, path) in languages {
        writeln!(code, "    ({language:?}, include_str!({path:?})),")?;
    }
    code.push_str("]\n");
    fs::write(Path::new(&env::var("OUT_DIR")?).join("languages.rs"), code)?;
    Ok(())
}
