//! The fourth twenty: for the desk, the workshop, the garden and the printer.

use crate::first::{DOWN, UP, screw, shell};
use crate::make::*;
use cadkit::design::{Op, What};
use cadkit::letters::Font;
use cadkit::many::Many;
use cadkit::shapes::Kind;
use solidkit::{Surface, vec3};

pub fn all(f: &Font) -> Vec<Object> {
    vec![
        s_hook(f), door_sign(f), week_box(f), tube_squeezer(f), sponge_holder(f), desk_hook(f), memory_card_stand(f), set_square(f), protractor(f), circle_template(f), tool_rack(f), stacking_bin(f), broom_clip(f),
        cable_tie_mount(f), wing_nut(f), sorting_tray(f), seed_tray(f), pot_foot(f), nozzle_holder(f), hole_test(f), rod_corner(f),
    ]
}

/// Words cut into a face that looks up, turned by an angle.
fn engrave(o: &mut Object, body: u32, at: [&str; 3], turn: &str, words: &str, letters: &str) {
    let id = o.turned(Kind::Text, From(body), at, ["0", "0", turn], &[("letters", letters), ("height", "0.5")]);
    o.design.change(id, |w| if let What::Shape { text, .. } = w { *text = words.into() });
}

fn s_hook(f: &Font) -> Object {
    let mut o = Object::new(f, "s_hook", "S hook", "home", 29, "Each end is as wide as what it hangs on or carries", &["hang", "rail", "pan", "closet", "plant"]);
    o.size("rod", "Rod above", 25.0, 6.0, 60.0, 1.0);
    o.size("load", "Rod or handle below", 15.0, 6.0, 60.0, 1.0);
    o.size("thick", "Thickness", 5.0, 3.0, 9.0, 0.5);
    o.size("width", "Width", 8.0, 5.0, 20.0, 1.0);
    // so much wider inside that the rod gets in past the tip
    o.follows("up", "0.55 * rod + 0.5");
    o.follows("low", "0.55 * load + 0.5");
    let mut parts = [0; 2];
    for (k, (r, s)) in [("up", "1"), ("low", "-1")].into_iter().enumerate() {
        let y = format!("{s} * ({r} + thick / 2)");
        let b = o.put(Kind::Tube, New, ["0", &y, "0"], &[("diameter", &format!("2 * {r} + 2 * thick")), ("inner", &format!("2 * {r}")), ("height", "width")]);
        // what is open: from the middle of the S a good third around
        let w = format!("3 * ({r} + thick)");
        o.block(From(b), [&format!("-({s}) * {w} / 2"), &format!("{y} - ({s}) * {w} / 2"), "width + 1"], &w, &w, "width + 2");
        o.turned(Kind::Box, From(b), [&format!("-({s}) * {w} * sqrt(0.5)"), &y, "width + 1"], ["0", "0", "45"], &[("width", &w), ("depth", &w), ("height", "width + 2")]);
        o.rod(To(b), [&format!("-({s}) * sqrt(0.5) * ({r} + thick / 2)"), &format!("{y} + ({s}) * sqrt(0.5) * ({r} + thick / 2)"), "0"], "thick", "width");
        parts[k] = b;
    }
    o.design.add(What::Combine { body: parts[0], with: parts[1], op: Op::Join });
    o.setting("wall_loops", "5");
    o.setting("sparse_infill_density", "40%");
    o
}

fn door_sign(f: &Font) -> Object {
    let mut o = Object::new(f, "door_sign", "Door sign", "home", 30, "Hangs on the handle, with two lines of your own", &["hanger", "knob", "do not disturb", "room", "text"]);
    o.size("width", "Width", 90.0, 85.0, 140.0, 1.0);
    o.size("height", "Height", 175.0, 140.0, 210.0, 1.0);
    o.size("handle", "Hole for the handle", 54.0, 30.0, 65.0, 1.0);
    o.size("thick", "Thickness", 2.4, 1.6, 4.0, 0.4);
    let b = o.block(New, ["0", "0", "0"], "width", "height", "thick");
    o.round(b, "8", upright);
    o.follows("eye", "height / 2 - 12 - handle / 2");
    o.drill(b, ["0", "eye", "thick"], "handle");
    o.block(From(b), ["-width / 4 - 1", "eye", "thick + 1"], "width / 2 + 2", "0.42 * handle", "thick + 2");
    o.text(To(b), ["0", "eye - handle / 2 - 24", "thick - 0.2"], "Please", "First line", 16, "18", "0.8", "width - 14");
    o.text(To(b), ["0", "eye - handle / 2 - 50", "thick - 0.2"], "knock", "Second line", 16, "18", "0.8", "width - 14");
    o.colors(2);
    o
}

