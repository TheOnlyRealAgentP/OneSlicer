//! Does every lesson by its own instructions and says how long each took and what came out: one line of JSON for each. The browser's
//! engine does the same (web/test/designs.mjs), and the parts have to be the same.
//! usage: lessons [FONT]
use serde_json::{Value, json};
use std::ffi::{CStr, CString};
use std::time::Instant;

fn call(c: Value) -> Value {
    let c = CString::new(c.to_string()).unwrap();
    let a = unsafe { cadkit::ffi::cad_call(c.as_ptr()) };
    let v: Value = serde_json::from_str(unsafe { CStr::from_ptr(a) }.to_str().unwrap()).unwrap();
    unsafe { cadkit::ffi::cad_text_free(a) };
    assert!(v["error"].is_null(), "{c:?}: {v}");
    v["ok"].clone()
}
extern "C" fn news() {}

fn main() {
    cadkit::ffi::cad_start(news);
    let font = std::env::args().nth(1).unwrap_or(concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources/fonts/HarmonyOS_Sans_SC_Regular.ttf").into());
    let folder = std::env::temp_dir().join(format!("cadkit-times-{}", std::process::id()));
    call(json!({ "do": "prepare", "font": font, "folder": folder }));
    for l in lessons::read(cadkit::teach::EASY).unwrap() {
        call(json!({ "do": "lesson", "id": l.id, "at": 0 }));
        let (mut volumes, mut whole, mut slowest) = (Vec::new(), 0.0, 0.0f64);
        for _ in &l.steps {
            let t = Instant::now();
            call(json!({ "do": "lesson_next" }));
            let s = call(json!({ "do": "settle", "seconds": 120 }));
            let ms = t.elapsed().as_secs_f64() * 1000.0;
            whole += ms;
            slowest = slowest.max(ms);
            volumes.push((s["volume"].as_f64().unwrap() * 1000.0).round() / 1000.0);
        }
        volumes.pop();
        println!("{}", json!({ "id": l.id, "volumes": volumes, "ms": whole.round(), "slowest": slowest.round() }));
    }
}
