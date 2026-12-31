//! Draws one pretend 3D view into a file. usage: scene SPEC.json OUT.png
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [spec, out] = &a[..] else {
        eprintln!("usage: scene SPEC.json OUT.png");
        std::process::exit(2)
    };
    let run = || -> Result<(), String> {
        let s = std::fs::read_to_string(spec).map_err(|e| format!("{spec}: {e}"))?;
        let s: lookkit::scene::Spec = serde_json::from_str(&s).map_err(|e| format!("{spec}: {e}"))?;
        std::fs::write(out, lookkit::scene::png(&s)?).map_err(|e| format!("{out}: {e}"))
    };
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1)
    }
}