fn week_box(f: &Font) -> Object {
    let mut o = Object::new(f, "week_box", "Box for the week", "home", 31, "Seven compartments under a lid that slides open day by day", &["pill", "medicine", "vitamins", "travel", "days"]);
    o.size("cell", "Compartment, width", 22.0, 14.0, 27.0, 1.0);
    o.size("deep", "Compartment, depth", 24.0, 16.0, 60.0, 1.0);
    o.size("height", "Compartment, height", 17.0, 10.0, 50.0, 1.0);
    o.size("play", "Play of the lid", 0.25, 0.15, 0.4, 0.05);
    o.follows("long", "7 * cell + 6 * 1.2 + 4");
    o.follows("sill", "height + 1.2");
    o.follows("top", "sill + 2.5 + play");
    let b = o.block(New, ["0", "0", "0"], "long", "deep + 4", "top");
    let c = o.block(From(b), ["-3 * (cell + 1.2)", "0", "sill"], "cell", "deep", "height");
    o.row(c, "7", "cell + 1.2");
    // the way of the lid: open at the right, with a lip on both sides that leans in at 45 degrees
    o.block(From(b), ["2", "0", "top + 1"], "long", "deep", "top - sill + 1");
    for (s, turn) in [("1", "-90"), ("-1", "90")] { o.turned(Kind::Wedge, To(b), ["1", &format!("{s} * (deep / 2 - 0.75)"), "top"], ["180", "0", turn], &[("width", "2.5"), ("depth", "long - 2"), ("height", "2.5")]); }
    // it clicks over this
    o.turned(Kind::Cylinder, To(b), ["long / 2 - 1", "-deep / 2 - 1", "sill - 0.6"], ["-90", "0", "0"], &[("diameter", "2"), ("height", "deep + 2")]);
    // the lid
    o.follows("y", "-(deep + 12)");
    let l = o.block(New, ["1 + play / 2", "y", "0"], "long - 2 - play", "deep - 2 * play", "2.5");
    o.bevel(l, "2", |s, e| at_height(2.5)(s, e) && along(vec3(1.0, 0.0, 0.0))(s, e));
    o.turned(Kind::Cylinder, From(l), ["long / 2 - 1", "y - deep / 2 - 1", "-0.7"], ["90", "0", "0"], &[("diameter", "2.4"), ("height", "deep + 2")]);
    o.block(To(l), ["long / 2 - 5", "y", "2.3"], "2", "0.5 * deep", "1.2");
    for (k, day) in ["S", "M", "T", "W", "T", "F", "S"].into_iter().enumerate() { crate::third::mark(&mut o, l, [&format!("{} * (cell + 1.2) - 0.8", k as i32 - 3), "y", "2.3"], day, "min(0.45 * cell; 0.45 * deep; 11)", "0.6"); }
    o
}

fn tube_squeezer(f: &Font) -> Object {
    let mut o = Object::new(f, "tube_squeezer", "Tube squeezer", "home", 32, "Push it along the tube, and the last bit comes out", &["toothpaste", "bath", "paint", "cream", "press"]);
    o.size("tube", "Width of the tube", 55.0, 25.0, 120.0, 1.0);
    o.size("slot", "Slot", 1.6, 1.0, 3.0, 0.1);
    let b = o.block(New, ["0", "0", "0"], "tube + 17", "slot + 10", "14");
    o.block(From(b), ["0", "0", "15"], "tube + 3", "slot", "16");
    let (x, y) = (o.value("(tube + 17) / 2"), o.value("(slot + 10) / 2"));
    o.round(b, "4", move |s, e| upright_at(x, y)(s, e) || upright_at(-x, y)(s, e) || upright_at(x, -y)(s, e) || upright_at(-x, -y)(s, e));
    // nothing scratches the tube
    o.bevel(b, "0.8", |s, e| at_height(0.0)(s, e) || at_height(14.0)(s, e));
    o.setting("wall_loops", "4");
    o
}

