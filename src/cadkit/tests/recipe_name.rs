//! A name in 3D letters and a drawer organizer: whole at small and large sizes, the letters on their base, the compartments inside.
use cadkit::design::{Computer, State, Store};
use cadkit::letters::Font;
use cadkit::recipe::built_in;
use makers::form::Values;
use solidkit::{Job, combine};

fn made(id: &str, set: &[(&str, &str)]) -> Result<(State, Box<dyn Fn(&str) -> f64>), String> {
    let font = Font::new(std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources/fonts/HarmonyOS_Sans_SC_Regular.ttf")).unwrap()).unwrap();
    let r = built_in().iter().find(|r| r.id == id).unwrap();
    let mut v = Values::new(r.fields);
    for (k, x) in set { v.set(k, x).unwrap() }
    let (d, _) = r.design(&v, 0.4).map_err(|e| e.to_string())?;
    let s = Computer::default().compute(&d, &Store { font: Some(font), ..Store::default() }, &Job::new()).unwrap();
    if let Some(n) = s.notes.iter().find(|n| n.left_out) { return Err(n.text.to_string()) }
    for b in &s.bodies {
        let c = b.solid.check(&Job::new()).unwrap();
        assert!(c.is_clean() && b.solid.slicer_mesh().bad == 0, "{id} {set:?}: {c:?}");
    }
    let names = d.values();
    Ok((s, Box::new(move |n: &str| names[n].as_ref().unwrap().value)))
}

#[test]
fn a_name_stands_or_lies_on_its_base() {
    for words in ["Name", "Jgy qp", "W", "Somebody With A Long One", "Élise 42!"] {
        for form in ["stand", "sign", "tag"] {
            for (length, letters) in [("120", "20"), ("40", "8"), ("240", "60")] {
                let set = [("words", words), ("form", form), ("length", length), ("letters", letters)];
                let (s, v) = made("name_letters", &set).unwrap_or_else(|e| panic!("{set:?}: {e}"));
                assert_eq!(s.bodies.len(), 2, "{set:?}");
                let (base, text) = (&s.bodies[0].solid, &s.bodies[1].solid);
                let (b, t) = (base.bounds(), text.bounds());
                assert!(t.size().x <= v("length") + 1e-6 && t.min.x >= b.min.x - 1e-6 && t.max.x <= b.max.x + 1e-6, "{set:?}: the letters stick out: {t:?} {b:?}");
                assert!(b.min.z.abs() < 1e-6, "{set:?}");
                if form == "stand" {
                    // flat against the front of the wall, above the foot
                    assert!((t.max.y - (v("foot") / 2.0 - 3.0)).abs() < 1e-6 && t.min.z > v("thick") && t.max.z < v("thick") + v("high"), "{set:?}: {t:?}");
                } else {
                    assert!((t.min.z - v("thick")).abs() < 1e-6, "{set:?}: the letters stand at {}", t.min.z);
                }
                assert!(t.min.y >= b.min.y - 1e-6 && t.max.y <= b.max.y + 1e-6, "{set:?}: over the edge: {t:?} {b:?}");
                let into = combine::common(base, text, &Job::new()).unwrap().solid;
                assert!(into.is_empty() || into.volume() < 0.5, "{set:?}: {} mm3 inside of each other", into.volume());
            }
        }
    }
    assert!(made("name_letters", &[("words", "   ")]).is_err_and(|e| e.contains("Write")));
}

#[test]
fn the_compartments_lie_in_the_drawer() {
    for (w, d, columns, rows) in [("200", "150", "3", "2"), ("60", "60", "2", "1"), ("250", "250", "8", "6"), ("100", "240", "2", "6")] {
        let set = [("width", w), ("depth", d), ("columns", columns), ("rows", rows)];
        let (s, v) = made("organizer", &set).unwrap_or_else(|e| panic!("{set:?}: {e}"));
        assert_eq!(s.bodies.len(), 1, "{set:?}");
        let size = s.bodies[0].solid.bounds().size();
        assert!((size.x - (v("width") - 1.0)).abs() < 1e-6 && (size.y - (v("depth") - 1.0)).abs() < 1e-6, "{set:?}: {size:?}");
        // as many compartments as asked for: the dividers add their volume
        let plain = made("organizer", &[("width", w), ("depth", d), ("columns", "2"), ("rows", "1")]).unwrap().0.bodies[0].solid.volume();
        if columns != "2" || rows != "1" { assert!(s.bodies[0].solid.volume() > plain + 100.0, "{set:?}") }
    }
}
