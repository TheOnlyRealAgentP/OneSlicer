//! The second twenty: jar, bolt, bath and kitchen, garden, workshop, printer.

use crate::first::{screw, shell};
use crate::make::*;
use cadkit::design::What;
use cadkit::letters::Font;
use cadkit::shapes::Kind;
use solidkit::Surface;

pub fn all(f: &Font) -> Vec<Object> {
    vec![
        jar(f), bolt_and_nut(f), soap_dish(f), toothbrush_holder(f), funnel(f), planter(f), saucer(f), plant_label(f), drill_holder(f), battery_holder(f), card_holder(f), pegboard_hook(f), hinge(f), clearance_test(f),
        spool_adapter(f), luggage_tag(f), house_number(f), pencil_cup(f), tube_plug(f), flange(f),
    ]
}

/// Words that stay as they are.
fn mark(o: &mut Object, body: u32, at: [&str; 3], words: &str, letters: &str, high: &str) {
    let id = o.put(Kind::Text, To(body), at, &[("letters", letters), ("height", high)]);
    o.design.change(id, |w| if let What::Shape { text, .. } = w { *text = words.into() });
}

fn jar(f: &Font) -> Object {
    let mut o = Object::new(f, "jar", "Jar with screw lid", "kitchen", 11, "Closes with a real thread", &["box", "container", "storage", "can", "thread"]);
    o.size("diameter", "Diameter", 70.0, 40.0, 95.0, 1.0);
    o.size("height", "Height", 60.0, 25.0, 180.0, 1.0);
    o.size("play", "Play of the lid", 0.3, 0.2, 0.5, 0.05);
    let b = o.rod(New, ["0", "0", "0"], "diameter", "height");
    o.hollow(b, "3");
    o.bevel(b, "0.8", |s, e| at_height(0.0)(s, e));
    let r = o.value("diameter") / 2.0;
    let side = o.face(b, |f| matches!(f.surface, Surface::Cylinder { radius, .. } if (radius - r).abs() < 1e-6));
    o.thread(b, side, "diameter", "3", "play", "10.5", false);
    o.put(Kind::Cap, New, ["diameter + 13", "0", "0"], &[("diameter", "diameter"), ("pitch", "3"), ("gap", "play"), ("deep", "9"), ("wall", "3")]);
    o
}

fn bolt_and_nut(f: &Font) -> Object {
    let mut o = Object::new(f, "bolt_and_nut", "Bolt and nut", "blocks", 23, "They fit each other, and from 8 to 14 also bought ones", &["screw", "thread", "metric", "fastener"]);
    o.size("thread", "Thread", 12.0, 8.0, 30.0, 2.0);
    o.size("length", "Length", 35.0, 15.0, 120.0, 1.0);
    o.size("play", "Play", 0.3, 0.1, 0.35, 0.05);
    // 1.25, 1.5 and 1.75 as the standard has them
    o.follows("pitch", "round(0.15 * thread; 0.25)");
    o.put(Kind::Bolt, New, ["0", "0", "0"], &[("diameter", "thread"), ("pitch", "pitch"), ("gap", "play"), ("height", "length")]);
    o.put(Kind::Nut, New, ["2 * thread + 10", "0", "0"], &[("diameter", "thread"), ("pitch", "pitch"), ("gap", "play"), ("height", "0.9 * thread")]);
    o.setting("wall_loops", "4");
    o.setting("sparse_infill_density", "40%");
    o
}

fn soap_dish(f: &Font) -> Object {
    let mut o = Object::new(f, "soap_dish", "Soap dish", "kitchen", 12, "The soap lies on ribs, the water runs out in front", &["bath", "sink", "sponge", "tray"]);
    o.size("width", "Width", 115.0, 80.0, 180.0, 1.0);
    o.size("depth", "Depth", 80.0, 60.0, 140.0, 1.0);
    o.size("height", "Height", 18.0, 12.0, 40.0, 1.0);
    let b = shell(&mut o, ["0", "0", "0"], "width", "depth", "height", "2");
    for k in ["-2", "-1", "0", "1", "2"] { o.block(To(b), [&format!("{k} * (width - 14) / 5"), "3", "1.8"], "3", "depth - 18", "4"); }
    // the gate at the front goes down to the floor
    o.block(From(b), ["0", "-depth / 2", "height + 1"], "0.6 * width", "6", "height - 1");
    o
}

