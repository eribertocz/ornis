//! Draws the icon in real pixels, from the official drawing (EXP-7.7), in the sizes that a desktop asks for.
//!
//! The ground beside a clock has a color that nobody tells, so the drawing is `ornis-icon`, which brings its own.

#[path = "build/drawing.rs"]
mod drawing;
#[path = "build/outline.rs"]
mod outline;

use std::error::Error;
use std::path::Path;
use std::{env, fs};

/// The official drawing.
const DRAWING: &str = "../../spec/behavior/brand/ornis-icon.svg";
/// The sides of the images, in pixels.
const SIDES: [usize; 5] = [16, 22, 32, 48, 64];

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed={DRAWING}");
    println!("cargo::rerun-if-changed=build");
    let source = Path::new(&env::var("CARGO_MANIFEST_DIR")?).join(DRAWING);
    let shapes = drawing::shapes(&fs::read_to_string(source)?)?;
    let folder = env::var("OUT_DIR")?;
    let mut images = String::from("&[\n");
    for side in SIDES {
        let file = Path::new(&folder).join(format!("icon-{side}.rgba"));
        fs::write(&file, drawing::pixels(&shapes, side))?;
        images += &format!("    Image {{ side: {side}, rgba: include_bytes!({file:?}) }},\n");
    }
    fs::write(Path::new(&folder).join("images.rs"), images + "]\n")?;
    Ok(())
}
