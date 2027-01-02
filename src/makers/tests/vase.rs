//! A vase from a curve: closed at every shape, as large as asked, hollow where it has a wall.
use makers::{Ask, Made, Printer, maker, form::Values};
use solidkit::Job;

fn made(set: &[(&str, &str)]) -> makers::Result<Made> {
    let m = maker("vase").unwrap();
    let mut v = Values::new(m.fields);
    for (k, x) in set { v.set(k, x).unwrap() }
    (m.make)(&Ask { values: &v, picture: None, crop: [0.0, 0.0, 1.0, 1.0], letters: None, printer: Printer { nozzle: 0.4 }, job: &Job::new() })
}

#[test]
fn every_shape_is_closed_and_of_its_size() {
    let curves = ["1,1,1,1,1,1,1", "0.1,0.1,0.1,0.1,0.1,0.1,0.1", "0.1,1,0.1,1,0.1,1,0.1", "0.55,0.85,1,0.9,0.65,0.5,0.6"];
    for curve in curves {
        for around in ["round", "flat", "ribs"] {
            for walls in ["thick", "one"] {
                for (h, w, twist) in [("150", "90", "0"), ("30", "30", "360"), ("300", "250", "-90")] {
                    let set = [("curve", curve), ("around", around), ("walls", walls), ("height", h), ("width", w), ("twist", twist)];
                    let m = made(&set).unwrap_or_else(|e| panic!("{set:?}: {e:?}"));
                    let mesh = &m.parts[0].mesh;
                    assert!(mesh.is_closed(), "{set:?}: open");
                    assert!(mesh.volume() > 0.0, "{set:?}: inside out");
                    let (low, high) = mesh.bounds().unwrap();
                    assert!(low[2].abs() < 1e-6 && (high[2] - h.parse::<f64>().unwrap()).abs() < 1e-3, "{set:?}");
                    assert!(high[0].max(-low[0]) <= w.parse::<f64>().unwrap() / 2.0 + 1e-3, "{set:?}: too wide");
                    let solid = std::f64::consts::PI * (w.parse::<f64>().unwrap() / 2.0).powi(2) * h.parse::<f64>().unwrap();
                    assert!(mesh.volume() < solid, "{set:?}");
                    assert_eq!(walls == "one", m.settings.iter().any(|s| s.0 == "wall_loops"), "{set:?}");
                }
            }
        }
    }
}

#[test]
fn a_thick_wall_holds_what_it_says() {
    let m = made(&[("curve", "1,1,1,1,1,1,1"), ("height", "102"), ("width", "100"), ("wall", "2"), ("floor", "2")]).unwrap();
    // 96 across and 100 deep inside: 724 ml
    assert!(m.notes.iter().any(|n| n.msg.starts_with("Holds") && n.args[0] == "720"), "{:?}", m.notes);
    assert!(made(&[("width", "30"), ("wall", "5"), ("around", "ribs"), ("deep", "8")]).is_err());
}

#[test]
fn a_curve_is_kept_within_its_places() {
    let m = maker("vase").unwrap();
    let mut v = Values::new(m.fields);
    assert!(v.set("curve", "2,0,0.5,0.5,0.5,0.5,0.5").is_ok());
    assert_eq!(v.text("curve"), "1,0.1,0.5,0.5,0.5,0.5,0.5");
    for bad in ["1,1", "a,b,c,d,e,f,g", ""] { assert!(v.set("curve", bad).is_err(), "{bad}") }
}