fn sponge_holder(f: &Font) -> Object {
    let mut o = Object::new(f, "sponge_holder", "Sponge holder", "kitchen", 18, "The sponge stands on ribs and dries from all sides", &["sink", "dish", "brush", "cloth", "bath"]);
    o.size("width", "Width", 115.0, 80.0, 200.0, 1.0);
    o.size("depth", "Depth", 48.0, 32.0, 100.0, 1.0);
    o.size("height", "Height", 55.0, 35.0, 100.0, 1.0);
    let b = shell(&mut o, ["0", "0", "0"], "width", "depth", "height", "2");
    o.follows("each", "(width - 14) / 7");
    // the front is lower
    o.block(From(b), ["0", "-depth / 2", "height + 1"], "0.72 * width", "10", "0.5 * height + 1");
    let h = o.value("height / 2");
    o.round(b, "5", move |s, e| at_height(h)(s, e) && along(vec3(0.0, 1.0, 0.0))(s, e));
    let r = o.block(To(b), ["-3 * each", "0", "1.8"], "2.4", "depth - 2", "4.2");
    o.row(r, "7", "each");
    // and the water finds a way out between the ribs, in front and at the back
    let w = o.block(From(b), ["-2.5 * each", "0", "5.5"], "min(8; each - 4)", "depth + 10", "3.5");
    o.row(w, "6", "each");
    o
}

fn desk_hook(f: &Font) -> Object {
    let mut o = Object::new(f, "desk_hook", "Desk hook", "desk", 21, "Lies on the desk and holds a bag under it, without a screw", &["bag", "headphones", "table", "hang", "purse"]);
    o.size("desk", "Thickness of the desk", 25.0, 10.0, 50.0, 0.5);
    o.size("room", "Room below", 38.0, 28.0, 60.0, 1.0);
    o.size("width", "Width", 24.0, 14.0, 50.0, 1.0);
    o.size("thick", "Thickness", 7.0, 5.0, 10.0, 0.5);
    // seen from the side: over the desk, down its edge, and back under it, so that the bag hangs below what holds it
    o.follows("up", "desk + 0.5");
    let b = o.block(New, ["thick / 2", "(up - room) / 2", "0"], "thick", "up + room + 2 * thick", "width");
    o.block(To(b), ["thick / 2 - 32", "up + thick / 2", "0"], "64 + thick", "thick", "width");
    o.block(To(b), ["-13", "-room - thick / 2", "0"], "26 + 2 * thick", "thick", "width");
    o.block(To(b), ["-26 - thick / 2", "-room - thick / 2 + 7", "0"], "thick", "14 + thick", "width");
    let [t, u, r] = ["thick", "up", "room"].map(|n| o.value(n));
    o.round(b, "0.45 * thick", move |s, e| [(t, u + t), (t, -r - t), (-64.0, u + t), (-64.0, u), (-26.0 - t, -r + 14.0), (-26.0, -r + 14.0), (-26.0 - t, -r - t)].iter().any(|p| upright_at(p.0, p.1)(s, e)));
    o.round(b, "3", move |s, e| [(0.0, -r), (-26.0, -r)].iter().any(|p| upright_at(p.0, p.1)(s, e)));
    o.setting("wall_loops", "5");
    o.setting("sparse_infill_density", "35%");
    o
}

fn memory_card_stand(f: &Font) -> Object {
    let mut o = Object::new(f, "memory_card_stand", "Memory card stand", "desk", 22, "A row for large cards and a row for small ones", &["sd", "micro", "camera", "photo", "storage"]);
    o.size("cards", "Cards in a row", 8.0, 2.0, 16.0, 1.0);
    o.unit("");
    o.size("apart", "From card to card", 9.0, 7.0, 12.0, 0.5);
    o.size("play", "Play", 0.5, 0.3, 0.8, 0.1);
    let b = o.block(New, ["0", "0", "0"], "cards * apart + 8", "46", "18");
    o.round(b, "4", upright);
    o.bevel(b, "0.8", at_height(18.0));
    o.bevel(b, "0.5", at_height(0.0));
    let l = o.block(From(b), ["-(cards - 1) / 2 * apart", "-7.2", "18"], "2.1 + play", "24 + play", "15");
    o.row(l, "cards", "apart");
    let m = o.block(From(b), ["-(cards - 1) / 2 * apart", "13.6", "18"], "0.8 + play", "11 + play", "8");
    o.row(m, "cards", "apart");
    o
}

