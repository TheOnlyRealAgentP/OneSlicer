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

fn main() {
    icons();
    let root = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../..");
    let name = root.join("core/src/AppName.h");
    let text = fs::read_to_string(&name).expect("AppName.h");
    let app = text.split("APP_NAME").nth(1).and_then(|t| t.split('"').nth(1)).expect("the name in AppName.h");
    println!("cargo:rustc-env=APP_NAME={app}");
    println!("cargo:rerun-if-changed={}", name.display());
}
