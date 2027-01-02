//! Writes the makers that are files (`resources/makers/recipes`): questions, and for each way of the answers a design of the design tool.
//! usage: objects --makers OUT_FOLDER

use crate::first::shell;
use crate::make::*;
use cadkit::design::{Design, Op, What};
use cadkit::letters::Font;
use cadkit::shapes::Kind;
use serde_json::{Value, json};
use solidkit::Surface;

fn size(key: &str, name: &str, value: f64, min: f64, max: f64) -> Value {
    json!({ "key": key, "name": name, "section": "Size", "kind": "size", "value": value.to_string(), "min": min, "max": max })
}
fn with(mut v: Value, more: Value) -> Value {
    for (k, x) in more.as_object().unwrap() { v[k] = x.clone() }
    v
}
fn only(lids: &[&str]) -> Value {
    json!([["lid", lids]])
}
const RECTANGLES: [&str; 4] = ["lift", "snap", "hinge", "slide"];

/// A design with these sizes to begin with. The questions ask what has to fit in, or how large it is outside (`measure` 0 or 1);
/// the design is made from the outside, `ow`, `od`, `oh`. `fit` 0, 1, 2: tight, normal, loose.
fn object(f: &Font, high: &str) -> Object {
    let mut o = Object::new(f, "box_lid", "Box with lid", "maker", 0, "", &[]);
    for (k, v) in [("width", 80.0), ("depth", 60.0), ("height", 40.0), ("wall", 1.6), ("thick", 3.0), ("diameter", 70.0)] { o.design.names.push((k.into(), format!("{v} mm"))) }
    o.design.names.push(("measure".into(), "0".into()));
    o.design.names.push(("fit".into(), "1".into()));
    o.follows("inside", "1 - measure");
    o.follows("play", "(0.15 + 0.1 * fit + 0.025 * fit * (fit - 1)) * 1 mm");
    o.follows("plate", "wall + 0.4 mm");
    o.follows("slab", "2.4 mm");
    o.follows("ow", "width + 2 * wall * inside");
    o.follows("od", "depth + 2 * wall * inside");
    o.follows("oh", high);
    o.follows("beside", "ow + 12 mm");
    o.follows("inw", "ow - 2 * wall - 2 * play");
    o.follows("ind", "od - 2 * wall - 2 * play");
    o
}
/// How high the box is: with what is inside, the floor and what of the lid goes in; or the whole closed box without its lid.
const FRAMED: &str = "(height + wall + 5 mm) * inside + (height - plate) * measure";

/// The lid that lies on its outside: a plate, and a frame that goes into the box.
fn frame_lid(o: &mut Object) -> u32 {
    let l = o.block(New, ["beside", "0", "0"], "ow", "od", "plate");
    o.round(l, "wall + 2", upright);
    o.bevel(l, "0.5", at_height(0.0));
    o.block(To(l), ["beside", "0", "plate - 0.2"], "inw", "ind", "5.2");
    let foot = o.value("plate");
    o.round(l, "2 - play", |s, e| upright(s, e) && e.center.z > foot);
    o.block(From(l), ["beside", "0", "plate + 5"], "inw - 3.2", "ind - 3.2", "5");
    l
}
fn outer_box(o: &mut Object) -> u32 {
    shell(o, ["0", "0", "0"], "ow", "od", "oh", "wall")
}

fn lift(f: &Font) -> (Design, Value) {
    let mut o = object(f, FRAMED);
    let b = outer_box(&mut o);
    let l = frame_lid(&mut o);
    (o.design.clone(), parts(b, l))
}
fn parts(box_: u32, lid: u32) -> Value {
    json!([{ "body": box_, "name": "Box", "color": "box_color", "only": "colored" }, { "body": lid, "name": "Lid", "color": "lid_color", "only": "colored" }])
}

/// A low ridge on the two long sides of the frame clicks into a groove in the box.
fn snap(f: &Font) -> (Design, Value) {
    let mut o = object(f, FRAMED);
    o.follows("long", "ow * 0.4");
    let b = outer_box(&mut o);
    let l = frame_lid(&mut o);
    for side in ["-1", "1"] {
        // 0.45 out of the frame: the wall of the frame gives, and it stays
        o.block(To(l), ["beside", &format!("{side} * (ind / 2 + 0.1)"), "plate + 2.4"], "long", "0.7", "1.2");
        o.block(From(b), ["0", &format!("{side} * (ind / 2 + play)"), "oh - 2.3"], "long + 1.5", "0.7", "1.4");
    }
    (o.design.clone(), parts(b, l))
}