fn set_square(f: &Font) -> Object {
    let mut o = Object::new(f, "set_square", "Set square", "desk", 23, "A right angle, the angle you type, and ten centimeters", &["triangle", "school", "ruler", "geometry", "drawing"]);
    o.size("angle", "Angle at the tip", 45.0, 30.0, 60.0, 1.0);
    o.unit("°");
    o.size("thick", "Thickness", 2.4, 1.6, 4.0, 0.2);
    o.follows("high", "120 * tan(angle)");
    let flat = ["-90", "0", "0"];
    let b = o.turned(Kind::Wedge, New, ["0", "0", "thick / 2"], flat, &[("width", "120"), ("depth", "thick"), ("height", "high")]);
    // the window keeps 16 mm from every side
    o.follows("small", "1 - 32 / (120 + high - 120 / cos(angle))");
    o.turned(Kind::Wedge, From(b), ["-44 + 60 * small", "16 + high * small", "thick / 2"], flat, &[("width", "120 * small"), ("depth", "thick + 2"), ("height", "high * small")]);
    for (count, step, long) in [("100", "1", "4"), ("20", "5", "6"), ("10", "10", "8")] {
        let t = o.block(From(b), [&format!("-60 + {step}"), &format!("{long} / 2 - 0.5"), "thick"], "0.35", &format!("{long} + 1"), "0.6");
        o.row(t, count, step);
    }
    for k in 1..=9 { engrave(&mut o, b, [&format!("{}", k * 10 - 60), "11.5", "thick"], "0", &k.to_string(), "3.6"); }
    o
}

fn protractor(f: &Font) -> Object {
    let mut o = Object::new(f, "protractor", "Protractor", "desk", 24, "Every degree has its line, every ten a number", &["angle", "school", "geometry", "measure", "degrees"]);
    o.size("radius", "Radius", 70.0, 62.0, 105.0, 1.0);
    o.size("thick", "Thickness", 2.4, 1.6, 4.0, 0.2);
    let b = o.rod(New, ["0", "0", "0"], "2 * radius", "thick");
    o.drill(b, ["0", "0", "thick"], "2 * radius - 38");
    o.block(To(b), ["0", "-2", "0"], "2 * radius - 30", "16", "thick");
    o.block(From(b), ["0", "-10 - radius", "thick + 1"], "3 * radius", "2 * radius", "thick + 2");
    // the middle: a small hole with a line to both sides
    o.block(From(b), ["0", "0", "thick"], "2 * radius - 36", "0.35", "0.6");
    o.drill(b, ["0", "0", "thick"], "1.5");
    for (count, long) in [("181", "4"), ("37", "6"), ("19", "8")] {
        let t = o.block(From(b), [&format!("radius - {long} / 2 + 0.5"), "0", "thick"], &format!("{long} + 1"), "0.35", "0.6");
        o.design.add(What::Repeat { of: t, many: Many::Round { count: n(count), angle: n("180"), around: Some([n("0"), n("0")]) } });
    }
    for k in 0..=18 { let a = 10 * k; engrave(&mut o, b, [&format!("(radius - 12) * cos({a})"), &format!("(radius - 12) * sin({a})"), "thick"], &format!("{}", a - 90), &a.to_string(), "3"); }
    o
}

fn circle_template(f: &Font) -> Object {
    let mut o = Object::new(f, "circle_template", "Circle template", "desk", 25, "Twelve circles from 3 to 30 mm to draw along", &["stencil", "school", "drawing", "round", "pencil"]);
    o.size("thick", "Thickness", 1.6, 1.2, 3.0, 0.2);
    o.size("pencil", "Added for the pencil", 0.6, 0.0, 1.5, 0.1);
    let b = o.block(New, ["0", "0", "0"], "144", "76", "thick");
    o.round(b, "5", upright);
    for (y, row) in [(16.0, &[30.0, 25.0, 20.0, 16.0][..]), (-21.0, &[14.0, 12.0, 10.0, 8.0, 6.0, 5.0, 4.0, 3.0][..])] {
        let gap = (132.0 - row.iter().sum::<f64>()) / (row.len() - 1) as f64;
        let mut x = -66.0;
        for d in row {
            let at = cadkit::text::number(((x + d / 2.0) * 10.0_f64).round() / 10.0);
            o.drill(b, [&at, &y.to_string(), "thick"], &format!("{d} + pencil"));
            engrave(&mut o, b, [&at, &format!("{} - pencil / 2", y - d / 2.0 - 4.2), "thick"], "0", &d.to_string(), "3.8");
            x += d + gap;
        }
    }
    o
}