fn toothbrush_holder(f: &Font) -> Object {
    let mut o = Object::new(f, "toothbrush_holder", "Toothbrush holder", "kitchen", 13, "Three brushes, printed upside down, open below", &["bath", "stand", "cup"]);
    o.size("hole", "Hole", 16.0, 10.0, 35.0, 0.5);
    o.size("height", "Height", 80.0, 50.0, 130.0, 1.0);
    o.follows("width", "3 * hole + 46");
    o.follows("depth", "hole + 28");
    let b = o.block(New, ["0", "0", "0"], "width", "depth", "height");
    o.round(b, "8", upright);
    o.bevel(b, "1", at_height(0.0));
    o.hollow(b, "2");
    for k in ["-1", "0", "1"] { o.drill(b, [&format!("{k} * (hole + 12)"), "0", "2"], "hole"); }
    // it stands on this edge: air comes in and water goes out
    for y in ["-depth / 2", "depth / 2"] { o.block(From(b), ["0", y, "height + 1"], "0.4 * width", "12", "5"); }
    o
}

fn funnel(f: &Font) -> Object {
    let mut o = Object::new(f, "funnel", "Funnel", "kitchen", 14, "Stands on its wide rim while it is printed", &["pour", "oil", "bottle", "workshop"]);
    o.size("diameter", "Diameter", 100.0, 50.0, 180.0, 1.0);
    o.size("spout", "Spout", 14.0, 8.0, 36.0, 0.5);
    o.size("length", "Length of the spout", 35.0, 15.0, 80.0, 1.0);
    o.size("wall", "Wall", 1.6, 1.2, 2.0, 0.4);
    // steep enough to be printed and to run empty
    o.follows("cone", "0.55 * (diameter - spout)");
    let b = o.rod(New, ["0", "0", "0"], "diameter", "4");
    o.put(Kind::Cone, To(b), ["0", "0", "4"], &[("diameter", "diameter"), ("top", "spout"), ("height", "cone")]);
    o.put(Kind::Cone, To(b), ["0", "0", "3.8 + cone"], &[("diameter", "spout"), ("top", "0.85 * spout"), ("height", "length")]);
    // a rib lets the air out of the bottle
    o.block(To(b), ["spout / 2", "0", "4 + 0.8 * cone"], "3", "2", "0.2 * cone + 0.7 * length");
    o.rod(From(b), ["0", "0", "4"], "diameter - 2.6 * wall", "5");
    o.put(Kind::Cone, From(b), ["0", "0", "4 + cone"], &[("diameter", "diameter - 2.6 * wall"), ("top", "spout - 2 * wall"), ("height", "cone")]);
    o.put(Kind::Cone, From(b), ["0", "0", "4.8 + cone + length"], &[("diameter", "spout - 2 * wall"), ("top", "0.85 * spout - 2 * wall"), ("height", "length + 1.2")]);
    o
}

fn planter(f: &Font) -> Object {
    let mut o = Object::new(f, "planter", "Planter", "garden", 10, "With holes in the floor, so roots stay healthy", &["pot", "plant", "flower", "herbs"]);
    o.size("diameter", "Diameter", 120.0, 60.0, 200.0, 1.0);
    o.size("height", "Height", 110.0, 50.0, 200.0, 1.0);
    o.size("wall", "Wall", 2.4, 1.6, 4.0, 0.4);
    let b = o.put(Kind::Cone, New, ["0", "0", "0"], &[("diameter", "0.74 * diameter"), ("top", "diameter"), ("height", "height")]);
    o.bevel(b, "0.8", at_height(0.0));
    o.put(Kind::Cone, From(b), ["0", "0", "height"], &[("diameter", "0.74 * diameter - 2 * wall"), ("top", "diameter - 2 * wall"), ("height", "height - wall")]);
    o.drill(b, ["0", "0", "wall"], "0.07 * diameter");
    for a in ["0", "90", "180", "270"] { o.drill(b, [&format!("0.2 * diameter * cos({a})"), &format!("0.2 * diameter * sin({a})"), "wall"], "0.07 * diameter"); }
    o.setting("wall_loops", "3");
    o
}