/// Knuckles at the back of box and lid; a piece of filament is the pin.
fn hinge(f: &Font) -> (Design, Value) {
    let mut o = object(f, "(height + wall) * inside + (height - plate) * measure");
    o.follows("each", "(ow - 10 mm) / 3");
    o.follows("ax", "od / 2 + 3.2 mm");
    o.follows("az", "oh + plate - 3 mm");
    let b = outer_box(&mut o);
    for k in ["-1", "1"] {
        let x = format!("{k} * each");
        // an arm out of the wall (its top not above the rim, where the lid lies), with a slope below it that prints without support
        o.block(To(b), [&x, "od / 2 + 1.4", "oh - 3"], "each - 0.4", "3.6", "3");
        o.turned(Kind::Cylinder, To(b), [&format!("{x} - (each - 0.4) / 2"), "ax", "az"], ["0", "90", "0"], &[("diameter", "6"), ("height", "each - 0.4")]);
        o.turned(Kind::Wedge, To(b), [&x, "od / 2 + 1.4", "oh - 3"], ["180", "0", "90"], &[("width", "3.6"), ("depth", "each - 0.4"), ("height", "4")]);
    }
    o.turned(Kind::Cylinder, From(b), ["ow / 2", "ax", "az"], ["0", "90", "0"], &[("diameter", "2.1"), ("height", "ow")]);
    // the lid lies beside it on its outside, its knuckle in front
    let l = o.block(New, ["beside", "0", "0"], "ow", "od", "plate");
    o.round(l, "wall + 2", |s, e| upright(s, e) && e.center.y > 0.0);
    o.bevel(l, "0.5", at_height(0.0));
    o.block(To(l), ["beside", "-od / 2 - 1.4", "0"], "each - 0.4", "3.6", "plate");
    o.turned(Kind::Cylinder, To(l), ["beside - (each - 0.4) / 2", "-ax", "3"], ["0", "90", "0"], &[("diameter", "6"), ("height", "each - 0.4")]);
    o.turned(Kind::Cylinder, From(l), ["beside + each", "-ax", "3"], ["0", "90", "0"], &[("diameter", "2.1"), ("height", "2 * each")]);
    (o.design.clone(), parts(b, l))
}

/// A plate with sloped sides slides into grooves under the rim.
fn slide(f: &Font) -> (Design, Value) {
    let mut o = object(f, "(height + thick + slab + play) * inside + height * measure");
    o.design.names.retain(|n| !["ow", "od", "oh", "beside"].contains(&n.0.as_str()));
    o.follows("ow", "width + 2 * thick * inside");
    o.follows("od", "depth + 2 * thick * inside");
    o.follows("oh", "(height + thick + slab + play) * inside + height * measure");
    o.follows("beside", "ow + 12 mm");
    // what the lid is wide and deep: it reaches 1.4 into each side wall and the back wall
    o.follows("lw", "ow - 2 * thick + 2.8 mm");
    o.follows("ld", "od - thick + 1.4 mm");
    let b = shell(&mut o, ["0", "0", "0"], "ow", "od", "oh", "thick");
    // the room of the lid: as the lid, larger by the play, open to the front
    let room = o.block(New, ["0", "-od / 2 + (ld + play) / 2 - 1", "oh - slab - play"], "lw + 2 * play", "ld + play + 2", "slab + play + 1");
    let (top, half) = (o.value("oh + 1"), o.value("lw / 2 + play"));
    // its upper sides slope inward at 45 degrees: the lip that holds the lid
    o.bevel(room, "slab + play", move |s, e| e.corners.iter().all(|c| { let p = s.positions()[*c as usize]; (p.z - top).abs() < 1e-6 && (p.x.abs() - half).abs() < 1e-6 }));
    o.design.add(What::Combine { body: b, with: room, op: Op::Cut });
    let l = o.block(New, ["beside", "0", "0"], "lw", "ld", "slab");
    let (half, at, high) = (o.value("lw / 2"), o.value("beside"), o.value("slab"));
    // the sloped sides (45 degrees, so that both print without support)
    o.bevel(l, "slab - 0.2", move |s, e| e.corners.iter().all(|c| { let p = s.positions()[*c as usize]; (p.z - high).abs() < 1e-6 && ((p.x - at).abs() - half).abs() < 1e-6 }));
    // a hollow for the thumb
    o.rod(From(l), ["beside", "-ld / 2 + 9", "slab"], "12", "1.2");
    (o.design.clone(), parts(b, l))
}

