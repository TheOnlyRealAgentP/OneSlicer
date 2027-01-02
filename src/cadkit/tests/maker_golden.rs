//! What the seven makers make, number for number: a change of the engine behind them must not change a single corner.
//! `WRITE=1 cargo test --release --test maker_golden` writes the file again, after a change that was meant.
use cadkit::letters::Font;
use cadkit::maker;
use std::fmt::Write;
use std::sync::atomic::{AtomicU64, Ordering};

/// (the maker, what is chosen besides what it begins with)
const CASES: &[(&str, &[(&str, &str)])] = &[
    ("lithophane", &[]), ("lithophane", &[("width", "60")]),
    ("relief", &[]),
    ("logo", &[]), ("logo", &[("colors", "change")]),
    ("stamp", &[]),
    ("cutter", &[]), ("cutter", &[("stamp", "on")]),
    ("qr", &[("link", "https://example.org/a")]), ("qr", &[("what", "text"), ("words", "Hello"), ("form", "key"), ("label", "HI")]),
    ("gridfinity", &[]), ("gridfinity", &[("what", "plate")]),
];

fn fnv(mut h: u64, b: &[u8]) -> u64 {
    for x in b {
        h = (h ^ u64::from(*x)).wrapping_mul(0x100_0000_01b3);
    }
    h
}
fn made(id: &str, set: &[(&str, &str)], font: &Font, n: &AtomicU64) -> String {
    maker::open(id).unwrap();
    // (an error here only says that this maker takes no picture)
    let _ = maker::take_sample();
    for (k, v) in set {
        maker::set(k, v, false).unwrap_or_else(|e| panic!("{id} {k}={v}: {e}"));
    }
    maker::build(n.fetch_add(1, Ordering::Relaxed), Some(font));
    let m = maker::made().unwrap_or_else(|e| panic!("{id} {set:?}: {e}"));
    let mut h = 0xcbf2_9ce4_8422_2325;
    let (mut corners, mut triangles) = (0, 0);
    for p in &m.parts {
        corners += p.mesh.pos.len();
        triangles += p.mesh.tri.len();
        h = fnv(h, p.name.as_bytes());
        h = fnv(h, &p.color.unwrap_or_default());
        for c in &p.mesh.pos { for v in c { h = fnv(h, &v.to_bits().to_le_bytes()) } }
        for t in &p.mesh.tri { for v in t { h = fnv(h, &v.to_le_bytes()) } }
    }
    h = fnv(h, format!("{:?}{:?}{}", m.settings, m.changes, m.solid).as_bytes());
    format!("{id} {set:?}: {} parts, {corners} corners, {triangles} triangles, {h:016x}", m.parts.len())
}

#[test]
fn the_seven_makers_make_what_they_always_made() {
    let font = Font::new(std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources/fonts/HarmonyOS_Sans_SC_Regular.ttf")).unwrap()).unwrap();
    let n = AtomicU64::new(1);
    let mut got = String::new();
    for (id, set) in CASES {
        writeln!(got, "{}", made(id, set, &font, &n)).unwrap();
    }
    maker::close();
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/maker_golden.txt");
    if std::env::var("WRITE").is_ok() { std::fs::write(file, &got).unwrap() }
    assert_eq!(got, std::fs::read_to_string(file).unwrap_or_default());
}
