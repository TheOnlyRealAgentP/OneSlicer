//! The program's name comes from the one place that holds it, the icons from the folder of the app's screens.
use std::{env, fs, path::Path};
/// The icons of the app (`Icons.kt`, made from own.txt and Lucide): (name, [(f filled or l line, path)]).
fn icons() {
    let file = "../../app/ui/src/commonMain/kotlin/bench/icons/Icons.kt";
    println!("cargo:rerun-if-changed={file}");
    let text = std::fs::read_to_string(file).expect(file);
    let mut out = String::from("pub const ICONS: &[(&str, &[(char, &str)])] = &[\n");
    for l in text.lines().filter_map(|l| l.split_once(" by icon(").map(|x| x.1)) {
        let parts: Vec<&str> = l.split('"').skip(1).step_by(2).collect();
        let Some((name, paths)) = parts.split_first() else { continue };
        let paths: String = paths.iter().filter_map(|p| p.split_once(' ')).map(|(kind, d)| format!("({:?}, {d:?}), ", kind.chars().next().unwrap_or('l'))).collect();
        out += &format!("    ({name:?}, &[{paths}]),\n");
    }
    out += "];\n";
    std::fs::write(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("icons.rs"), out).unwrap();
}

/// The rules for the model sites are the engine's own (src/modelsites): which links count, where a search leads, what is said about a print.
/// The engine's source is beside this folder, or it is the one this folder lies in (../where.sh).
fn sites() {
    let web = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("..");
    let from = ["../../work/orca", "../.."].iter().map(|p| web.join(p).join("src/modelsites/src")).find(|p| p.join("take.rs").is_file()).expect("src/modelsites of the engine");
    let from = fs::canonicalize(from).unwrap();
    let mut out = String::new();
    for m in ["address", "notes", "take"] {
        let file = from.join(m).with_extension("rs");
        println!("cargo:rerun-if-changed={}", file.display());
        out += &format!("#[path = {:?}]\npub mod {m};\n", file.display().to_string());
    }
    // the guided examples and the shelf of objects (src/examples), as one module with its own parts
    let from = from.join("../../examples/src").canonicalize().expect("src/examples of the engine");
    for f in fs::read_dir(&from).unwrap() { println!("cargo:rerun-if-changed={}", f.unwrap().path().display()); }
    out += &format!("#[path = {:?}]\npub mod examples;\n", from.join("lib.rs").display().to_string());
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("sites.rs"), out).unwrap();
}

fn main() {
    icons();
    sites();
    let root = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../..");
    let name = root.join("core/src/AppName.h");
    let text = fs::read_to_string(&name).expect("AppName.h");
    let app = text.split("APP_NAME").nth(1).and_then(|t| t.split('"').nth(1)).expect("the name in AppName.h");
    println!("cargo:rustc-env=APP_NAME={app}");
    // the wiki, and the two addresses of this page
    for name in ["APP_WIKI", "APP_PAGE", "APP_PAGE_BEFORE"] {
        let address = text.lines().find_map(|l| l.strip_prefix("#define ")?.strip_prefix(name)?.strip_prefix(' ')?.split('"').nth(1)).unwrap_or_else(|| panic!("{name} in AppName.h"));
        println!("cargo:rustc-env={name}={address}");
    }
    println!("cargo:rerun-if-changed={}", name.display());
}