/// Round, with a real thread.
fn jar(o: &mut Object, across: &str, high: &str, wall: &str, deep: &str) -> (u32, u32) {
    let b = o.rod(New, ["0", "0", "0"], across, high);
    o.hollow(b, wall);
    o.bevel(b, "0.8", at_height(0.0));
    let r = o.value(across) / 2.0;
    let side = o.face(b, |f| matches!(f.surface, Surface::Cylinder { radius, .. } if (radius - r).abs() < 1e-6));
    o.thread(b, side, across, "3", "play + 0.05 mm", deep, false);
    let cap = o.put(Kind::Cap, New, [&format!("{across} + 13"), "0", "0"], &[("diameter", across), ("pitch", "3"), ("gap", "play + 0.05 mm"), ("deep", "9"), ("wall", "3")]);
    (b, cap)
}
fn screw(f: &Font) -> (Design, Value) {
    let mut o = object(f, "40");
    o.design.names.retain(|n| n.0 != "oh");
    o.follows("dd", "diameter + 2 * thick * inside");
    o.follows("oh", "(height + thick) * inside + (height - 3 mm) * measure");
    let (b, cap) = jar(&mut o, "dd", "oh", "thick", "10.5");
    (o.design.clone(), parts(b, cap))
}

/// To find the fit of this printer in a few minutes: a plug, and three sockets marked with one, two and three dots.
fn strip(f: &Font) -> (Design, Value) {
    let mut o = object(f, FRAMED);
    let plug = o.block(New, ["-44", "0", "0"], "20", "10", "8");
    let mut named = vec![json!({ "body": plug, "name": "Plug" })];
    for (k, (gap, name)) in [("0.15", "Tight"), ("0.25", "Normal"), ("0.4", "Loose")].iter().enumerate() {
        let x = format!("{}", -14 + 28 * k as i32);
        let s = o.block(New, [&x, "0", "0"], "25", "17", "5");
        o.block(From(s), [&x, "0", "6"], &format!("20 + 2 * {gap}"), &format!("10 + 2 * {gap}"), "7");
        for dot in 0..=k { o.rod(From(s), [&format!("{} + {}", x, 3.0 * (dot as f64 - k as f64 / 2.0)), "7", "5"], "1.6", "1"); }
        named.push(json!({ "body": s, "name": name }));
    }
    (o.design.clone(), Value::Array(named))
}
fn jar_test(f: &Font) -> (Design, Value) {
    let mut o = object(f, "14");
    let (b, cap) = jar(&mut o, "36", "14", "3", "10.5");
    (o.design.clone(), parts(b, cap))
}