fn tool_rack(f: &Font) -> Object {
    let mut o = Object::new(f, "tool_rack", "Tool rack", "workshop", 15, "For screwdrivers and pliers, with two screws in the wall", &["screwdriver", "holder", "shelf", "wall", "pegboard"]);
    o.size("tools", "Tools", 6.0, 3.0, 8.0, 1.0);
    o.unit("");
    o.size("hole", "Hole", 12.0, 6.0, 20.0, 0.5);
    o.size("height", "Height at the wall", 45.0, 30.0, 80.0, 1.0);
    o.size("screw", "Screw", 4.0, 3.0, 5.0, 0.1);
    o.follows("each", "hole + 6");
    o.follows("long", "tools * each + 8");
    o.follows("out", "hole + 16");
    let b = o.block(New, ["0", "out / 2", "0"], "long", "out", "8");
    o.round(b, "4", |s, e| upright(s, e) && e.center.y < 1.0);
    o.block(To(b), ["0", "out + 2.5", "0"], "long", "5", "height");
    // a rib at each end carries the board
    for x in ["-1", "1"] { o.turned(Kind::Wedge, To(b), [&format!("{x} * (long / 2 - 2)"), "out - (out - 6) / 2 + 0.5", "7.5"], ["0", "0", "-90"], &[("width", "out - 5"), ("depth", "4"), ("height", "height - 10")]); }
    let h = o.drill(b, ["-(tools - 1) / 2 * each", "5 + hole / 2", "8"], "hole");
    o.row(h, "tools", "each");
    for x in ["-1", "1"] { screw(&mut o, b, [&format!("{x} * (long / 2 - 12)"), "out", "0.35 * height + 11"], DOWN); }
    o.setting("wall_loops", "4");
    o.setting("sparse_infill_density", "25%");
    o
}

fn stacking_bin(f: &Font) -> Object {
    let mut o = Object::new(f, "stacking_bin", "Stacking bin", "workshop", 16, "Open in front, and the next one stands firmly on top", &["screws", "parts", "storage", "box", "drawer"]);
    o.size("width", "Width", 90.0, 50.0, 210.0, 1.0);
    o.size("depth", "Depth", 120.0, 60.0, 210.0, 1.0);
    o.size("height", "Height", 60.0, 30.0, 150.0, 1.0);
    let b = o.block(New, ["0", "0", "2"], "width", "depth", "height - 2");
    o.round(b, "4", upright);
    o.bevel(b, "2.3", at_height(2.0));
    // the foot goes into the rim of the bin below, with 0.3 mm of room
    let m = o.block(New, ["0", "0", "0"], "width - 4.6", "depth - 4.6", "3");
    o.round(m, "1.7", upright);
    o.bevel(m, "0.4", at_height(0.0));
    o.design.add(What::Combine { body: b, with: m, op: Op::Join });
    o.block(From(b), ["0", "0", "height"], "width - 4", "depth - 4", "height - 4");
    let (x, y) = (o.value("width / 2 - 2"), o.value("depth / 2 - 2"));
    o.round(b, "2", move |s, e| [(x, y), (-x, y), (x, -y), (-x, -y)].iter().any(|p| upright_at(p.0, p.1)(s, e)));
    o.follows("open", "min(0.55 * height + 2; 0.5 * depth)");
    o.turned(Kind::Wedge, From(b), ["0", "-depth / 2 - 1 + open / 2", "0.45 * height - 1"], ["180", "0", "90"], &[("width", "open"), ("depth", "width + 10"), ("height", "0.55 * height + 2")]);
    o
}

