//! The program's name comes from the one place that holds it, the icons from the folder of the app's screens.
use std::{env, fs, path::Path};
fn main() {
    let root = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../..");
    let name = root.join("core/src/AppName.h");
    let text = fs::read_to_string(&name).expect("AppName.h");
    let app = text.split("APP_NAME").nth(1).and_then(|t| t.split('"').nth(1)).expect("the name in AppName.h");
    println!("cargo:rustc-env=APP_NAME={app}");
    println!("cargo:rerun-if-changed={}", name.display());
}