pub fn box_lid(f: &Font) -> Value {
    let lids = [("lift", "Sits on top"), ("screw", "Screws on"), ("snap", "Snaps shut"), ("hinge", "On a hinge"), ("slide", "Slides in")];
    let drawings = json!({
        "lift": "M4 12h16v8H4zM3 6h18v3H3z",
        "screw": "M6 11h12v9H6zM5 3h14v5H5zM8 3v5M12 3v5M16 3v5M7 13h10M7 15h10",
        "snap": "M4 11h16v9H4zM3 5h18v3H3zM7 8v5h2M17 8v5h-2",
        "hinge": "M3 13h15v7H3zM18 13L6 4M19 11a2 2 0 1 0 0.1 0",
        "slide": "M3 12h18v8H3zM6 6h13M6 9h13M17 4l4 3.5-4 3.5",
    });
    let off = |lid: &str| json!([["lid", [lid]], ["test", ["off"]]]);
    let variant = |when: Value, (design, parts): (Design, Value)| json!({ "when": when, "design": design, "parts": parts });
    let framed = ["lift", "snap"];
    let says = |lids: &[&str], text: &str, lengths: &[&str]| json!({ "when": [["lid", lids], ["test", ["off"]]], "text": text, "lengths": lengths });
    let inside = "Inside: %1% \u{d7} %2% \u{d7} %3%";
    let outside = "Outside, closed: %1% \u{d7} %2% \u{d7} %3%";
    json!({
        "format": 1, "id": "box_lid", "name": "Lidded box", "line": "Your sizes, and the lid you like: it screws, snaps, slides or swings",
        "words": ["box", "lid", "case", "container", "storage", "screw", "snap", "hinge", "slide", "jar", "gift"],
        "questions": [
            { "key": "lid", "name": "Lid", "section": "Lid", "kind": "choice", "value": "lift", "options": lids, "drawings": drawings },
            { "key": "measure", "name": "Sizes are", "section": "Size", "kind": "choice", "value": "inside", "options": [["inside", "Inside"], ["outside", "Outside"]], "note": "Inside: what has to fit in" },
            with(size("diameter", "Diameter", 70.0, 30.0, 150.0), json!({ "when": only(&["screw"]) })),
            with(size("width", "Width", 80.0, 27.0, 210.0), json!({ "when": only(&RECTANGLES) })),
            with(size("depth", "Depth", 60.0, 27.0, 210.0), json!({ "when": only(&RECTANGLES) })),
            size("height", "Height", 40.0, 16.0, 200.0),
            with(size("wall", "Wall", 1.6, 1.2, 4.0), json!({ "when": only(&["lift", "snap", "hinge"]), "more": true })),
            { "key": "thick", "name": "Wall", "section": "Size", "kind": "size", "value": "3", "min": 2.4, "max": 5, "when": only(&["screw", "slide"]), "more": true },
            { "key": "fit", "name": "Fit", "section": "Fit", "kind": "choice", "value": "normal", "options": [["tight", "Tight"], ["normal", "Normal"], ["loose", "Loose"]], "remember": true, "note": "Kept for this printer" },
            { "key": "test", "name": "Print a fit test instead", "section": "Fit", "kind": "switch", "value": "off", "note": "A few minutes: find the fit of your printer" },
            { "key": "colored", "name": "Lid in another color", "section": "Colors", "kind": "switch", "value": "off", "when": [["test", ["off"]]] },
            { "key": "box_color", "name": "Box", "section": "Colors", "kind": "color", "value": "#E8E8E8", "when": [["colored", ["on"]]] },
            { "key": "lid_color", "name": "Lid color", "section": "Colors", "kind": "color", "value": "#F5C400", "when": [["colored", ["on"]]] },
        ],
        "variants": [
            variant(json!([["lid", ["screw"]], ["test", ["on"]]]), jar_test(f)),
            variant(json!([["test", ["on"]]]), strip(f)),
            variant(off("lift"), lift(f)), variant(off("snap"), snap(f)), variant(off("hinge"), hinge(f)), variant(off("screw"), screw(f)), variant(off("slide"), slide(f)),
        ],
        "says": [
            says(&framed, inside, &["ow - 2 * wall", "od - 2 * wall", "oh - wall - 5 mm"]),
            says(&framed, outside, &["ow", "od", "oh + plate"]),
            says(&["hinge"], inside, &["ow - 2 * wall", "od - 2 * wall", "oh - wall"]),
            says(&["hinge"], outside, &["ow", "od", "oh + plate"]),
            says(&["slide"], inside, &["ow - 2 * thick", "od - 2 * thick", "oh - thick - slab - play"]),
            says(&["slide"], outside, &["ow", "od", "oh"]),
            says(&["screw"], "Inside: %1% wide, %2% high", &["dd - 2 * thick", "oh - thick"]),
            says(&["screw"], "Jar: %1% wide, closed %2% high", &["dd", "oh + 3 mm"]),
            { "when": [["test", ["off"]]], "text": "Play of the lid: %1%", "lengths": ["play"] },
            { "when": [["lid", ["hinge"]], ["test", ["off"]]], "text": "The pin is a piece of 1.75 mm filament, %1% long. Push it through and melt or snip the ends.", "lengths": ["3 * each"],
              "draw": "M8 22h56v18H8zM72 22h56v18H72zM136 22h56v18h-56zM2 31h196M2 27v8M198 27v8M8 40v14h184V40" },
            { "when": [["test", ["on"]], ["lid", ["lift", "snap", "hinge", "slide"]]], "text": "Try the plug in the sockets with one, two and three dots. One dot is tight, two normal, three loose: choose that fit." },
            { "when": [["test", ["on"]], ["lid", ["screw"]]], "text": "Screw the small lid on. Too stiff: choose loose. It rattles: choose tight." },
        ],
        "rules": [
            { "need": ["oh", "16 mm"], "say": "Outside it has to be at least %1% high.", "when": [["lid", ["lift", "snap", "hinge", "slide"]]] },
            { "need": ["ow", "30 mm"], "say": "Outside it has to be at least %1% wide.", "when": [["lid", ["lift", "snap", "hinge", "slide"]]] },
        ],
        "settings": { "enable_support": "0" },
    })
}


/// A design with these sizes in mm, and these counts.
fn plain(f: &Font, sizes: &[(&str, f64)], counts: &[(&str, u32)]) -> Object {
    let mut o = Object::new(f, "maker", "Maker", "maker", 0, "", &[]);
    for (k, v) in sizes { o.design.names.push(((*k).into(), format!("{v} mm"))) }
    for (k, v) in counts { o.design.names.push(((*k).into(), v.to_string())) }
    o
}

