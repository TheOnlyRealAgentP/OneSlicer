//! The table of filament units is the program's own (src/printers/src/units.rs of the engine). It needs nothing else, so it is compiled in here, too.
use std::{env, fs, path::Path};

fn main() {
    let app = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../..");
    // the engine stands beside the app in the working folders, and around it in the public repository
    let found = ["../work/orca", ".."].map(|p| app.join(p).join("src/printers/src/units.rs")).into_iter().find(|p| p.exists());
    let file = found.expect("the engine's source is not there: src/printers/src/units.rs");
    println!("cargo:rerun-if-changed={}", file.display());
    // a file that is taken in cannot begin with words about itself
    let text: String = fs::read_to_string(&file).unwrap().lines().filter(|l| !l.starts_with("//!")).map(|l| format!("{l}\n")).collect();
    let text = text.split("#[cfg(test)]").next().unwrap().to_string();
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("units.rs"), text).unwrap();
}
