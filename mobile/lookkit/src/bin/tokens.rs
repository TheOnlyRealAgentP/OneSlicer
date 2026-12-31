//! Writes the color schemes for the screens. usage: tokens kotlin FILE | middle FILE | json FILE | paths dark|light
use lookkit::scheme::{Roles, SEEDS, build};
use std::fmt::Write;

fn kotlin() -> String {
    let mut s = String::from(
        "// Made by lookkit (cargo run --bin tokens -- kotlin FILE). Do not change by hand: change the rules in lookkit/src/scheme.rs.\npackage bench.theme\n\nimport androidx.compose.ui.graphics.Color\n\n/** Every color by what it is for. One set of roles for all schemes, the rules for contrast are tested in lookkit. */\n@androidx.compose.runtime.Immutable\nclass Palette(private val c: IntArray) {\n    init { require(c.size == ROLES.size) { \"${c.size} colors for ${ROLES.size} roles\" } }\n\n",
    );
    for (i, (n, note)) in Roles::NAMES.iter().zip(Roles::NOTES).enumerate() {
        let note = note.trim();
        writeln!(s, "    {}val {n} get() = Color(c[{i}])", if note.is_empty() { String::new() } else { format!("/** {note} */\n    ") }).unwrap();
    }
    s += "\n    fun role(name: String): Color = Color(c[ROLES.indexOf(name).also { require(it >= 0) { \"no color role $name\" } }])\n    override fun equals(other: Any?) = other is Palette && c.contentEquals(other.c)\n    override fun hashCode() = c.contentHashCode()\n\n    companion object {\n        val ROLES = listOf(\n";
    for ch in Roles::NAMES.chunks(8) {
        writeln!(s, "            {},", ch.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(", ")).unwrap();
    }
    s += "        )\n    }\n}\n\n/** A scheme with its dark and its light version. */\nclass Scheme(val id: String, val name: String, val note: String, val strong: Boolean, val dark: Palette, val light: Palette)\n\nval SCHEMES = listOf(\n";
    for seed in SEEDS {
        let ints = |dark: bool| {
            let v = build(seed, dark).values();
            v.chunks(10).map(|c| c.iter().map(|x| format!("0x{:08X}.toInt()", x.argb())).collect::<Vec<_>>().join(", ")).collect::<Vec<_>>().join(",\n            ")
        };
        writeln!(
            s,
            "    Scheme(\"{}\", \"{}\", \"{}\", {},\n        Palette(intArrayOf(\n            {})),\n        Palette(intArrayOf(\n            {}))),",
            seed.id, seed.name, seed.note, seed.strong, ints(true), ints(false)
        )
        .unwrap();
    }
    s += ")\n";
    s
}

fn json() -> String {
    let one = |r: Roles| serde_json::Value::Object(Roles::NAMES.iter().zip(r.values()).map(|(n, c)| (n.to_string(), c.hex().into())).collect());
    let all: Vec<_> = SEEDS.iter().map(|s| serde_json::json!({"id": s.id, "name": s.name, "note": s.note, "strong": s.strong, "dark": one(build(s, true)), "light": one(build(s, false))})).collect();
    serde_json::to_string_pretty(&all).unwrap() + "\n"
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["kotlin", f] => std::fs::write(f, kotlin()).unwrap(),
        ["middle", f] => std::fs::write(f, lookkit::middle::kotlin()).unwrap(),
        ["json", f] => std::fs::write(f, json()).unwrap(),
        ["paths", m] => {
            let r = build(&SEEDS[0], m == "dark");
            println!("{}", [r.pathInner, r.pathSolid, r.pathInfill, r.pathBridge, r.pathSupport].map(|c| c.hex()).join(","));
            println!("{}", r.panel.hex());
        }
        _ => {
            eprintln!("usage: tokens kotlin FILE | middle FILE | json FILE | paths dark|light");
            std::process::exit(2)
        }
    }
}