/// A name: on a standing wall, flat on a sign, or on a tag with a hole.
pub fn name(f: &Font) -> Value {
    let sizes = [("length", 120.0), ("letters", 20.0), ("thick", 3.0), ("up", 1.5)];
    let words = |o: &mut Object, at: [&str; 3], turn: [&str; 3], high: &str, room: &str| {
        let id = o.turned(Kind::Text, New, at, turn, &[("letters", "letters"), ("height", high), ("room", room)]);
        o.design.change(id, |w| if let What::Shape { text, .. } = w { *text = "Name".into() });
        id
    };
    let plate = |o: &mut Object, w: &str, d: &str| {
        let b = o.block(New, ["0", "0", "0"], w, d, "thick");
        o.round(b, "3", upright);
        b
    };
    let parts = |base: u32, letters: u32| json!([{ "body": base, "name": "Base", "color": "base_color", "only": "colored" }, { "body": letters, "name": "Letters", "color": "letter_color", "only": "colored" }]);
    let variant = |form: &str, design: Design, p: Value, t: u32| json!({ "when": [["form", [form]]], "design": design, "parts": p, "texts": [[t, "words"]] });
    // a wall on a foot: free letters would leave the dot of an i in the air
    let mut o = plain(f, &sizes, &[]);
    o.follows("foot", "letters * 0.6 + 8 mm");
    o.follows("high", "letters * 1.75");
    let b = plate(&mut o, "length", "foot");
    o.block(To(b), ["0", "foot / 2 - 1.5 mm", "thick - 0.1 mm"], "length - 6 mm", "3 mm", "high + 0.1 mm");
    let t = words(&mut o, ["0", "foot / 2 - 3 mm", "thick + letters * 0.85"], ["90", "0", "0"], "up", "length - 12 mm");
    let stand = variant("stand", o.design.clone(), parts(b, t), t);
    let mut o = plain(f, &sizes, &[]);
    o.follows("deep", "letters * 1.5 + 6 mm");
    let b = plate(&mut o, "length", "deep");
    let t = words(&mut o, ["0", "0", "thick"], ["0", "0", "0"], "1.2", "length - 10");
    let sign = variant("sign", o.design.clone(), parts(b, t), t);
    let mut o = plain(f, &sizes, &[]);
    o.follows("deep", "letters * 1.5 + 6 mm");
    let b = plate(&mut o, "length", "deep");
    o.drill(b, ["-length / 2 + 6", "0", "thick"], "4.5");
    let t = words(&mut o, ["5", "0", "thick"], ["0", "0", "0"], "1.2", "length - 20");
    let tag = variant("tag", o.design.clone(), parts(b, t), t);
    json!({
        "format": 1, "id": "name_letters", "name": "Name in 3D letters", "line": "A name that stands, a sign or a tag, in two colors",
        "words": ["name", "letters", "text", "sign", "desk", "gift", "keychain", "tag", "door"],
        "questions": [
            { "key": "words", "name": "Words", "section": "What it says", "kind": "text", "value": "Name", "max": 24 },
            { "key": "form", "name": "Shape", "section": "What it says", "kind": "choice", "value": "stand", "options": [["stand", "Stands up"], ["sign", "Flat sign"], ["tag", "Tag with a hole"]],
              "drawings": { "stand": "M3 18h18v3H3zM5 18V5h14v13M8 14v-4l3 4v-4M14 10h3M14 12h2M14 14h3", "sign": "M3 7h18v10H3zM6 14v-4l3 4v-4M12 10v4M15 10h3M15 12h2M15 14h3", "tag": "M3 7h18v10H3zM6 12a1.5 1.5 0 1 0 0.1 0M11 14v-4l3 4v-4" } },
            size("length", "Length", 120.0, 40.0, 240.0),
            size("letters", "Letter height", 20.0, 8.0, 60.0),
            with(size("up", "Letters stand out", 1.5, 0.6, 5.0), json!({ "when": [["form", ["stand"]]] })),
            with(size("thick", "Base thickness", 3.0, 2.0, 8.0), json!({ "more": true })),
            { "key": "colored", "name": "Two colors", "section": "Colors", "kind": "switch", "value": "on" },
            { "key": "base_color", "name": "Base color", "section": "Colors", "kind": "color", "value": "#202124", "when": [["colored", ["on"]]] },
            { "key": "letter_color", "name": "Letter color", "section": "Colors", "kind": "color", "value": "#F5C400", "when": [["colored", ["on"]]] },
        ],
        "variants": [stand, sign, tag],
        "settings": { "enable_support": "0" },
    })
}