fn saucer(f: &Font) -> Object {
    let mut o = Object::new(f, "saucer", "Plant saucer", "garden", 11, "Keeps the windowsill dry; the pot stands on ribs", &["pot", "plant", "tray", "planter"]);
    o.size("diameter", "Diameter", 120.0, 60.0, 210.0, 1.0);
    o.size("height", "Height", 16.0, 10.0, 40.0, 1.0);
    o.size("wall", "Wall", 2.0, 1.6, 4.0, 0.4);
    let b = o.rod(New, ["0", "0", "0"], "diameter", "height");
    o.hollow(b, "wall");
    o.bevel(b, "0.8", |s, e| at_height(0.0)(s, e));
    for a in ["0", "90", "180", "270"] { o.turned(Kind::Box, To(b), [&format!("0.24 * diameter * cos({a})"), &format!("0.24 * diameter * sin({a})"), "wall - 0.2"], ["0", "0", a], &[("width", "0.26 * diameter"), ("depth", "3"), ("height", "3.2")]); }
    o.setting("wall_loops", "3");
    o
}

fn plant_label(f: &Font) -> Object {
    let mut o = Object::new(f, "plant_label", "Plant label", "garden", 12, "Says what grows here", &["herbs", "sign", "seed", "bed"]);
    o.size("length", "Length", 130.0, 90.0, 200.0, 1.0);
    o.size("width", "Width", 24.0, 16.0, 50.0, 1.0);
    o.size("thick", "Thickness", 2.4, 1.6, 4.0, 0.2);
    let b = o.block(New, ["0", "0", "0"], "0.55 * length", "width", "thick");
    o.round(b, "5", upright);
    o.block(To(b), ["0.275 * length + 0.225 * length - 4", "0", "0"], "0.45 * length", "10", "thick");
    // its point: a square on its corner
    o.turned(Kind::Box, To(b), ["0.725 * length - 4", "0", "0"], ["0", "0", "45"], &[("width", "10 / sqrt(2)"), ("depth", "10 / sqrt(2)"), ("height", "thick")]);
    o.text(To(b), ["0", "0", "thick - 0.2"], "Basil", "Plant", 16, "0.5 * width", "1", "0.55 * length - 10");
    o.colors(2);
    o
}

fn drill_holder(f: &Font) -> Object {
    let mut o = Object::new(f, "drill_holder", "Drill bit holder", "workshop", 11, "One to ten millimeters, each with its number", &["tool", "bit", "stand", "index"]);
    o.size("height", "Height", 32.0, 20.0, 60.0, 1.0);
    o.size("play", "Play", 0.4, 0.2, 0.8, 0.1);
    let b = o.block(New, ["0", "0", "0"], "112", "26", "height");
    o.round(b, "4", upright);
    o.bevel(b, "0.6", at_height(0.0));
    let mut x = -54.0;
    for k in 1..=10 {
        let d = k as f64;
        x += d / 2.0 + 2.7;
        o.rod(From(b), [&format!("{x:.2}"), "4.5", "height"], &format!("{k} + play"), "height - 3");
        mark(&mut o, b, [&format!("{x:.2}"), "-7.5", "height - 0.2"], &k.to_string(), "4.6", "0.8");
        x += d / 2.0 + 2.7;
    }
    o
}

fn battery_holder(f: &Font) -> Object {
    let mut o = Object::new(f, "battery_holder", "Battery holder", "workshop", 12, "Eight cells: 14.5 mm for AA, 10.5 for AAA", &["cell", "storage", "18650", "rechargeable"]);
    o.size("cell", "Diameter of a cell", 14.5, 10.0, 35.0, 0.1);
    o.size("deep", "Depth", 22.0, 10.0, 50.0, 1.0);
    o.follows("each", "cell + 3");
    let b = o.block(New, ["0", "0", "0"], "4 * each + 2.4", "2 * each + 2.4", "deep + 2");
    o.round(b, "4", upright);
    o.bevel(b, "0.6", at_height(0.0));
    for y in ["-0.5", "0.5"] { for x in ["-1.5", "-0.5", "0.5", "1.5"] {
        let (x, y) = (format!("{x} * each"), format!("{y} * each"));
        o.rod(From(b), [&x, &y, "deep + 2"], "cell + 0.6", "deep");
        // a finger from below pushes it out
        o.drill(b, [&x, &y, "2"], "0.5 * cell");
    } }
    o
}

