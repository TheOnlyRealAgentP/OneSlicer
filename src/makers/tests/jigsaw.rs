//! A jigsaw: as many loose pieces as it says, closed, apart from each other, with the picture on them.
use makers::{Ask, Made, Printer, maker, form::Values, mesh::Mesh, sample};
use solidkit::Job;

fn made(set: &[(&str, &str)]) -> makers::Result<Made> {
    let m = maker("jigsaw").unwrap();
    let mut v = Values::new(m.fields);
    for (k, x) in set { v.set(k, x).unwrap() }
    let p = m.sample.unwrap()();
    (m.make)(&Ask { values: &v, picture: Some(&p), crop: [0.0, 0.0, 1.0, 1.0], letters: None, printer: Printer { nozzle: 0.4 }, job: &Job::new() })
}
/// Bodies that share no corner.
fn loose(m: &Mesh) -> usize {
    let mut of: Vec<usize> = (0..m.pos.len()).collect();
    fn top(of: &mut [usize], mut i: usize) -> usize { while of[i] != i { of[i] = of[of[i]]; i = of[i] } i }
    for t in &m.tri { for k in 1..3 { let (a, b) = (top(&mut of, t[0] as usize), top(&mut of, t[k] as usize)); of[a] = b } }
    let mut tops: Vec<usize> = m.tri.iter().map(|t| top(&mut of, t[0] as usize)).collect();
    tops.sort_unstable();
    tops.dedup();
    tops.len()
}

#[test]
fn the_pieces_are_loose_and_closed() {
    for (width, across, cut, gap) in [("150", "5", "1", "0.3"), ("60", "2", "7", "0.2"), ("250", "10", "99", "0.3"), ("200", "4", "3", "0.8")] {
        let set = [("width", width), ("across", across), ("cut", cut), ("gap", gap), ("colors", "parts")];
        let m = made(&set).unwrap_or_else(|e| panic!("{set:?}: {e:?}"));
        for p in &m.parts { assert!(p.mesh.is_closed() && p.mesh.volume() > 0.0, "{set:?}: {}", p.name) }
        let pieces: usize = m.notes[0].args[0].parse().unwrap();
        assert_eq!(loose(&m.parts[0].mesh), pieces, "{set:?}");
        let (low, high) = m.parts[0].mesh.bounds().unwrap();
        assert!((high[0] - low[0] - width.parse::<f64>().unwrap()).abs() < 1.5, "{set:?}: {}", high[0] - low[0]);
        assert!(m.parts[1].mesh.bounds().unwrap().0[2] >= 3.0 - 1e-6);
    }
}

#[test]
fn one_nozzle_and_a_tray() {
    let m = made(&[("tray", "on")]).unwrap();
    assert_eq!(m.changes.len(), 1);
    assert_eq!(m.parts.len(), 2);
    for p in &m.parts { assert!(p.mesh.is_closed() && p.mesh.volume() > 0.0, "{}", p.name) }
    let (puzzle, tray) = (m.parts[0].mesh.bounds().unwrap(), m.parts[1].mesh.bounds().unwrap());
    assert!(tray.0[0] > puzzle.1[0] + 1.0, "the tray lies on the puzzle");
    assert!(made(&[("width", "50"), ("across", "10")]).is_err());
}
