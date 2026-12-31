//! Millimeters or inches for the person at the screen: everything is shown and typed in that unit, and no design changes with it.

use cadkit::design::{Num, What};
use cadkit::formula::{Formula, Quantity, Unit};
use cadkit::session::{Session, Shown};
use cadkit::shapes::Kind;
use cadkit::{objects, pack};
use serde_json::Value;
use std::time::Duration;

fn wait(s: &Session) -> Shown {
    assert!(s.settle(Duration::from_secs(60)));
    s.shown()
}
fn value(s: &Session, k: &str) -> (String, String) {
    let v = s.seen();
    let v = v["values"].as_array().unwrap().iter().find(|v| v["key"] == k).unwrap_or_else(|| panic!("no {k}")).clone();
    (v["value"].as_str().unwrap().into(), v["unit"].as_str().unwrap().into())
}
fn size(s: &Session, key: &str) -> Num {
    s.design().steps.iter().find_map(|x| if let What::Shape { sizes, .. } = &x.what { sizes.iter().find(|s| s.0 == key).map(|s| s.1.clone()) } else { None }).unwrap()
}

#[test]
fn what_is_typed_in_the_other_unit_keeps_its_meaning() {
    // Width is a length of 40 mm, n a plain number
    let of = |n: &str| match n { "Width" => Some(Quantity::length(40.0)), "n" => Some(Quantity::plain(3.0)), _ => None };
    let value = |s: &str, u: Unit| Formula::parse(s).unwrap().compute(u, of).unwrap().to(cadkit::formula::Kind::Length, u).unwrap();
    for (typed, want) in [
        ("Width + 1", "Width + 1 in"), ("2 * Width", "2 * Width"), ("Width / 2 - 1/4", "Width / 2 - 1/4 in"), ("Width + 1/4 in", "Width + 1/4 in"), ("Width + 5 mm", "Width + 5 mm"),
        ("Width - 2 * 0.5", "Width - 2 * 0.5 in"), ("max(Width; 2)", "max(Width; 2 in)"), ("Width * n", "Width * n"), ("Width + 1 1/2", "Width + 1 1/2 in"), ("n", "n * 1 in"),
    ] {
        let got = Formula::typed_in(typed, Unit::Inch, Unit::Millimeter, of);
        if typed == "n" {
            // a bare name of a plain number: nothing to write the unit behind
            assert_eq!(got, None);
            continue;
        }
        let got = got.unwrap_or_else(|| panic!("{typed}"));
        assert!((value(&got, Unit::Millimeter) - value(typed, Unit::Inch)).abs() < 1e-9, "{typed} became {got}");
        assert_eq!(got, want, "{typed}");
    }
    // the other way around, and nothing at all when both are the same
    assert_eq!(Formula::typed_in("Width + 10", Unit::Millimeter, Unit::Inch, of).unwrap(), "Width + 10 mm");
    assert_eq!(Formula::typed_in("Width + 10", Unit::Inch, Unit::Inch, of).unwrap(), "Width + 10");
}

#[test]
fn switching_never_changes_a_design() {
    let s = Session::new(|| {});
    s.arm(Kind::Box);
    wait(&s);
    s.set("width", "50").unwrap();
    s.set("depth", "20 + 10").unwrap();
    s.set("height", "1 in").unwrap();
    // with names and formulas, as the useful objects have them
    let mut d = (*s.design()).clone();
    d.names = vec![("Width".into(), "50 mm".into()), ("wall".into(), "2".into())];
    let id = d.steps[0].id;
    d.change(id, |w| if let What::Shape { sizes, .. } = w { sizes[0].1 = Num::Formula { f: "Width + 1".into() }; sizes[1].1 = Num::Formula { f: "Width / 2 + 2 * wall".into() } });
    s.open_object(5, d);
    let s0 = wait(&s);
    let (bytes, solid, scene, undo) = (s.to_bytes(), s.state().bodies[0].solid.clone(), s.scene().0, s0.can_undo);
    for k in 0..100 {
        s.see_inches(k % 2 == 0);
        let x = s.shown();
        assert_eq!((x.inches, x.settled, x.can_undo, x.can_redo), (k % 2 == 0, true, undo, false));
    }
    assert_eq!(s.to_bytes(), bytes);
    assert!(s.state().bodies[0].solid.is_same(&solid) && s.state().bodies[0].solid.fingerprint() == solid.fingerprint());
    assert_eq!(s.scene().0, scene);
    // and the file has the same meaning for somebody who sees inches
    let (d, _) = pack::from_bytes(&bytes, &solidkit::Job::new()).unwrap();
    assert!(!d.inches);
}