fn broom_clip(f: &Font) -> Object {
    let mut o = Object::new(f, "broom_clip", "Clip for a handle", "workshop", 17, "A broom or a rake clicks in and stays at the wall", &["broom", "tool", "holder", "wall", "garden"]);
    o.size("handle", "Handle", 24.0, 12.0, 38.0, 0.5);
    o.size("width", "Width", 20.0, 12.0, 40.0, 1.0);
    o.size("wall", "Wall", 3.0, 2.4, 4.0, 0.2);
    o.size("screw", "Screw", 4.0, 3.0, 4.5, 0.1);
    o.follows("mid", "5 + handle / 2");
    let b = o.block(New, ["0", "(5 + 0.15 * handle) / 2", "0"], "0.92 * (handle + 2 * wall)", "5 + 0.15 * handle", "width");
    o.rod(To(b), ["0", "mid", "0"], "handle + 2 * wall", "width");
    o.block(From(b), ["0", "-wall", "width + 1"], "2 * handle + 20", "2 * wall", "width + 2");
    o.rod(From(b), ["0", "mid", "width + 1"], "handle + 0.4", "width + 2");
    // open in front, from one lip to the other; they are round and spread the clip when the handle is pushed in
    o.follows("lip", "0.39 * handle + (wall + 1) / 2");
    o.follows("open", "acos(2 * lip / (handle + wall))");
    for (s, turn) in [("1", "open"), ("-1", "-open")] { o.turned(Kind::Box, From(b), [&format!("{s} * 2 * handle * sqrt(0.5) * cos(open + 45)"), "mid + 2 * handle * sqrt(0.5) * sin(open + 45)", "width + 1"], ["0", "0", turn], &[("width", "2 * handle"), ("depth", "2 * handle"), ("height", "width + 2")]); }
    for x in ["-1", "1"] { o.rod(To(b), [&format!("{x} * lip"), "mid + sqrt((handle + wall) * (handle + wall) / 4 - lip * lip)", "0"], "wall + 1", "width"); }
    screw(&mut o, b, ["0", "5", "width / 2"], UP);
    o.setting("wall_loops", "5");
    o
}

fn cable_tie_mount(f: &Font) -> Object {
    let mut o = Object::new(f, "cable_tie_mount", "Mount for cable ties", "workshop", 18, "Two screws, and the tie goes under the cable", &["wire", "zip", "strap", "cord", "wall"]);
    o.size("tie", "Width of the tie", 4.8, 2.4, 9.0, 0.1);
    o.size("screw", "Screw", 3.5, 3.0, 5.0, 0.1);
    o.follows("mid", "tie + 7");
    let b = o.block(New, ["0", "0", "0"], "mid + 4 * screw + 8", "14", "3.2");
    o.round(b, "4", upright);
    o.block(To(b), ["0", "0", "0"], "mid", "14", "7.6");
    o.turned(Kind::Cylinder, From(b), ["mid", "0", "16.6"], ["0", "90", "0"], &[("diameter", "20"), ("height", "2 * mid")]);
    o.block(From(b), ["0", "0", "4.7"], "tie + 0.8", "20", "2.3");
    for x in ["-1", "1"] { screw(&mut o, b, [&format!("{x} * (mid / 2 + screw + 1.5)"), "0", "3.2"], ["0", "0", "0"]); }
    o.setting("wall_loops", "4");
    o
}

fn wing_nut(f: &Font) -> Object {
    let mut o = Object::new(f, "wing_nut", "Wing nut", "workshop", 19, "For the fingers, on printed and on bought metric bolts", &["thread", "metric", "butterfly", "clamp", "fastener"]);
    o.size("thread", "Thread", 8.0, 6.0, 16.0, 2.0);
    o.size("play", "Play", 0.3, 0.1, 0.35, 0.05);
    o.follows("pitch", "round(0.15 * thread; 0.25)");
    // (a fine thread can't give more)
    o.follows("gap", "min(play; 0.27 * pitch)");
    let b = o.put(Kind::Slot, New, ["0", "0", "0"], &[("width", "4.6 * thread + 4"), ("depth", "0.8 * thread + 1"), ("height", "1.1 * thread")]);
    let m = o.rod(New, ["0", "0", "0"], "1.9 * thread + 2", "1.1 * thread");
    let h = o.value("1.1 * thread");
    for p in [b, m] { o.bevel(p, "0.6", move |s, e| at_height(0.0)(s, e) || at_height(h)(s, e)); }
    o.design.add(What::Combine { body: b, with: m, op: Op::Join });
    o.drill(b, ["0", "0", "1.1 * thread"], "thread");
    let r = o.value("thread") / 2.0;
    let side = o.face(b, |f| matches!(f.surface, Surface::Cylinder { radius, .. } if (radius - r).abs() < 1e-6));
    o.thread(b, side, "thread", "pitch", "gap", "0", false);
    o.setting("wall_loops", "4");
    o.setting("sparse_infill_density", "40%");
    o
}

