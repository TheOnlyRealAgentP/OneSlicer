//! How long opening a model with many small letters takes, whether its progress moves, and how fast it can be left.
//! usage: letters FONT.ttf [LETTERS]
use cadkit::design::{Design, Models, Source};
use cadkit::session::Session;
use solidkit::open::OpenOptions;
use cadkit::shapes::Kind;
use std::time::{Duration, Instant};

fn main() {
    let mut a = std::env::args().skip(1);
    let font = std::fs::read(a.next().expect("a font")).unwrap();
    let count: usize = a.next().and_then(|n| n.parse().ok()).unwrap_or(60);
    let s = Session::new(|| ());
    s.set_font(font).unwrap();
    s.arm(Kind::Box);
    s.set("width", "200").unwrap();
    s.set("depth", "40").unwrap();
    s.set("height", "3").unwrap();
    s.settle(Duration::from_secs(60));
    s.arm(Kind::Text);
    s.tap(cadkit::session::Touch { from: solidkit::vec3(0.0, 0.0, 200.0), dir: solidkit::vec3(0.0, 0.0, -1.0), mm: 0.2, far: 197.0 });
    s.set("height", "4").unwrap();
    s.set_text(&"Stage gR8 &%@ ".chars().cycle().take(count).collect::<String>());
    s.settle(Duration::from_secs(120));
    let plate = s.for_plate().unwrap();
    let m = &plate[0].mesh;
    println!("{} triangles", m.triangles.len());
    for leave in [None, Some(Duration::from_millis(400))] {
        s.start_over(Design::default(), Models::new());
        let t = Instant::now();
        s.open(m.positions.clone(), m.triangles.clone(), Source::default(), OpenOptions::default());
        let mut seen = Vec::new();
        while let Some(b) = s.shown().busy {
            if seen.last() != Some(&b.percent) { seen.push(b.percent) }
            if leave.is_some_and(|l| t.elapsed() > l) { s.cancel_open(); break }
            std::thread::sleep(Duration::from_millis(5));
        }
        s.settle(Duration::from_secs(60));
        let now = s.shown();
        println!("{} after {:.2} s, progress in {} steps {:?}, message {:?}, parts {}", if leave.is_some() { "left" } else { "open" }, t.elapsed().as_secs_f64(), seen.len(), &seen[..seen.len().min(12)], now.message, now.parts);
    }
}