/// Compartments for a drawer that was measured.
pub fn organizer(f: &Font) -> Value {
    let sizes = [("width", 200.0), ("depth", 150.0), ("height", 40.0), ("wall", 1.2)];
    let build = |rows: bool| {
        let mut o = plain(f, &sizes, &[("columns", 3), ("rows", 2)]);
        // a little smaller than the drawer, so that it goes in
        o.follows("w", "width - 1 mm");
        o.follows("d", "depth - 1 mm");
        let b = shell(&mut o, ["0", "0", "0"], "w", "d", "height", "wall");
        o.follows("cell", "(w - wall) / columns");
        let v = o.block(To(b), ["-w / 2 + wall / 2 + cell", "0", "wall / 2"], "wall", "d - wall", "height - wall / 2 - 1");
        o.row(v, "columns - 1", "cell");
        if rows {
            o.follows("line", "(d - wall) / rows");
            let h = o.block(To(b), ["0", "-d / 2 + wall / 2 + line", "wall / 2"], "w - wall", "wall", "height - wall / 2 - 1.5");
            o.grid(h, ["1", "0"], ["rows - 1", "line"]);
        }
        o.design.clone()
    };
    let count = |key: &str, name: &str, value: u32, min: u32, max: u32| json!({ "key": key, "name": name, "section": "Compartments", "kind": "count", "value": value.to_string(), "min": min, "max": max });
    let drawer = json!({ "section": "Your drawer, inside" });
    json!({
        "format": 1, "id": "organizer", "name": "Drawer organizer", "line": "Measure the drawer, choose the compartments",
        "words": ["drawer", "organizer", "compartments", "tray", "storage", "inches", "desk", "kitchen", "tools"],
        "questions": [
            with(size("width", "Width", 200.0, 60.0, 250.0), drawer.clone()),
            with(size("depth", "Depth", 150.0, 60.0, 250.0), drawer.clone()),
            with(size("height", "Height", 40.0, 15.0, 100.0), drawer),
            count("columns", "Columns", 3, 2, 8),
            count("rows", "Rows", 2, 1, 6),
            with(size("wall", "Wall", 1.2, 0.8, 2.4), json!({ "section": "Compartments", "more": true })),
        ],
        "variants": [
            { "when": [["rows", ["1"]]], "design": build(false) },
            { "design": build(true) },
        ],
        "rules": [
            { "need": ["(width - 1 mm - wall) / columns", "wall + 12 mm"], "say": "The columns get narrower than %1%. Choose fewer." },
            { "need": ["(depth - 1 mm - wall) / rows", "wall + 12 mm"], "say": "The rows get narrower than %1%. Choose fewer." },
        ],
        "says": [
            { "text": "The organizer: %1% \u{d7} %2% \u{d7} %3%, a little smaller than the drawer.", "lengths": ["width - 1 mm", "depth - 1 mm", "height"] },
            { "text": "Each compartment: %1% \u{d7} %2%.", "lengths": ["(width - 1 mm - wall) / columns - wall", "(depth - 1 mm - wall) / rows - wall"] },
        ],
        "settings": { "enable_support": "0" },
    })
}

/// The objects of the shelf that are makers too: which one, the maker's name, what it says, and more words it is found by. Their sizes and words are
/// its questions, their design is its design.
pub const FROM_SHELF: [(&str, &str, &str, &[&str]); 13] = [
    ("jar", "Screw-top jar", "A round jar and a lid that screws shut, to your size", &["jar", "lid", "screw", "container", "spice", "storage"]),
    ("name_sign", "Sign with your words", "A desk or house sign in two colors", &["sign", "name", "desk", "door", "house", "plate"]),
    ("coaster", "Coaster to size", "A coaster as wide as your mug needs", &["coaster", "drink", "mug", "cup", "glass", "table"]),
    ("cable_clip", "Cable holder", "Holds a cable of your thickness with one screw", &["cable", "wire", "clip", "holder", "desk"]),
    ("shelf_bracket", "Wall bracket", "A bracket for a shelf, with its screw holes", &["bracket", "shelf", "wall", "support", "screws"]),
    ("phone_stand", "Phone stand to fit", "Type the size of your phone and choose the lean", &["phone", "stand", "holder", "desk", "dock"]),
    ("planter", "Planter to size", "A pot with drain holes", &["planter", "pot", "plant", "garden", "flower"]),
    ("ruler", "Ruler and templates", "A ruler with numbers, as wide and thick as you like", &["ruler", "measure", "template", "scale"]),
    ("dice", "Dice", "A die with pips, as large as you like", &["dice", "die", "game", "cube"]),
    ("hinge", "Hinge to size", "Two leaves and a pin, with screw holes", &["hinge", "door", "box", "joint", "screws"]),
    ("knob", "Knob for a bolt", "A knob that takes a hex bolt", &["knob", "handle", "bolt", "screw", "thumb"]),
    ("hose_adapter", "Hose adapter", "Joins two hoses of different sizes", &["hose", "pipe", "adapter", "reducer", "tube"]),
    ("washer", "Washer to measure", "Hole, width and thickness as you need them", &["washer", "spacer", "shim", "ring", "screw"]),
];