fn card_holder(f: &Font) -> Object {
    let mut o = Object::new(f, "card_holder", "Memory card holder", "desk", 15, "Eight cards, easy to pick out", &["SD", "camera", "storage", "slot"]);
    o.size("card", "Width of a card", 24.0, 10.0, 60.0, 0.5);
    o.size("thick", "Thickness of a card", 2.1, 0.7, 6.0, 0.1);
    o.size("deep", "Depth", 15.0, 6.0, 40.0, 1.0);
    o.follows("each", "thick + 3.6");
    let b = o.block(New, ["0", "0", "0"], "8 * each + 4", "card + 8", "deep + 3");
    o.round(b, "3", upright);
    o.bevel(b, "0.6", at_height(0.0));
    for k in 0..8 { o.block(From(b), [&format!("{} * each", k as f64 - 3.5), "0", "deep + 3"], "thick + 0.4", "card + 0.7", "deep"); }
    // room for two fingers in the middle
    o.block(From(b), ["0", "0", "deep + 3"], "8 * each - 2", "0.4 * card", "0.45 * deep");
    o
}

fn pegboard_hook(f: &Font) -> Object {
    let mut o = Object::new(f, "pegboard_hook", "Pegboard hook", "workshop", 13, "Tilt it in at the top, then push it flat", &["tool", "wall", "holder", "hanger"]);
    o.size("reach", "Reach", 45.0, 20.0, 100.0, 1.0);
    o.size("width", "Width", 14.0, 9.0, 40.0, 1.0);
    o.size("spacing", "Spacing of the holes", 25.4, 20.0, 40.0, 0.1);
    o.size("hole", "Hole in the board", 6.3, 5.0, 10.0, 0.1);
    o.size("board", "Thickness of the board", 6.0, 2.0, 12.0, 0.5);
    // a square peg goes into a round hole when its corners do
    o.follows("peg", "0.68 * hole");
    let b = o.block(New, ["2.5", "(spacing + 14) / 2", "0"], "5", "spacing + 14", "width");
    o.block(To(b), ["(reach + 7.5) / 2", "2.5", "0"], "reach + 2.5", "5", "width");
    o.block(To(b), ["reach + 6.5", "7.5", "0"], "5", "15", "width");
    let v = o.value("reach") + 4.0;
    o.round(b, "4", upright_at(5.0, 5.0));
    o.round(b, "4", upright_at(v, 5.0));
    o.round(b, "4.5", upright_at(v + 5.0, 0.0));
    o.round(b, "2", move |s, e| upright(s, e) && (e.center.y - 15.0).abs() < 0.05 && e.center.x > 10.0);
    // both pegs lie on the plate, so they are strong along their length
    o.block(To(b), ["0.5 - (board + 1.5) / 2", "7", "0"], "board + 1.5", "peg", "peg");
    o.block(To(b), ["0.5 - (board + 0.9 + peg) / 2", "7 + spacing", "0"], "board + 0.9 + peg", "peg", "peg");
    o.block(To(b), ["-board - 0.4 - peg / 2", "7 + spacing + 3", "0"], "peg", "peg + 6", "peg");
    o.setting("wall_loops", "4");
    o.setting("sparse_infill_density", "30%");
    o
}

fn hinge(f: &Font) -> Object {
    let mut o = Object::new(f, "hinge", "Hinge", "blocks", 24, "Printed together; a nail or a screw is the pin", &["door", "box", "lid", "joint"]);
    o.size("length", "Length", 60.0, 45.0, 140.0, 1.0);
    o.size("leaf", "Width of one leaf", 24.0, 18.0, 60.0, 1.0);
    o.size("pin", "Pin", 3.0, 2.0, 6.0, 0.1);
    o.size("screw", "Screw", 3.5, 2.5, 5.0, 0.1);
    o.follows("r", "pin / 2 + 2.4");
    o.follows("each", "length / 5");
    for (side, own) in [("-1", &[-2.0, 0.0, 2.0][..]), ("1", &[-1.0, 1.0][..])] {
        let b = o.block(New, [&format!("{side} * (r + 0.4 + leaf / 2)"), "0", "0"], "leaf", "length", "3");
        o.round(b, "3", |s, e| upright(s, e) && e.center.x.abs() > 10.0);
        for k in own {
            let y = format!("{k} * each");
            o.block(To(b), [&format!("{side} * (r + 1) / 2"), &y, "0"], "r + 1", "each - 0.4", "3");
            // its foot is a little flat, and lies on the plate
            o.turned(Kind::Cylinder, To(b), ["0", &format!("{y} + (each - 0.4) / 2"), "r - 0.2"], ["90", "0", "0"], &[("diameter", "2 * r"), ("height", "each - 0.4")]);
        }
        o.block(From(b), ["0", "0", "0"], "4 * r", "length + 10", "1");
        o.turned(Kind::Cylinder, From(b), ["0", "-length / 2 - 5", "r - 0.2"], ["90", "0", "0"], &[("diameter", "pin + 0.3"), ("height", "length + 10")]);
        for y in ["-0.3", "0.3"] { screw(&mut o, b, [&format!("{side} * (r + 0.4 + 0.55 * leaf)"), &format!("{y} * length"), "3"], ["0", "0", "0"]); }
    }
    o.setting("wall_loops", "4");
    o
}