#[test]
fn everything_is_shown_and_typed_in_that_unit() {
    let s = Session::new(|| {});
    s.see_inches(true);
    s.arm(Kind::Box);
    wait(&s);
    s.disarm();
    s.select_step(1);
    // a design in millimeters, made before anybody chose, seen in inches: a new shape begins with a size people have
    assert_eq!(value(&s, "width"), ("0.75".into(), "in".into()));
    assert_eq!(size(&s, "width"), Num::Value(19.05));
    s.set("width", "2").unwrap();
    wait(&s);
    assert_eq!(size(&s, "width"), Num::Value(50.8));
    assert_eq!(value(&s, "width"), ("2".into(), "in".into()));
    for (typed, mm) in [("25.4mm", 25.4), ("1in", 25.4), ("1\"", 25.4), ("1 1/2", 38.1), ("1/4", 6.35), ("0.5", 12.7)] {
        s.set("width", typed).unwrap();
        let Num::Value(v) = size(&s, "width") else { panic!("{typed}") };
        assert!((v - mm).abs() < 1e-9, "{typed}: {v}");
    }
    // sentences
    let e = s.set("width", "0").unwrap_err();
    assert_eq!(e.in_unit(true).to_string(), "Width has to be between 0.002 in and 78.74 in.");
    let marks = s.seen()["marks"].to_string();
    assert!(marks.contains("0.75") && !marks.contains("\"19.05\""), "{marks}");
    s.see_inches(false);
    assert_eq!(s.set("width", "0").unwrap_err().to_string(), "Width has to be between 0.05 mm and 2000 mm.");
    assert_eq!(value(&s, "width"), ("12.7".into(), "mm".into()));
    // the choice stays for the next design, which is made in it
    s.see_inches(true);
    s.new_sheet(9, false);
    s.arm(Kind::Box);
    let x = wait(&s);
    assert!(x.inches && s.design().inches);
    s.set("height", "3").unwrap();
    assert_eq!(size(&s, "height"), Num::Value(76.2));
}

#[test]
fn the_sheet_and_notes_follow() {
    let s = Session::new(|| {});
    s.arm(Kind::Box);
    wait(&s);
    s.set("width", "50.8").unwrap();
    s.open_sheet(cadkit::sheet::Paper::Letter, "PLA", "2026-12-30");
    wait(&s);
    let words = |s: &Session| -> Vec<String> { s.sheet_lines()["words"].as_array().unwrap().iter().map(|w| w["text"].as_str().unwrap().to_string()).collect() };
    let mm = words(&s);
    assert!(mm.contains(&"50.8".to_string()) && mm.contains(&"mm".to_string()), "{mm:?}");
    let bytes = s.to_bytes();
    s.see_inches(true);
    wait(&s);
    let inch = words(&s);
    assert!(inch.iter().any(|w| w.trim_end_matches('0').trim_end_matches('.') == "2") && inch.contains(&"inches".to_string()), "{inch:?}");
    assert_eq!(s.to_bytes(), bytes);
    s.close_sheet();
    // a note that was made while the part was computed is said in the unit of now
    s.arm_dress("round");
    s.see_inches(false);
    let from = solidkit::vec3(25.4, -200.0, 200.0);
    s.tap(cadkit::session::Touch { from, dir: solidkit::vec3(25.4, 0.0, 20.0) - from, mm: 0.1, far: 300.0 });
    wait(&s);
    s.set("size", "38.1").unwrap();
    wait(&s);
    let note = |s: &Session| { let v: Value = s.seen(); v["steps"].as_array().unwrap().iter().filter_map(|x| x["note"].as_object()).map(|n| format!("{} {}", n["msg"], n["args"])).collect::<Vec<_>>().join(";") };
    assert!(note(&s).contains("38.1 mm"), "{}", note(&s));
    s.see_inches(true);
    assert!(note(&s).contains("1.5 in") && !note(&s).contains("mm"), "{}", note(&s));
}

