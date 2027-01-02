//! Writes the pieces of a STEP file as files. usage: step_pieces FILE.step FOLDER [BYTES A PIECE]
use solidkit::open::step::Pieces;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let text = std::fs::read(&a[0]).unwrap();
    let t = std::time::Instant::now();
    let Some(p) = Pieces::of(text, a.get(2).map_or(2 << 20, |n| n.parse().unwrap())) else { return println!("not split") };
    println!("{} pieces after {:.0} ms", p.len(), t.elapsed().as_secs_f64() * 1e3);
    std::fs::create_dir_all(&a[1]).unwrap();
    for i in 0..p.len() { std::fs::write(format!("{}/{i:04}{}.step", a[1], ["", "+", "-"][p.goes_on(i) as usize]), p.piece(i)).unwrap() }
    println!("written after {:.0} ms", t.elapsed().as_secs_f64() * 1e3);
}