pub fn shelf(o: &mut Object, id: &str, name: &str, line: &str, words: &[&str]) -> Value {
    let (sizes, texts) = (o.entry["sizes"].as_array().cloned().unwrap_or_default(), o.entry["texts"].as_array().cloned().unwrap_or_default());
    let mut questions = Vec::new();
    let mut said = Vec::new();
    for (i, t) in texts.iter().enumerate() {
        let key = format!("words{}", i + 1);
        questions.push(json!({ "key": key, "name": t["label"], "section": "What it says", "kind": "text", "value": t["value"], "max": t["max"] }));
        said.push(json!([t["step"], key]));
    }
    for s in &sizes {
        let (value, unit) = (s["value"].as_f64().unwrap(), s["unit"].as_str());
        let mut q = size(s["name"].as_str().unwrap(), s["label"].as_str().unwrap(), value, s["min"].as_f64().unwrap(), s["max"].as_f64().unwrap());
        q["value"] = cadkit::text::number(value).into();
        match unit {
            Some("") => q["kind"] = "count".into(),
            Some(unit) => { q["kind"] = "slider".into(); q["unit"] = unit.into() }
            None => {}
        }
        questions.push(q);
    }
    // two colors: the body the words are, and the one they are on
    let state = o.state();
    let mut parts = json!([]);
    if state.bodies.len() == 2 && texts.len() >= 1 {
        questions.push(json!({ "key": "colored", "name": "Two colors", "section": "Colors", "kind": "switch", "value": "on" }));
        for (key, label, color, body, part) in [("base_color", "Base color", "#202124", state.bodies[0].id, "Base"), ("letter_color", "Letter color", "#F5C400", state.bodies[1].id, "Letters")] {
            questions.push(json!({ "key": key, "name": label, "section": "Colors", "kind": "color", "value": color, "when": [["colored", ["on"]]] }));
            parts.as_array_mut().unwrap().push(json!({ "body": body, "name": part, "color": key, "only": "colored" }));
        }
    }
    json!({ "format": 1, "id": format!("{id}_maker"), "name": name, "line": line, "words": words, "questions": questions,
        "variants": [{ "design": o.design, "parts": parts, "texts": said }], "settings": o.entry["settings"] })
}

fn colors() -> [Value; 3] {
    [json!({ "key": "colored", "name": "Two colors", "section": "Colors", "kind": "switch", "value": "on" }),
        json!({ "key": "base_color", "name": "Base color", "section": "Colors", "kind": "color", "value": "#C12E1F", "when": [["colored", ["on"]]] }),
        json!({ "key": "letter_color", "name": "Letter color", "section": "Colors", "kind": "color", "value": "#FFFFFF", "when": [["colored", ["on"]]] })]
}
fn two(base: u32, letters: u32) -> Value {
    json!([{ "body": base, "name": "Base", "color": "base_color", "only": "colored" }, { "body": letters, "name": "Letters", "color": "letter_color", "only": "colored" }])
}
fn words_on(o: &mut Object, at: [&str; 3], letters: &str, room: &str, word: &str) -> u32 {
    let id = o.put(Kind::Text, New, at, &[("letters", letters), ("height", "1 mm"), ("room", room)]);
    o.design.change(id, |w| if let What::Shape { text, .. } = w { *text = word.into() });
    id
}
fn words(word: &str) -> Value {
    json!({ "key": "words", "name": "Words", "section": "What it says", "kind": "text", "value": word, "max": 16 })
}

