//! Every maker that is a file comes out whole at what it begins with, and with each size as small and as large as it goes; where it can't, it says
//! why in its own words.
use cadkit::design::{Computer, Store};
use cadkit::letters::Font;
use cadkit::recipe::built_in;
use makers::form::{Kind, Values};
use solidkit::Job;

#[test]
fn every_end_of_every_size_is_a_thing() {
    let font = Font::new(std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources/fonts/HarmonyOS_Sans_SC_Regular.ttf")).unwrap()).unwrap();
    let store = Store { font: Some(font), ..Store::default() };
    let (mut wrong, mut tried) = (Vec::new(), 0);
    for r in built_in() {
        let mut sets: Vec<Option<(&str, String)>> = vec![None];
        for f in r.fields {
            match f.kind {
                Kind::Size(a, b) | Kind::Slider(a, b, _) => sets.extend([a, b].map(|v| Some((f.key, v.to_string())))),
                Kind::Count(a, b) => sets.extend([a, b].map(|v| Some((f.key, v.to_string())))),
                _ => {}
            }
        }
        for set in sets {
            let mut v = Values::new(r.fields);
            if let Some((k, x)) = &set { v.set(k, x).unwrap() }
            tried += 1;
            let Ok((d, _)) = r.design(&v, 0.4) else { continue };
            let said = match Computer::default().compute(&d, &store, &Job::new()) {
                Some(s) => s.notes.iter().find(|n| n.left_out).map(|n| n.text.to_string())
                    .or_else(|| s.bodies.is_empty().then(|| "nothing".into()))
                    .or_else(|| s.bodies.iter().find(|b| !b.solid.check(&Job::new()).unwrap().is_clean() || b.solid.slicer_mesh().bad > 0).map(|_| "not closed".into())),
                None => Some("canceled".into()),
            };
            if let Some(e) = said { wrong.push(format!("{} {set:?}: {e}", r.id)) }
        }
    }
    assert!(wrong.is_empty(), "{} of {tried}:\n{}", wrong.len(), wrong.join("\n"));
}
