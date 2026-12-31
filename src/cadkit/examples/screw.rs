//! Threaded parts as files, for looking at them and for slicing: screw OUT_FOLDER D PITCH GAP LENGTH
use cadkit::thread::{Spec, bolt, cap, nut, nut_height};
use solidkit::{Job, Solid};
use std::io::Write;

fn stl(s: &Solid, path: &str) {
    let m = s.slicer_mesh();
    let mut f = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    f.write_all(&[0; 80]).unwrap();
    f.write_all(&(m.triangles.len() as u32).to_le_bytes()).unwrap();
    for t in &m.triangles {
        f.write_all(&[0; 12]).unwrap();
        for c in t { for v in m.positions[*c as usize] { f.write_all(&v.to_le_bytes()).unwrap() } }
        f.write_all(&[0; 2]).unwrap();
    }
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |k: usize| a[k].parse::<f64>().unwrap();
    let s = Spec { d: n(1), pitch: n(2), gap: n(3) };
    let j = Job::new();
    stl(&bolt(&s, n(4), 1, &j).unwrap(), &format!("{}/bolt.stl", a[0]));
    stl(&nut(&s, nut_height(s.d), 1, &j).unwrap(), &format!("{}/nut.stl", a[0]));
    stl(&cap(&s, n(4) / 2.0, 2.4, 1, &j).unwrap(), &format!("{}/cap.stl", a[0]));
}