fn sorting_tray(f: &Font) -> Object {
    let mut o = Object::new(f, "sorting_tray", "Sorting tray", "workshop", 20, "As many compartments as you need, for small parts", &["screws", "beads", "parts", "organizer", "grid"]);
    o.size("width", "Width", 180.0, 60.0, 210.0, 1.0);
    o.size("depth", "Depth", 120.0, 60.0, 210.0, 1.0);
    o.size("height", "Height", 20.0, 8.0, 60.0, 1.0);
    o.size("across", "Compartments across", 4.0, 1.0, 8.0, 1.0);
    o.unit("");
    o.size("along", "Compartments deep", 3.0, 1.0, 6.0, 1.0);
    o.unit("");
    cells(&mut o, "width", "depth", "1.6");
    o
}
/// A block with a grid of compartments: `across` and `along` of them.
fn cells(o: &mut Object, w: &str, d: &str, wall: &str) -> u32 {
    let b = o.block(New, ["0", "0", "0"], w, d, "height");
    o.round(b, "2.5", upright);
    o.bevel(b, "0.4", at_height(0.0));
    o.follows("wide", &format!("({w} - 2 * {wall} + 1.2) / across"));
    o.follows("deep", &format!("({d} - 2 * {wall} + 1.2) / along"));
    let c = o.block(From(b), ["-(across - 1) / 2 * wide", "-(along - 1) / 2 * deep", "height"], "wide - 1.2", "deep - 1.2", "height - 1.4");
    o.grid(c, ["across", "wide"], ["along", "deep"]);
    b
}

fn seed_tray(f: &Font) -> Object {
    let mut o = Object::new(f, "seed_tray", "Seed tray", "garden", 15, "The holes let water out and a finger in", &["plants", "seedling", "pot", "grow", "greenhouse"]);
    o.size("across", "Cells across", 4.0, 1.0, 5.0, 1.0);
    o.unit("");
    o.size("along", "Cells deep", 3.0, 1.0, 5.0, 1.0);
    o.unit("");
    o.size("cell", "Width of a cell", 38.0, 25.0, 40.0, 1.0);
    o.size("height", "Height", 50.0, 25.0, 80.0, 1.0);
    let b = cells(&mut o, "across * (cell + 1.2) + 2", "along * (cell + 1.2) + 2", "1.6");
    let h = o.drill(b, ["-(across - 1) / 2 * wide", "-(along - 1) / 2 * deep", "1.4"], "0.4 * cell");
    o.grid(h, ["across", "wide"], ["along", "deep"]);
    o
}

fn pot_foot(f: &Font) -> Object {
    let mut o = Object::new(f, "pot_foot", "Pot feet", "garden", 16, "Three of them lift a pot, so water and air get through", &["planter", "drain", "terrace", "raise", "feet"]);
    o.size("length", "Length", 50.0, 30.0, 100.0, 1.0);
    o.size("width", "Width", 22.0, 15.0, 40.0, 1.0);
    o.size("height", "Height", 15.0, 8.0, 35.0, 1.0);
    let (l, w, h) = (o.value("length / 2"), o.value("width"), o.value("height + 8"));
    for k in [-1.0, 0.0, 1.0] {
        let y = format!("{k} * (width + 6)");
        let b = o.block(New, ["0", &y, "0"], "length", "width", "height");
        o.block(To(b), ["-length / 2 + 3", &y, "0"], "6", "width", "height + 8");
        let m = k * (w + 6.0);
        o.round(b, "2.5", move |s, e| [(-l, m - w / 2.0), (-l, m + w / 2.0), (l, m - w / 2.0), (l, m + w / 2.0)].iter().any(|p| upright_at(p.0, p.1)(s, e)));
        o.bevel(b, "0.8", at_height(h));
    }
    o.setting("wall_loops", "4");
    o.setting("sparse_infill_density", "30%");
    o
}