fn clearance_test(f: &Font) -> Object {
    let mut o = Object::new(f, "clearance_test", "Clearance test", "printer", 10, "The tightest pin that still turns is your play", &["tolerance", "calibration", "fit", "gap"]);
    o.size("height", "Height", 6.0, 4.0, 15.0, 1.0);
    let b = o.block(New, ["0", "0", "0"], "106", "27", "height");
    o.round(b, "4", upright);
    let gaps = ["0.1", "0.15", "0.2", "0.3", "0.4"];
    for (k, g) in gaps.iter().enumerate() {
        let x = format!("{}", (k as f64 - 2.0) * 20.5);
        o.rod(From(b), [&x, "4", "height + 1"], &format!("13 + 2 * {g}"), "height + 2");
        mark(&mut o, b, [&x, "-8.5", "height - 0.2"], g, "4.6", "0.8");
    }
    for k in 0..5 {
        let x = format!("{}", (k as f64 - 2.0) * 20.5);
        let p = o.rod(New, [&x, "4", "0"], "13", "height");
        // for a screwdriver
        o.block(From(p), [&x, "4", "height"], "9", "2", "2");
    }
    o
}

fn spool_adapter(f: &Font) -> Object {
    let mut o = Object::new(f, "spool_adapter", "Spool adapter", "printer", 11, "Makes a spool with a wide hole fit a thin rod", &["filament", "holder", "reel", "bushing"]);
    o.size("outer", "Hole in the spool", 52.0, 36.0, 100.0, 0.5);
    o.size("rod", "Rod", 20.0, 6.0, 28.0, 0.5);
    o.size("deep", "Depth", 16.0, 6.0, 60.0, 1.0);
    let b = o.rod(New, ["0", "0", "0"], "outer + 8", "3");
    o.rod(To(b), ["0", "0", "2.8"], "outer - 0.5", "deep + 0.2");
    let top = o.value("deep + 3");
    o.bevel(b, "0.8", at_height(top));
    o.drill(b, ["0", "0", "deep + 3"], "rod + 0.5");
    o
}

fn luggage_tag(f: &Font) -> Object {
    let mut o = Object::new(f, "luggage_tag", "Luggage tag", "home", 21, "Two lines and a slot for the strap", &["travel", "suitcase", "bag", "label"]);
    o.size("length", "Length", 90.0, 65.0, 130.0, 1.0);
    o.size("width", "Width", 48.0, 36.0, 80.0, 1.0);
    o.size("thick", "Thickness", 3.0, 2.0, 5.0, 0.2);
    let b = o.block(New, ["0", "0", "0"], "length", "width", "thick");
    o.round(b, "9", upright);
    let t = o.value("thick");
    o.bevel(b, "0.5", move |s, e| at_height(0.0)(s, e) || at_height(t)(s, e));
    o.turned(Kind::Slot, From(b), ["-length / 2 + 8", "0", "thick + 1"], ["0", "0", "90"], &[("width", "24"), ("depth", "5"), ("height", "thick + 2")]);
    o.text(To(b), ["5.5", "0.2 * width", "thick - 0.2"], "Name", "First line", 20, "0.2 * width", "1", "length - 24");
    o.text(To(b), ["5.5", "-0.2 * width", "thick - 0.2"], "Phone", "Second line", 20, "0.2 * width", "1", "length - 24");
    o.colors(2);
    o
}

