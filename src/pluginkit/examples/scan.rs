//! Runs the checks on many Python files and prints what they say: `cargo run --release --example scan -- FILES`.
//! On code that is known to work nothing about names may come out. See tests/README.md.

use pluginkit::{api::Api, scope::Walk, text::Lines};

fn main() {
    let api = Api::default();
    let (mut files, mut bytes, mut broken) = (0, 0, 0);
    let t = std::time::Instant::now();
    for f in std::env::args().skip(1) {
        let Ok(s) = std::fs::read_to_string(&f) else { continue };
        files += 1;
        bytes += s.len();
        let p = pluginkit::parse(&s);
        if p.has_syntax_errors() {
            broken += 1;
            println!("{f}: syntax {:?}", p.errors().first());
            continue;
        }
        let mut w = Walk::new(&s, p.suite(), &api);
        w.run(p.suite());
        let l = Lines::new(&s);
        for x in w.found.borrow().iter() {
            println!("{f}:{}: {} {} | {}", l.line_of(x.start), x.code, x.text, l.text_of(l.line_of(x.start)).trim());
        }
    }
    eprintln!("{files} files, {bytes} bytes, {broken} broken, {:?}", t.elapsed());
}
