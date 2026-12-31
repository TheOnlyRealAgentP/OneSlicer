//! The three models of the guided examples: one to print as it is, one that needs supports, one that lies better than it stands.

use crate::make::*;
use cadkit::design::{Num, What};
use cadkit::letters::Font;
use cadkit::shapes::Kind;
use solidkit::Vec3;

pub fn all(f: &Font) -> Vec<Object> {
    vec![first_print(f), supports(f), strength(f)]
}

/// A key tag with a rim and three layers as its mark.
fn first_print(f: &Font) -> Object {
    let mut o = Object::new(f, "first_print", "Key tag", "home", 1, "", &[]);
    let b = o.block(New, ["0", "0", "0"], "55", "24", "3.5");
    o.round(b, "8", upright);
    o.bevel(b, "0.7", at_height(3.5));
    o.block(From(b), ["0", "0", "3.5"], "49", "18", "1");
    o.round(b, "5", |s, e| upright(s, e) && e.center.x.abs() < 26.0 && e.center.y.abs() < 11.0);
    o.drill(b, ["-18", "0", "3.5"], "5.5");
    for (y, x, w) in [("-4.6", "5", "30"), ("0", "8", "24"), ("4.6", "5", "30")] { o.put(Kind::Slot, To(b), [x, y, "2.3"], &[("width", w), ("depth", "3"), ("height", "1.2")]); }
    o
}

/// A small shelf for the wall, standing the way it hangs: its board reaches out into the air.
fn supports(f: &Font) -> Object {
    let mut o = Object::new(f, "supports", "Wall shelf", "home", 2, "", &[]);
    let b = o.block(New, ["0", "2", "0"], "34", "4", "41");
    o.round(b, "7", |s, e| along(Vec3::Y)(s, e) && e.center.z > 1.0);
    o.block(To(b), ["0", "12.5", "25"], "34", "25", "4");
    o.round(b, "6", |s, e| upright(s, e) && e.center.y > 20.0);
    // a rim, so nothing rolls off
    o.block(From(b), ["0", "13.3", "29"], "29.6", "18.6", "1.8");
    o.round(b, "3.8", |s, e| upright(s, e) && e.center.y > 20.0 && e.center.x.abs() < 16.0);
    for x in ["-9", "9"] { o.turned(Kind::Hole, From(b), [x, "4", "34.6"], ["-90", "0", "0"], &[("diameter", "4"), ("head", "7.6")]); }
    o
}

/// A hook with a curve. It is made lying, and stands up in the end: the wrong way for its strength.
fn strength(f: &Font) -> Object {
    let mut o = Object::new(f, "strength", "Wall hook", "home", 3, "", &[]);
    let b = o.block(New, ["2.75", "35", "0"], "5.5", "70", "15");
    o.round(b, "2.5", |s, e| upright(s, e) && e.center.x > 1.0);
    // the lower half of a ring, and a round tip
    o.put(Kind::Tube, To(b), ["17.05", "24", "0"], &[("diameter", "34"), ("inner", "23"), ("height", "15")]);
    o.block(From(b), ["22.55", "34", "16"], "34", "20", "17");
    o.block(To(b), ["31.3", "27", "0"], "5.5", "8", "15");
    o.rod(To(b), ["31.3", "31", "0"], "6.4", "15");
    // a rib below the curve, on the side it lies on
    o.turned(Kind::Wedge, To(b), ["11", "11", "2.5"], ["90", "0", "0"], &[("width", "14"), ("depth", "5"), ("height", "10.4")]);
    for y in ["46", "61.5"] { o.turned(Kind::Hole, From(b), ["5.5", y, "7.5"], ["0", "90", "0"], &[("diameter", "4.2"), ("head", "8.4")]); }
    let low = o.solid(b).bounds();
    // up on its lower end
    let zero = || Num::Value(0.0);
    let (c, s) = (low.center(), low.size());
    o.design.add(What::Move { body: b, by: [zero(), zero(), Num::Value(s.y / 2.0 - c.z)], turn: [Num::Value(90.0), zero(), zero()] });
    o
}
