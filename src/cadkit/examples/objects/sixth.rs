//! For comparing settings: pieces to break.
use crate::make::*;
use cadkit::design::What;
use cadkit::letters::Font;
use cadkit::shapes::Kind;
use solidkit::{Curve3, Edge, Solid};

pub fn all(f: &Font) -> Vec<Object> {
    vec![break_test(f)]
}

/// Straight along y at this x and z.
fn across_at(x: f64, z: f64) -> impl Fn(&Solid, &Edge) -> bool {
    move |s, e| {
        let (a, b) = (s.positions()[e.corners[0] as usize], s.positions()[e.corners[e.corners.len() - 1] as usize]);
        matches!(e.curve, Curve3::Line) && (a.x - b.x).abs() < 1e-6 && (a.z - b.z).abs() < 1e-6 && (a.x - x).hypot(a.z - z) < 0.05
    }
}

/// Two hooks with the same outline, one lying and one standing, and a bar with a notch. A cord goes through the hole at the top, the handle of a bucket
/// lies in front of the tip: the heavier it gets, the more it bends the stem where that comes out of the arm. How the walls and the filling are made is
/// left to the chosen settings, for they are what is tested.
fn break_test(f: &Font) -> Object {
    let mut o = Object::new(f, "break_test", "Break test", "printer", 17, "Fill a bucket on it until it breaks: what holds more?", &["strength", "strong", "impact", "layers", "infill", "walls", "compare", "settings", "hook", "bucket", "notch", "tough"]);
    o.size("stem", "Thickness", 7.0, 5.0, 10.0, 0.5);
    o.size("reach", "How far out it hangs", 50.0, 35.0, 65.0, 1.0);
    o.follows("arm", "stem + 3");
    o.follows("long", "stem + reach + 6");
    // the middle of the hole; around it is a square on its tip, so that the standing hook needs no support
    o.follows("top", "reach + 8");
    let (stem, arm, top, tip) = (o.value("stem"), o.value("arm"), o.value("top"), 128f64.sqrt());

    // lying: what is up on the hook is to the back here
    let a = o.block(New, ["long / 2", "arm / 2", "0"], "long", "arm", "stem");
    o.block(To(a), ["stem / 2", "top / 2", "0"], "stem", "top", "stem");
    o.turned(Kind::Box, To(a), ["stem / 2", "top", "0"], ["0", "0", "45"], &[("width", "16"), ("depth", "16"), ("height", "stem")]);
    o.block(To(a), ["long - 2.5", "(arm + 6) / 2", "0"], "5", "arm + 6", "stem");
    o.round(a, "4", upright_at(stem, arm));
    for (x, y) in [(0.0, tip), (-tip, 0.0), (tip, 0.0)] { o.round(a, "5", upright_at(stem / 2.0 + x, top + y)); }
    o.drill(a, ["stem / 2", "top", "stem"], "8");

    // standing: the same outline behind the arm of the first one
    o.follows("back", "arm + 12 + stem / 2");
    o.follows("right", "stem + 10");
    let right = o.value("right");
    let b = o.block(New, ["right + long / 2", "back", "0"], "long", "stem", "arm");
    o.block(To(b), ["right + stem / 2", "back", "0"], "stem", "stem", "top");
    o.turned(Kind::Box, To(b), ["right + stem / 2 - 8 * sqrt(0.5)", "back", "top - 8 * sqrt(0.5)"], ["0", "45", "0"], &[("width", "16"), ("depth", "stem"), ("height", "16")]);
    o.block(To(b), ["right + long - 2.5", "back", "0"], "5", "stem", "arm + 6");
    o.round(b, "4", across_at(right + stem, arm));
    for (x, z) in [(0.0, tip), (-tip, 0.0), (tip, 0.0)] { o.round(b, "5", across_at(right + stem / 2.0 + x, top + z)); }
    o.turned(Kind::Cylinder, From(b), ["right + stem / 2", "back + stem / 2 + 1", "top"], ["-90", "0", "0"], &[("diameter", "8"), ("height", "stem + 2")]);

    // the bar: hit from above it lies with the notch down
    o.follows("behind", "back + stem / 2 + 8");
    let c = o.block(New, ["right + 40", "behind + arm / 2", "0"], "80", "arm", "stem + 1");
    o.put(Kind::Hole, From(c), ["right + 40", "behind", "stem + 1"], &[("diameter", "4")]);

    // the same mark on all three
    let words = |o: &mut Object, body: u32, at: [&str; 3], turn: [&str; 3]| { let id = o.turned(Kind::Text, To(body), at, turn, &[("letters", "arm - 3"), ("height", "0.8"), ("room", "18")]); o.design.change(id, |w| if let What::Shape { text, .. } = w { *text = "A".into() }); id };
    let first = words(&mut o, a, ["0.6 * long", "arm / 2", "stem - 0.2"], ["0", "0", "0"]);
    let also = [words(&mut o, b, ["right + 0.6 * long", "back - stem / 2 + 0.2", "arm / 2"], ["90", "0", "0"]), words(&mut o, c, ["right + 12", "behind + arm / 2", "stem + 0.8"], ["0", "0", "0"])];
    o.entry["texts"].as_array_mut().unwrap().push(serde_json::json!({ "step": first, "also": also, "label": "Letter or number", "value": "A", "max": 3 }));
    o
}
