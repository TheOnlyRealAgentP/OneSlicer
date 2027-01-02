//! A picture in colored layers and its test strip: closed, the changes between the layers, every height a whole number of layers.
use makers::{Ask, Made, Printer, maker, form::Values};
use solidkit::Job;

fn made(set: &[(&str, &str)]) -> Made {
    let m = maker("layers").unwrap();
    let mut v = Values::new(m.fields);
    for (k, x) in set { v.set(k, x).unwrap() }
    let p = m.sample.unwrap()();
    (m.make)(&Ask { values: &v, picture: Some(&p), crop: [0.0, 0.0, 1.0, 1.0], letters: None, printer: Printer { nozzle: 0.4 }, job: &Job::new() }).unwrap()
}

#[test]
fn the_colors_change_between_layers() {
    for (what, colors, each) in [("picture", "4", "4"), ("strip", "2", "1"), ("strip", "5", "10"), ("picture", "2", "8")] {
        let m = made(&[("what", what), ("colors", colors), ("each", each)]);
        let mesh = &m.parts[0].mesh;
        assert!(mesh.is_closed() && mesh.volume() > 0.0, "{what} {colors} {each}");
        assert_eq!(m.changes.len(), colors.parse::<usize>().unwrap() - 1);
        let top = 0.8 + (colors.parse::<f64>().unwrap() - 1.0) * each.parse::<f64>().unwrap() * 0.12;
        let (low, high) = mesh.bounds().unwrap();
        assert!(low[2].abs() < 1e-6 && high[2] <= top + 1e-5, "{}", high[2]);
        assert!(m.changes.iter().all(|c| c.0 < top && (((c.0 - 0.2) / 0.12).round() * 0.12 + 0.2 - c.0).abs() < 1e-9));
        if what == "strip" { assert!((high[2] - top).abs() < 1e-5) }
    }
}
