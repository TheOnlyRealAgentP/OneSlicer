//! A design becomes a maker of one's own: its sizes and words are the questions, and the file is read like ours.
use cadkit::design::{Computer, Design, Store};
use cadkit::letters::Font;
use cadkit::own::{self, Pick};
use cadkit::recipe::Recipe;
use makers::form::Values;
use solidkit::Job;

fn design(id: &str) -> Design {
    serde_json::from_slice(&std::fs::read(format!("{}/../../resources/objects/{id}/design.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap()
}
fn pick(key: &str) -> Pick {
    Pick { key: key.into(), label: String::new(), min: 0.0, max: 0.0 }
}

#[test]
fn a_design_with_open_sizes_is_a_maker() {
    let d = design("name_sign");
    let found = own::candidates(&d);
    let text = found.iter().find(|c| c["kind"] == "text").unwrap()["key"].as_str().unwrap().to_string();
    assert!(found.iter().any(|c| c["key"] == "width" && c["kind"] == "size" && c["value"] == 160.0), "{found:?}");
    let file = own::write(&d, "  My sign ", "", &[pick("width"), pick(&text)]).unwrap();
    let r = Recipe::read(file.as_bytes()).unwrap();
    assert_eq!((r.name, r.fields.len()), ("My sign", 2));
    let mut v = Values::new(r.fields);
    v.set("width", "190").unwrap();
    v.set(r.fields[1].key, "Anna").unwrap();
    let (made, _) = r.design(&v, 0.4).unwrap();
    let font = Font::new(std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources/fonts/HarmonyOS_Sans_SC_Regular.ttf")).unwrap()).unwrap();
    let s = Computer::default().compute(&made, &Store { font: Some(font), ..Store::default() }, &Job::new()).unwrap();
    assert!(s.notes.iter().all(|n| !n.left_out) && (s.bodies[0].solid.bounds().size().x - 190.0).abs() < 1e-6);
    // the same again is the same maker, and it can be forgotten
    let id = own::add(file.as_bytes()).unwrap();
    assert_eq!(own::add(file.as_bytes()).unwrap(), id);
    assert_eq!(own::all().len(), 1);
    own::forget(id);
    assert!(own::all().is_empty());
    for (name, picks) in [("", vec![pick("width")]), ("x", vec![]), ("x", vec![pick("nothing")]), ("x", vec![Pick { min: 1.0, max: 2.0, ..pick("width") }])] {
        assert!(own::write(&d, name, "", &picks).is_err(), "{name}");
    }
    assert!(own::add(b"{}").is_err());
}
