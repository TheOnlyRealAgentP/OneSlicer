//! Looks through print files as the program does before it sends one. usage: cargo run --release --example check FILE...   ends with 1 when one of them is stopped
fn main() {
    let (mut stopped, mut noted, mut n) = (0, 0, 0);
    for path in std::env::args().skip(1) {
        let start = std::time::Instant::now();
        let file = match std::fs::File::open(&path) { Ok(f) => f, Err(e) => { println!("{path}: {e}"); stopped += 1; continue } };
        let size = file.metadata().map_or(0, |m| m.len());
        let r = match toolpaths::check::check(file, || true) { Ok(Some(r)) => r, Ok(None) => continue, Err(e) => { println!("{path}: {e}"); stopped += 1; continue } };
        n += 1;
        stopped += usize::from(r.troubles.iter().any(|t| t.stop)); noted += usize::from(r.troubles.iter().any(|t| !t.stop));
        let name = path.rsplit('/').take(3).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("/");
        for t in &r.troubles { println!("{} {name} [{}]: {} ({}) {} times, worst {:.2} against {:.2} in line {}, z {:.2}, layer {}", if t.stop { "STOP" } else { "note" }, r.printer, t.kind, t.role, t.count, t.value, t.limit, t.line, t.z, t.layer) }
        if std::env::var_os("SHOW").is_some() { println!("  {name}: {:.1} MB, {} lines, {} printed, {:.0} ms, {:?} to {:?}", size as f64 / 1e6, r.lines, r.printed, start.elapsed().as_secs_f64() * 1000., r.low, r.high) }
    }
    println!("{n} files, {stopped} stopped, {noted} with a note");
    std::process::exit(i32::from(stopped > 0));
}
