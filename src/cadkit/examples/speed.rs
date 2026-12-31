//! How long a finger waits: the time from a drag to the new picture, on parts of different size.
use cadkit::design::*;
use cadkit::session::*;
use cadkit::shapes::Kind;
use solidkit::open::OpenOptions;
use solidkit::{Vec3, make, vec3};
use std::time::{Duration, Instant};

fn finger(at: Vec3) -> Touch {
    let eye = vec3(-60.0, -200.0, 160.0);
    Touch { from: at + eye, dir: eye * -1.0, mm: 0.05, far: eye.length() }
}
fn measure(name: &str, s: &Session, handle: &str) {
    let w = Duration::from_secs(60);
    s.settle(w);
    let shown = s.shown();
    let h = shown.handles.iter().find(|h| h.id == handle).expect("handle");
    let (at, dir) = (v3(h.at), v3(h.dir));
    assert!(s.grab(finger(at)));
    let mut times: Vec<f64> = (1..=60).map(|k| { let t = Instant::now(); s.drag(finger(at + dir * (0.5 * f64::from(k)))); s.settle(w); t.elapsed().as_secs_f64() * 1e3 }).collect();
    s.drop(true);
    s.settle(w);
    times.sort_by(f64::total_cmp);
    let t: usize = s.state().bodies.iter().map(|b| b.solid.triangles().len()).sum();
    println!("{name:40} {t:7} triangles   middle {:6.1} ms   slowest of 60 {:6.1} ms", times[30], times[59]);
}
fn main() {
    let s = Session::new(|| {});
    s.arm(Kind::Box);
    s.set("width", "80").unwrap();
    s.set("depth", "60").unwrap();
    measure("box, height", &s, "height");
    for k in 0..20 {
        s.settle(Duration::from_secs(9));
        let top = s.shown().high[2];
        s.arm(Kind::Hole);
        s.tap(finger(vec3(-35.0 + 7.0 * f64::from(k % 10), if k < 10 { -20.0 } else { 20.0 }, top)));
    }
    measure("plate with 20 holes, a hole's diameter", &s, "diameter");
    let first = s.design().steps[0].id;
    s.select_step(first);
    measure("the same, height below all 20 holes", &s, "height");
    let ball = make::ball(40.0, make::Detail { height: 0.004, angle: 3.0 }, 0).unwrap().slicer_mesh();
    s.load(Design::default(), Models::new());
    let t = Instant::now();
    s.open(ball.positions, ball.triangles, Source::default(), OpenOptions::default());
    s.settle(Duration::from_secs(100));
    println!("opened in {:.1} s: {:?}", t.elapsed().as_secs_f64(), s.shown().message);
    s.arm(Kind::Cylinder);
    s.tap(finger(vec3(90.0, 0.0, 0.0)));
    s.settle(Duration::from_secs(9));
    s.set("height", "100").unwrap();
    s.set("x", "0").unwrap();
    s.set_how(How::Cuts);
    s.settle(Duration::from_secs(60));
    measure("large ball, cutter through it", &s, "diameter");
}
