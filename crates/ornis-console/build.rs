//! Puts the built console in the program. `ORNIS_CONSOLE_FILES` names the folder that `npm run build` made (`console/dist`);
//! without it the program has no page, and says so to whoever opens one: the tests give it the files of the disk.

use std::fmt::Write;
use std::path::{Path, PathBuf};

fn files(folder: &Path, found: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            files(&path, found)?;
        } else {
            found.push(path);
        }
    }
    Ok(())
}

fn main() -> std::io::Result<()> {
    println!("cargo::rerun-if-env-changed=ORNIS_CONSOLE_FILES");
    let mut found = Vec::new();
    let mut text = String::from("&[");
    if let Some(folder) = std::env::var_os("ORNIS_CONSOLE_FILES").map(PathBuf::from) {
        println!("cargo::rerun-if-changed={}", folder.display());
        files(&folder, &mut found)?;
        // The same files in whatever order the disk gives them (ENG-1.7).
        found.sort();
        for path in &found {
            let name = path.strip_prefix(&folder).map_err(std::io::Error::other)?;
            let name = name.to_string_lossy().replace('\\', "/");
            write!(text, "({name:?}, include_bytes!({:?})),", path.display().to_string())
                .map_err(std::io::Error::other)?;
        }
    }
    text.push(']');
    let output = std::env::var_os("OUT_DIR").map(PathBuf::from).unwrap_or_default();
    std::fs::write(output.join("files.rs"), text)
}