fn nozzle_holder(f: &Font) -> Object {
    let mut o = Object::new(f, "nozzle_holder", "Nozzle holder", "printer", 14, "Spare nozzles screw in and stand in a row", &["spare", "m6", "thread", "hotend", "tool"]);
    o.size("nozzles", "Nozzles", 6.0, 2.0, 10.0, 1.0);
    o.unit("");
    o.size("apart", "From one to the next", 15.0, 12.0, 20.0, 1.0);
    o.size("play", "Play", 0.25, 0.1, 0.25, 0.05);
    let b = o.block(New, ["0", "0", "0"], "nozzles * apart + 6", "20", "10");
    o.round(b, "4", upright);
    o.bevel(b, "0.8", |s, e| at_height(0.0)(s, e) || at_height(10.0)(s, e));
    let h = o.drill(b, ["-(nozzles - 1) / 2 * apart", "0", "10"], "6");
    let side = o.face(b, |f| matches!(f.surface, Surface::Cylinder { radius, .. } if (radius - 3.0).abs() < 1e-6));
    o.thread(b, side, "6", "1", "play", "0", false);
    o.row(h, "nozzles", "apart");
    o.setting("wall_loops", "4");
    o
}

fn hole_test(f: &Font) -> Object {
    let mut o = Object::new(f, "hole_test", "Hole test", "printer", 15, "Shows how much to add so that holes come out right", &["tolerance", "accuracy", "drill", "calibration", "fit"]);
    o.size("thick", "Thickness", 5.0, 3.0, 12.0, 0.5);
    o.size("extra", "Added to each hole", 0.0, 0.0, 0.5, 0.05);
    let b = o.block(New, ["0", "0", "0"], "116", "26", "thick");
    o.round(b, "3", upright);
    let mut x = -52.0;
    for d in [2, 3, 4, 5, 6, 8, 10, 12] {
        x += f64::from(d) / 2.0;
        o.drill(b, [&x.to_string(), "3.5", "thick"], &format!("{d} + extra"));
        engrave(&mut o, b, [&x.to_string(), "-8", "thick"], "0", &d.to_string(), "4.5");
        x += f64::from(d) / 2.0 + 7.7;
    }
    o
}

fn rod_corner(f: &Font) -> Object {
    let mut o = Object::new(f, "rod_corner", "Corner for rods", "blocks", 29, "Three rods or pipes meet in it at right angles", &["pipe", "dowel", "frame", "connector", "joint"]);
    o.size("rod", "Rod", 12.0, 6.0, 25.0, 0.1);
    o.size("deep", "How far it goes in", 22.0, 12.0, 50.0, 1.0);
    o.size("play", "Play", 0.3, 0.1, 0.6, 0.05);
    // the lying bores have a roof like a drop, so they need no support: the wall is as thick as that takes
    o.follows("side", "1.44 * rod + 4");
    o.follows("r", "(rod + play) / 2");
    let b = o.block(New, ["0", "0", "0"], "side", "side", "side + deep");
    o.block(To(b), ["(side + deep) / 2 - 1", "0", "0"], "deep + 2", "side", "side");
    o.block(To(b), ["0", "(side + deep) / 2 - 1", "0"], "side", "deep + 2", "side");
    o.bevel(b, "0.6", at_height(0.0));
    let bore = [("diameter", "2 * r"), ("height", "deep + 1")];
    o.put(Kind::Cylinder, From(b), ["0", "0", "side + deep + 1"], &bore);
    o.turned(Kind::Cylinder, From(b), ["side / 2 + deep + 1", "0", "side / 2"], ["0", "90", "0"], &bore);
    o.turned(Kind::Cylinder, From(b), ["0", "side / 2 + deep + 1", "side / 2"], ["-90", "0", "0"], &bore);
    o.turned(Kind::Box, From(b), ["side / 2 + (deep + 1) / 2", "-r * sqrt(0.125)", "side / 2 + 3 * r * sqrt(0.125)"], ["45", "0", "0"], &[("width", "deep + 1"), ("depth", "r"), ("height", "r")]);
    o.turned(Kind::Box, From(b), ["r * sqrt(0.125)", "side / 2 + (deep + 1) / 2", "side / 2 + 3 * r * sqrt(0.125)"], ["0", "45", "0"], &[("width", "r"), ("depth", "deep + 1"), ("height", "r")]);
    o.setting("wall_loops", "4");
    o.setting("sparse_infill_density", "30%");
    o
}