/// A disk with a raised rim, a name and an eye for a ribbon.
pub fn ornament(f: &Font) -> Value {
    let mut o = plain(f, &[("diameter", 70.0), ("letters", 11.0), ("thick", 2.4)], &[]);
    let b = o.rod(New, ["0", "0", "0"], "diameter", "thick + 1 mm");
    o.put(Kind::Hole, From(b), ["0", "0", "thick + 1 mm"], &[("diameter", "diameter - 5 mm"), ("deep", "1 mm")]);
    o.rod(To(b), ["0", "diameter / 2 + 2 mm", "0"], "9 mm", "thick");
    o.drill(b, ["0", "diameter / 2 + 3 mm", "thick"], "3.5 mm");
    let t = words_on(&mut o, ["0", "0", "thick"], "letters", "diameter - 12 mm", "Noel");
    let [a, c, d] = colors();
    json!({ "format": 1, "id": "ornament", "name": "Ornament with a name", "line": "A name in a ring, to hang up", "words": ["ornament", "christmas", "tree", "name", "gift", "hang"],
        "questions": [words("Noel"), size("diameter", "Across", 70.0, 40.0, 120.0), size("letters", "Letter height", 11.0, 6.0, 30.0), with(size("thick", "Thickness", 2.4, 1.6, 5.0), json!({ "more": true })), a, c, d],
        "variants": [{ "design": o.design, "parts": two(b, t), "texts": [[t, "words"]] }], "settings": { "enable_support": "0" } })
}

/// A round or square playing piece with a word.
pub fn token(f: &Font) -> Value {
    let make = |form: &str| {
        let mut o = plain(f, &[("across", 28.0), ("letters", 8.0), ("thick", 3.0)], &[]);
        let b = if form == "round" { o.rod(New, ["0", "0", "0"], "across", "thick") } else { let b = o.block(New, ["0", "0", "0"], "across", "across", "thick"); o.round(b, "3", upright); b };
        let t = words_on(&mut o, ["0", "0", "thick"], "letters", "across - 5 mm", "A1");
        json!({ "when": [["form", [form]]], "design": o.design, "parts": two(b, t), "texts": [[t, "words"]] })
    };
    let [a, c, d] = colors();
    json!({ "format": 1, "id": "token", "name": "Game tokens", "line": "Playing pieces with your own words", "words": ["game", "token", "counter", "piece", "board", "label", "marker"],
        "questions": [words("A1"), { "key": "form", "name": "Shape", "section": "Size", "kind": "choice", "value": "round", "options": [["round", "Round"], ["square", "Square"]] },
            size("across", "Across", 28.0, 14.0, 80.0), size("letters", "Letter height", 8.0, 4.0, 30.0), with(size("thick", "Thickness", 3.0, 1.6, 10.0), json!({ "more": true })), a, c, d],
        "variants": [make("round"), make("square")], "settings": { "enable_support": "0" } })
}

/// A frame for a photo of the size that was measured, and a foot it stands in.
pub fn frame(f: &Font) -> Value {
    let mut o = plain(f, &[("width", 150.0), ("height", 100.0), ("border", 10.0), ("thick", 4.0)], &[]);
    let b = o.block(New, ["0", "0", "0"], "width + 2 * border", "height + 2 * border", "thick");
    o.round(b, "3", upright);
    // the window, and from behind the place the photo lies in
    o.block(From(b), ["0", "0", "thick + 1 mm"], "width - 8 mm", "height - 8 mm", "thick + 2 mm");
    o.block(From(b), ["0", "0", "thick"], "width + 0.8 mm", "height + 0.8 mm", "1.6 mm");
    o.follows("deep", "height * 0.25 + 14 mm");
    let foot = o.block(New, ["0", "-height / 2 - border - deep / 2 - 6 mm", "0"], "width / 2", "deep", "10 mm");
    o.block(From(foot), ["0", "-height / 2 - border - deep / 2 - 6 mm", "10 mm"], "width / 2 + 2 mm", "thick + 0.4 mm", "7 mm");
    json!({ "format": 1, "id": "photo_frame", "name": "Photo frame", "line": "For the size of your photo, with a foot it stands in", "words": ["photo", "picture", "frame", "stand", "gift", "desk"],
        "questions": [with(size("width", "Photo width", 150.0, 50.0, 200.0), json!({ "section": "Your photo" })), with(size("height", "Photo height", 100.0, 50.0, 180.0), json!({ "section": "Your photo" })),
            size("border", "Border", 10.0, 6.0, 30.0), with(size("thick", "Thickness", 4.0, 3.0, 8.0), json!({ "more": true }))],
        "variants": [{ "design": o.design }], "settings": { "enable_support": "0" } })
}