#[test]
fn named_sizes_in_inches() {
    let mut d = cadkit::design::Design::default();
    d.names = vec![("width".into(), "60 mm".into()), ("angle".into(), "68".into()), ("half".into(), "width / 2".into())];
    let s = Session::new(|| {});
    s.open_object(3, d);
    s.see_inches(true);
    let n = s.shown().names;
    assert_eq!(n.iter().map(|n| (n.label.as_str(), n.value.as_str(), n.unit)).collect::<Vec<_>>(), [("Width", "2.362", "in"), ("Angle", "68", "")]);
    s.set_name("width", "3").unwrap();
    s.set_name("angle", "70").unwrap();
    assert_eq!((s.design().names[0].1.as_str(), s.design().names[1].1.as_str()), ("3 in", "70"));
    s.see_inches(false);
    assert_eq!(s.shown().names[0].value, "76.2");
    s.set_name("width", "80").unwrap();
    assert_eq!(s.design().names[0].1, "80 mm");
    assert!(s.set_name("width", "80 +").is_err());
    // the shelf gives millimeters, whatever is seen
    let mut d = (*s.design()).clone();
    objects::with_values(&mut d, [("width", 55.0), ("angle", 60.0)], []).unwrap();
    assert_eq!((d.names[0].1.as_str(), d.names[1].1.as_str()), ("55 mm", "60"));
}

#[test]
fn a_lesson_speaks_of_millimeters() {
    let s = Session::new(|| {});
    s.see_inches(true);
    s.set_aside();
    s.arm(Kind::Box);
    assert!(!wait(&s).inches);
    s.set("width", "80").unwrap();
    assert_eq!(size(&s, "width"), Num::Value(80.0));
    s.bring_back();
    assert!(wait(&s).inches);
}

#[test]
fn new_shapes_begin_with_sizes_people_have() {
    let font = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources/fonts/HarmonyOS_Sans_SC_Regular.ttf")).unwrap();
    let font = cadkit::letters::Font::new(font).unwrap();
    for kind in Kind::ALL {
        assert!(kind.begins(false).iter().zip(kind.sizes()).all(|(b, s)| b.0 == s.key && b.1 == Num::Value(s.start)));
        let sizes: Vec<(&'static str, f64)> = kind.begins(true).into_iter().zip(kind.sizes()).map(|(b, s)| { let Num::Value(v) = b.1 else { panic!() }; (s.key, v) }).collect();
        for ((key, v), s) in sizes.iter().zip(kind.sizes()) {
            if ["gap", "module", "teeth"].contains(key) || s.start == 0.0 { assert_eq!(*v, s.start); continue }
            // thirty-seconds of an inch, and never far from what it is in millimeters
            let n = v / 25.4 * 32.0;
            assert!((n - n.round()).abs() < 1e-9 && n > 0.5 && (v / s.start - 1.0).abs() < 0.25, "{kind:?} {key}: {v}");
        }
        // all of them can be made
        let shape = cadkit::shapes::Shape { kind, sizes, text: if kind == Kind::Text { "Text" } else { "" } };
        let solid = shape.make(false, 100.0, solidkit::make::Detail::NORMAL, 1, Some(&font), &solidkit::Job::new()).unwrap();
        assert!(solid.check(&solidkit::Job::new()).unwrap().is_clean(), "{kind:?}");
    }
}

#[test]
fn a_sixteenth_is_read_as_people_write_it() {
    for (mm, inch) in [(25.4 / 16.0, "0.063"), (3.0 * 25.4 / 16.0, "0.188"), (25.4 / 8.0, "0.125"), (25.4, "1"), (-25.4 / 16.0, "-0.063"), (0.0, "0"), (1e-7, "0"), (-1e-7, "0")] {
        assert_eq!(cadkit::leaf::number(mm, true), inch);
        assert_eq!(cadkit::text::number(mm / 25.4), inch);
    }
    assert_eq!((cadkit::leaf::number(0.125, false), cadkit::leaf::number(2.675, false), cadkit::leaf::number(2.674, false)), ("0.13".into(), "2.68".into(), "2.67".into()));
    assert_eq!((cadkit::text::number(0.0004), cadkit::text::number(0.0005), cadkit::text::number(1e12), cadkit::text::number(f64::NAN)), ("0".into(), "0.001".into(), "1000000000000".into(), "?".into()));
}

#[test]
fn a_drawing_in_inches_begins_on_letter() {
    use cadkit::sheet::Paper;
    let s = Session::new(|| {});
    assert_eq!((s.paper(false), s.paper(true)), (Paper::A4, Paper::Letter));
    s.see_inches(true);
    assert_eq!(s.paper(false), Paper::Letter);
    s.arm(Kind::Box);
    wait(&s);
    s.open_sheet(s.paper(false), "PLA", "2026-12-30");
    let l = s.design().leaf.clone().unwrap();
    assert!(l.paper == Paper::Letter && l.third_angle());
}