fn house_number(f: &Font) -> Object {
    let mut o = Object::new(f, "house_number", "House number", "home", 22, "Large figures on a plate with two screws", &["door", "sign", "street", "address"]);
    o.size("width", "Width", 130.0, 70.0, 210.0, 1.0);
    o.size("height", "Height", 150.0, 80.0, 210.0, 1.0);
    o.size("thick", "Thickness", 4.0, 3.0, 8.0, 0.2);
    o.size("screw", "Screw", 4.5, 3.0, 5.0, 0.1);
    let b = o.block(New, ["0", "0", "0"], "width", "height", "thick");
    o.round(b, "8", upright);
    let t = o.value("thick");
    o.bevel(b, "0.8", at_height(t));
    o.text(To(b), ["0", "0", "thick - 0.2"], "24", "Number", 6, "0.54 * height", "3.2", "width - 20");
    for y in ["-1", "1"] { screw(&mut o, b, ["0", &format!("{y} * (height / 2 - 9)"), "thick"], ["0", "0", "0"]); }
    o.colors(2);
    o
}

fn pencil_cup(f: &Font) -> Object {
    let mut o = Object::new(f, "pencil_cup", "Pencil cup", "desk", 16, "Round, with grooves that catch the light", &["pen", "holder", "brush", "desk"]);
    o.size("diameter", "Diameter", 80.0, 55.0, 130.0, 1.0);
    o.size("height", "Height", 100.0, 60.0, 180.0, 1.0);
    let b = o.rod(New, ["0", "0", "0"], "diameter", "height");
    o.hollow(b, "3");
    o.bevel(b, "1", |s, e| at_height(0.0)(s, e));
    // twelve grooves, as deep as half of the wall
    for k in 0..12 { let a = 30 * k + 15; o.rod(From(b), [&format!("(diameter / 2 + 0.06 * diameter - 1.4) * cos({a})"), &format!("(diameter / 2 + 0.06 * diameter - 1.4) * sin({a})"), "height + 1"], "0.12 * diameter", "height + 2"); }
    o.setting("wall_loops", "3");
    o
}

fn tube_plug(f: &Font) -> Object {
    let mut o = Object::new(f, "tube_plug", "Tube plug", "blocks", 25, "Closes the end of a tube and holds by its rings", &["pipe", "cap", "furniture", "end", "repair"]);
    o.size("inside", "Inside of the tube", 20.0, 10.0, 80.0, 0.1);
    o.size("wall", "Wall of the tube", 2.0, 1.0, 6.0, 0.1);
    o.size("length", "Length", 15.0, 9.0, 40.0, 1.0);
    let b = o.rod(New, ["0", "0", "0"], "inside + 2 * wall", "3");
    o.bevel(b, "0.8", at_height(0.0));
    o.rod(To(b), ["0", "0", "2.8"], "inside - 0.6", "length + 0.2");
    // two rings a little wider than the tube: they give way, because the plug is hollow
    for z in ["3 + 0.3 * length", "3 + 0.7 * length"] { o.put(Kind::Cone, To(b), ["0", "0", z], &[("diameter", "inside + 0.5"), ("top", "inside - 0.7"), ("height", "1.6")]); }
    o.rod(From(b), ["0", "0", "3 + length"], "inside - 4.2", "length");
    o
}

fn flange(f: &Font) -> Object {
    let mut o = Object::new(f, "flange", "Flange", "blocks", 26, "Fixes a rod or pipe to a wall or board", &["mount", "pipe", "rod", "curtain", "base"]);
    o.size("diameter", "Diameter", 80.0, 64.0, 180.0, 1.0);
    o.size("bore", "Bore", 22.0, 5.0, 28.0, 0.1);
    o.size("thick", "Thickness", 6.0, 4.0, 15.0, 0.5);
    o.size("collar", "Height of the collar", 16.0, 3.0, 60.0, 1.0);
    o.size("screw", "Screw", 4.5, 3.0, 5.5, 0.1);
    let b = o.rod(New, ["0", "0", "0"], "diameter", "thick");
    let t = o.value("thick");
    o.bevel(b, "0.8", at_height(t));
    o.rod(To(b), ["0", "0", "thick - 0.2"], "bore + 10", "collar + 0.2");
    o.drill(b, ["0", "0", "thick + collar"], "bore");
    // six countersunk holes in the middle between collar and rim
    o.follows("circle", "(diameter + bore + 10) / 4");
    for k in 0..6 { let a = 60 * k; screw(&mut o, b, [&format!("circle * cos({a})"), &format!("circle * sin({a})"), "thick"], ["0", "0", "0"]); }
    o.setting("wall_loops", "4");
    o.setting("sparse_infill_density", "30%");
    o
}
