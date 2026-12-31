//! The third twenty: with gears, rows and circles.

use crate::first::{UP, screw};
use crate::make::*;
use cadkit::design::What;
use cadkit::letters::Font;
use cadkit::shapes::Kind;

pub fn all(f: &Font) -> Vec<Object> {
    vec![
        gear_pair(f), key_rack(f), bag_clip(f), hose_adapter(f), curtain_ring(f), pipe_clamp(f), cover_plate(f), hole_plate(f), furniture_foot(f), dice(f), bookmark(f), cable_winder(f), egg_cup(f), scoop(f), dibber(f),
        first_layer_test(f), filament_clip(f), drawer_handle(f), bookend(f), ruler(f),
    ]
}

/// Words that stay as they are.
pub fn mark(o: &mut Object, body: u32, at: [&str; 3], words: &str, letters: &str, high: &str) {
    let id = o.put(Kind::Text, To(body), at, &[("letters", letters), ("height", high)]);
    o.design.change(id, |w| if let What::Shape { text, .. } = w { *text = words.into() });
}

fn gear_pair(f: &Font) -> Object {
    let mut o = Object::new(f, "gear_pair", "Pair of gears", "blocks", 27, "Any two of them with the same tooth size run together", &["wheel", "cog", "drive", "machine", "ratio"]);
    o.size("small", "Teeth of the small one", 16.0, 12.0, 30.0, 1.0);
    o.unit("");
    o.size("large", "Teeth of the large one", 32.0, 12.0, 48.0, 1.0);
    o.unit("");
    o.size("tooth", "Tooth size (module)", 2.0, 1.0, 2.5, 0.25);
    o.size("height", "Height", 8.0, 4.0, 25.0, 1.0);
    o.size("bore", "Bore", 5.0, 2.0, 7.0, 0.1);
    o.size("play", "Play", 0.25, 0.1, 0.5, 0.05);
    let sizes = |teeth: &'static str| [("teeth", teeth), ("module", "tooth"), ("height", "height"), ("bore", "bore"), ("gap", "play")];
    o.put(Kind::Gear, New, ["0", "0", "0"], &sizes("large"));
    o.put(Kind::Gear, New, ["tooth * (small + large + 4) / 2 + 5", "0", "0"], &sizes("small"));
    o.setting("wall_loops", "4");
    o.setting("sparse_infill_density", "40%");
    o
}

fn key_rack(f: &Font) -> Object {
    let mut o = Object::new(f, "key_rack", "Key rack", "home", 23, "A board with pegs, as many as you like", &["hook", "hanger", "wall", "tea towel"]);
    o.size("width", "Width", 190.0, 120.0, 210.0, 1.0);
    o.size("pegs", "Pegs", 5.0, 2.0, 7.0, 1.0);
    o.unit("");
    o.size("height", "Length of the pegs", 28.0, 15.0, 50.0, 1.0);
    o.size("screw", "Screw", 4.0, 3.0, 5.0, 0.1);
    o.follows("each", "(width - 50) / (pegs - 1)");
    let b = o.block(New, ["0", "0", "0"], "width", "34", "5");
    o.round(b, "8", upright);
    o.bevel(b, "0.8", at_height(5.0));
    for x in ["-width / 2 + 10", "width / 2 - 10"] { screw(&mut o, b, [x, "0", "5"], ["0", "0", "0"]); }
    // a peg, and a head on a slope so that it needs no support
    let p = o.rod(To(b), ["-width / 2 + 25", "0", "4.8"], "8", "height + 0.2");
    o.row(p, "pegs", "each");
    let c = o.put(Kind::Cone, To(b), ["-width / 2 + 25", "0", "2.5 + height"], &[("diameter", "8"), ("top", "13"), ("height", "3")]);
    o.row(c, "pegs", "each");
    let h = o.rod(To(b), ["-width / 2 + 25", "0", "5.3 + height"], "13", "2.2");
    o.row(h, "pegs", "each");
    o.setting("wall_loops", "4");
    o
}

fn bag_clip(f: &Font) -> Object {
    let mut o = Object::new(f, "bag_clip", "Bag clip", "kitchen", 15, "Lay the bag over the rod and slide the rail onto it", &["seal", "chips", "coffee", "freezer"]);
    o.size("length", "Length", 120.0, 60.0, 205.0, 1.0);
    o.size("play", "Room for the bag", 0.5, 0.3, 1.0, 0.1);
    // the rail: a tube with an open top, on a foot that carries it while it is printed
    let lying = ["0", "90", "0"];
    let b = o.block(New, ["0", "0", "0"], "length", "11", "4");
    o.turned(Kind::Cylinder, To(b), ["-length / 2", "0", "6.4"], lying, &[("diameter", "12"), ("height", "length")]);
    o.block(From(b), ["0", "0", "0"], "length + 10", "20", "3");
    o.turned(Kind::Cylinder, From(b), ["length / 2 + 1", "0", "6.4"], lying, &[("diameter", "7 + 2 * play"), ("height", "length + 2")]);
    o.block(From(b), ["0", "0", "20"], "length + 10", "4.6", "13.6");
    // the rod, a little longer to hold on to, with a flat side to lie on
    let r = o.turned(Kind::Cylinder, New, ["-length / 2", "20", "3"], lying, &[("diameter", "7"), ("height", "length + 5")]);
    o.block(From(r), ["0", "20", "0"], "length + 20", "10", "3");
    o
}

fn hose_adapter(f: &Font) -> Object {
    let mut o = Object::new(f, "hose_adapter", "Hose adapter", "garden", 13, "Joins two hoses of different widths", &["water", "pipe", "connector", "pump", "vacuum"]);
    o.size("large", "Inside of the wide hose", 25.0, 20.0, 50.0, 0.5);
    o.size("small", "Inside of the thin hose", 13.0, 6.0, 20.0, 0.5);
    o.size("length", "Length on each side", 24.0, 15.0, 50.0, 1.0);
    o.follows("between", "0.6 * (large - small) + 4");
    let b = o.rod(New, ["0", "0", "0"], "large", "length + 3");
    o.put(Kind::Cone, To(b), ["0", "0", "length + 2.8"], &[("diameter", "large"), ("top", "small"), ("height", "between")]);
    o.rod(To(b), ["0", "0", "length + 2.6 + between"], "small", "length");
    // barbs: the hose goes on easily and comes off hard
    for k in ["0.2", "0.5", "0.8"] {
        o.put(Kind::Cone, To(b), ["0", "0", &format!("{k} * length - 1")], &[("diameter", "large"), ("top", "large + 1.6"), ("height", "3")]);
        o.put(Kind::Cone, To(b), ["0", "0", &format!("length + 2.6 + between + {k} * length - 1.5")], &[("diameter", "small + 1.4"), ("top", "small - 0.2"), ("height", "3")]);
    }
    // the bore: wide, a slope, thin
    o.rod(From(b), ["0", "0", "length"], "large - 5", "length + 1");
    o.put(Kind::Cone, From(b), ["0", "0", "length + 1.6 + between"], &[("diameter", "large - 5"), ("top", "small - 3.4"), ("height", "between + 1.7")]);
    o.rod(From(b), ["0", "0", "2 * length + 4 + between"], "small - 3.4", "length + 3");
    o.setting("wall_loops", "4");
    o
}

fn curtain_ring(f: &Font) -> Object {
    let mut o = Object::new(f, "curtain_ring", "Curtain ring", "home", 24, "With an eye for the hook", &["rod", "drape", "shower", "loop"]);
    o.size("inside", "Inside", 34.0, 12.0, 90.0, 0.5);
    o.size("thick", "Thickness", 4.5, 3.0, 8.0, 0.5);
    o.follows("eye", "inside / 2 + thick + 1.6");
    let b = o.rod(New, ["0", "0", "0"], "inside + 2 * thick", "thick");
    let t = o.value("thick");
    o.bevel(b, "0.6", move |s, e| at_height(0.0)(s, e) || at_height(t)(s, e));
    o.rod(To(b), ["0", "eye", "0"], "9", "thick");
    o.drill(b, ["0", "0", "thick"], "inside");
    o.drill(b, ["0", "eye + 0.8", "thick"], "3.6");
    o.setting("wall_loops", "4");
    o
}

fn pipe_clamp(f: &Font) -> Object {
    let mut o = Object::new(f, "pipe_clamp", "Pipe clamp", "workshop", 14, "Holds a pipe or a rod to a wall with two screws", &["tube", "saddle", "cable", "bracket"]);
    o.size("pipe", "Pipe", 22.0, 8.0, 70.0, 0.5);
    o.size("width", "Width", 15.0, 10.0, 40.0, 1.0);
    o.size("thick", "Thickness", 3.6, 2.4, 6.0, 0.4);
    o.size("screw", "Screw", 4.0, 3.0, 5.0, 0.1);
    o.follows("outer", "pipe / 2 + thick");
    // half a millimeter is missing below: that is what presses the pipe on
    let b = o.block(New, ["0", "thick / 2", "0"], "2 * outer + 26", "thick", "width");
    o.rod(To(b), ["0", "pipe / 2 - 0.5", "0"], "2 * outer", "width");
    o.block(To(b), ["0", "(pipe / 2 - 0.5) / 2", "0"], "2 * outer", "pipe / 2 - 0.5", "width");
    o.block(From(b), ["0", "-outer", "width + 1"], "4 * outer + 40", "2 * outer", "width + 2");
    o.rod(From(b), ["0", "pipe / 2 - 0.5", "width + 1"], "pipe", "width + 2");
    o.block(From(b), ["0", "(pipe / 2 - 0.5) / 2 - 1", "width + 1"], "pipe", "pipe / 2 + 1.5", "width + 2");
    for x in ["-outer - 7", "outer + 7"] { screw(&mut o, b, [x, "thick", "width / 2"], UP); }
    o.setting("wall_loops", "4");
    o
}

fn cover_plate(f: &Font) -> Object {
    let mut o = Object::new(f, "cover_plate", "Cover plate", "home", 25, "Closes a hole in the wall or an empty box", &["wall", "blank", "socket", "lid", "repair"]);
    o.size("width", "Width", 82.0, 80.0, 200.0, 1.0);
    o.size("height", "Height", 82.0, 40.0, 200.0, 1.0);
    o.size("thick", "Thickness", 2.4, 1.6, 5.0, 0.4);
    o.size("apart", "Between the screws", 60.0, 30.0, 66.0, 0.1);
    o.size("screw", "Screw", 3.5, 2.5, 4.5, 0.1);
    let b = o.block(New, ["0", "0", "0"], "width", "height", "thick");
    o.round(b, "6", upright);
    let t = o.value("thick");
    o.bevel(b, "1", at_height(t));
    for x in ["-apart / 2", "apart / 2"] { screw(&mut o, b, [x, "0", "thick"], ["0", "0", "0"]); }
    o
}

fn hole_plate(f: &Font) -> Object {
    let mut o = Object::new(f, "hole_plate", "Plate with holes", "blocks", 28, "As many holes as fit, always in the middle", &["mounting", "grid", "perforated", "base", "bracket"]);
    o.size("width", "Width", 100.0, 40.0, 200.0, 1.0);
    o.size("depth", "Depth", 60.0, 40.0, 200.0, 1.0);
    o.size("thick", "Thickness", 4.0, 2.0, 10.0, 0.5);
    o.size("hole", "Hole", 4.3, 2.0, 8.0, 0.1);
    o.size("apart", "Between the holes", 20.0, 14.0, 40.0, 1.0);
    o.follows("across", "floor((width - 16) / apart + 0.001) + 1");
    o.follows("along", "floor((depth - 16) / apart + 0.001) + 1");
    let b = o.block(New, ["0", "0", "0"], "width", "depth", "thick");
    o.round(b, "5", upright);
    let t = o.value("thick");
    o.bevel(b, "0.5", move |s, e| at_height(0.0)(s, e) || at_height(t)(s, e));
    let h = o.drill(b, ["-(across - 1) / 2 * apart", "-(along - 1) / 2 * apart", "thick"], "hole");
    o.grid(h, ["across", "apart"], ["along", "apart"]);
    o.setting("wall_loops", "3");
    o
}

fn furniture_foot(f: &Font) -> Object {
    let mut o = Object::new(f, "furniture_foot", "Furniture foot", "home", 26, "The screw disappears in it", &["chair", "table", "cabinet", "leg", "raise"]);
    o.size("diameter", "Diameter at the floor", 42.0, 30.0, 90.0, 1.0);
    o.size("height", "Height", 22.0, 10.0, 80.0, 1.0);
    o.size("screw", "Screw", 4.5, 3.0, 6.0, 0.1);
    let b = o.put(Kind::Cone, New, ["0", "0", "0"], &[("diameter", "diameter - 8"), ("top", "diameter"), ("height", "height")]);
    let h = o.value("height");
    o.bevel(b, "1", move |s, e| at_height(0.0)(s, e) || at_height(h)(s, e));
    o.put(Kind::Hole, From(b), ["0", "0", "height"], &[("diameter", "screw + 0.3"), ("head", "2.2 * screw + 1"), ("head_deep", "height - 5")]);
    o.setting("wall_loops", "4");
    o.setting("sparse_infill_density", "35%");
    o
}

fn dice(f: &Font) -> Object {
    let mut o = Object::new(f, "dice", "Dice", "home", 27, "Opposite sides add up to seven", &["game", "cube", "toy", "play"]);
    o.size("size", "Size", 18.0, 10.0, 50.0, 1.0);
    let b = o.block(New, ["0", "0", "0"], "size", "size", "size");
    o.round(b, "0.1 * size", |_, _| true);
    let spots: [&[(i32, i32)]; 6] = [&[(0, 0)], &[(-1, -1), (1, 1)], &[(-1, 1), (0, 0), (1, -1)], &[(-1, -1), (-1, 1), (1, -1), (1, 1)], &[(-1, -1), (-1, 1), (1, -1), (1, 1), (0, 0)], &[(-1, -1), (-1, 0), (-1, 1), (1, -1), (1, 0), (1, 1)]];
    let (half, mid) = ("size / 2", "size / 2");
    for (n, turn) in [(6, ["0", "0", "0"]), (1, ["180", "0", "0"]), (2, ["90", "0", "0"]), (5, ["-90", "0", "0"]), (3, ["0", "90", "0"]), (4, ["0", "-90", "0"])] {
        for (u, v) in spots[n - 1] {
            let (a, c) = (format!("{u} * 0.25 * size"), format!("{v} * 0.25 * size"));
            let (up, side) = (format!("{mid} + {c}"), format!("{mid} + {a}"));
            let at: [&str; 3] = match n { 6 => [&a, &c, "size"], 1 => [&a, &c, "0"], 2 => [&a, "-size / 2", &up], 5 => [&a, half, &up], 3 => [half, &c, &side], _ => ["-size / 2", &c, &side] };
            o.turned(Kind::Sphere, From(b), at, turn, &[("diameter", "0.19 * size")]);
        }
    }
    o
}

fn bookmark(f: &Font) -> Object {
    let mut o = Object::new(f, "bookmark", "Bookmark", "desk", 17, "Thin enough for any book, with your word on it", &["book", "read", "school", "gift"]);
    o.size("length", "Length", 140.0, 90.0, 200.0, 1.0);
    o.size("width", "Width", 30.0, 18.0, 60.0, 1.0);
    let b = o.block(New, ["0", "0", "0"], "length", "width", "0.8");
    o.round(b, "6", upright);
    o.drill(b, ["-length / 2 + 7", "0", "0.8"], "4");
    o.text(To(b), ["5", "0", "0.7"], "Read on", "Text", 24, "0.5 * width", "0.5", "length - 26");
    o.colors(2);
    o
}

fn cable_winder(f: &Font) -> Object {
    let mut o = Object::new(f, "cable_winder", "Cable winder", "desk", 18, "For earphones and charging cables on the way", &["travel", "wire", "cord", "organizer"]);
    o.size("length", "Length", 80.0, 50.0, 160.0, 1.0);
    o.size("width", "Width", 45.0, 32.0, 90.0, 1.0);
    o.size("cable", "Cable", 3.5, 1.5, 7.0, 0.5);
    let b = o.block(New, ["0", "0", "0"], "length", "width", "3");
    o.round(b, "6", upright);
    // the waist the cable is wound around
    for y in ["-width / 2", "width / 2"] { o.turned(Kind::Slot, From(b), ["0", y, "4"], ["0", "0", "0"], &[("width", "length - 26"), ("depth", "min(0.36 * width; 0.8 * (length - 26))"), ("height", "5")]); }
    // and a notch at each end that holds the plug side; it is a little tighter than the cable
    for x in ["-1", "1"] {
        o.rod(From(b), [&format!("{x} * (length / 2 - 5)"), "0", "4"], "cable + 0.3", "5");
        o.block(From(b), [&format!("{x} * (length / 2 - 1)"), "0", "4"], "8", "0.75 * cable", "5");
    }
    o
}

fn egg_cup(f: &Font) -> Object {
    let mut o = Object::new(f, "egg_cup", "Egg cup", "kitchen", 16, "Stands firmly and leaves half of the egg to eat", &["breakfast", "holder", "easter", "table"]);
    o.size("egg", "Egg", 44.0, 30.0, 70.0, 1.0);
    o.size("height", "Height", 42.0, 34.0, 90.0, 1.0);
    let b = o.put(Kind::Cone, New, ["0", "0", "0"], &[("diameter", "0.95 * egg"), ("top", "egg + 7"), ("height", "height")]);
    o.bevel(b, "1", at_height(0.0));
    // (its middle is a little above the rim)
    o.put(Kind::Sphere, From(b), ["0", "0", "height + 0.1 * egg"], &[("diameter", "egg + 1")]);
    o.setting("wall_loops", "3");
    o
}

fn scoop(f: &Font) -> Object {
    let mut o = Object::new(f, "scoop", "Measuring scoop", "kitchen", 17, "Holds the volume you type, level with its rim", &["coffee", "powder", "spoon", "ml", "baking"]);
    o.size("volume", "Milliliters", 30.0, 5.0, 250.0, 1.0);
    o.unit("ml");
    o.size("handle", "Handle", 60.0, 30.0, 110.0, 1.0);
    // as wide as high, more or less; what is inside is exact
    o.follows("deep", "6 * sqrt(volume)");
    o.follows("wide", "sqrt(4 * volume * 1000 / (pi * deep))");
    let b = o.rod(New, ["0", "0", "0"], "wide + 4", "deep + 2");
    o.bevel(b, "0.6", at_height(0.0));
    o.block(To(b), ["0.375 * wide + handle / 2", "0", "0"], "wide / 4 + handle", "14", "4");
    o.rod(To(b), ["wide / 2 + handle", "0", "0"], "18", "4");
    o.rod(From(b), ["0", "0", "deep + 2"], "wide", "deep");
    o.drill(b, ["wide / 2 + handle", "0", "4"], "7");
    o
}

fn dibber(f: &Font) -> Object {
    let mut o = Object::new(f, "dibber", "Dibber", "garden", 14, "Makes holes for seeds; a ring every centimeter", &["seed", "bulb", "plant", "tool", "depth"]);
    o.size("diameter", "Diameter", 20.0, 12.0, 40.0, 1.0);
    o.size("length", "Length of the shaft", 100.0, 80.0, 150.0, 1.0);
    let b = o.rod(New, ["0", "0", "0"], "diameter + 14", "18");
    o.follows("tip", "min(diameter; 24)");
    o.bevel(b, "2", |s, e| at_height(0.0)(s, e) || at_height(18.0)(s, e));
    o.rod(To(b), ["0", "0", "17"], "diameter", "length - tip + 1");
    o.put(Kind::Cone, To(b), ["0", "0", "18 + length - tip"], &[("diameter", "diameter"), ("top", "0.25 * diameter"), ("height", "tip")]);
    // rings from the tip on: 3 to 7 cm
    for k in 3..=7 { o.put(Kind::Tube, From(b), ["0", "0", &format!("18 + length - {k} * 10 + 0.5")], &[("diameter", "diameter + 4"), ("inner", "diameter - 1.6"), ("height", "1")]); }
    // room for a thumb is where the shaft leaves the grip
    o.setting("wall_loops", "4");
    o.setting("sparse_infill_density", "30%");
    o
}

fn first_layer_test(f: &Font) -> Object {
    let mut o = Object::new(f, "first_layer_test", "First layer test", "printer", 12, "Five squares show where the plate is too high or low", &["bed", "level", "calibration", "adhesion", "z offset"]);
    o.size("square", "Square", 30.0, 15.0, 45.0, 1.0);
    o.size("apart", "From middle to middle", 75.0, 50.0, 85.0, 1.0);
    o.size("layer", "Height of the layer", 0.2, 0.1, 0.4, 0.05);
    for (x, y) in [("0", "0"), ("-apart", "-apart"), ("apart", "-apart"), ("-apart", "apart"), ("apart", "apart")] { o.block(New, [x, y, "0"], "square", "square", "layer"); }
    o
}

fn filament_clip(f: &Font) -> Object {
    let mut o = Object::new(f, "filament_clip", "Filament clip", "printer", 13, "Sits on the rim of a spool and holds the loose end", &["spool", "end", "tangle", "holder"]);
    o.size("rim", "Rim of the spool", 4.0, 1.5, 10.0, 0.1);
    o.size("filament", "Filament", 1.75, 1.75, 2.85, 0.05);
    o.size("width", "Width", 9.0, 7.0, 20.0, 1.0);
    // seen from the side: an arch over the rim, a little narrower at its ends
    let b = o.block(New, ["0", "9", "0"], "rim + 6", "18", "width");
    o.block(From(b), ["0", "6.5", "width + 1"], "rim", "15", "width + 2");
    for x in ["-1", "1"] { o.rod(To(b), [&format!("{x} * (rim / 2 + 0.6)"), "1.4", "0"], "2.4", "width"); }
    // the end goes through here, in a gentle curve around the arch
    o.turned(Kind::Cylinder, From(b), ["rim / 2 + 4", "16.2", "width / 2"], ["0", "90", "0"], &[("diameter", "filament + 0.5"), ("height", "rim + 8")]);
    o
}

fn drawer_handle(f: &Font) -> Object {
    let mut o = Object::new(f, "drawer_handle", "Drawer handle", "home", 28, "Two screws from behind; the spacing is up to you", &["pull", "cabinet", "door", "kitchen", "grip"]);
    o.size("apart", "Between the screws", 96.0, 50.0, 170.0, 0.5);
    o.size("reach", "Room for the fingers", 24.0, 18.0, 45.0, 1.0);
    o.size("width", "Width", 14.0, 10.0, 25.0, 1.0);
    o.size("screw", "Screw", 4.0, 3.0, 5.0, 0.1);
    let b = o.block(New, ["0", "reach + 5", "0"], "apart + 14", "10", "width");
    for x in ["-apart / 2", "apart / 2"] { o.block(To(b), [x, "(reach + 1) / 2", "0"], "14", "reach + 1", "width"); }
    let (x, y) = (o.value("apart / 2 + 7"), o.value("reach"));
    let i = x - 14.0;
    o.round(b, "8", move |s, e| upright_at(x, y + 10.0)(s, e) || upright_at(-x, y + 10.0)(s, e));
    o.round(b, "6", move |s, e| upright_at(i, y)(s, e) || upright_at(-i, y)(s, e));
    // the screws cut their own thread
    for x in ["-apart / 2", "apart / 2"] { o.turned(Kind::Cylinder, From(b), [x, "0", "width / 2"], ["90", "0", "0"], &[("diameter", "0.85 * screw"), ("height", "15")]); }
    o.setting("wall_loops", "4");
    o.setting("sparse_infill_density", "35%");
    o
}

fn bookend(f: &Font) -> Object {
    let mut o = Object::new(f, "bookend", "Bookend", "desk", 19, "Its foot goes under the books, so it can't fall over", &["book", "shelf", "stand", "library"]);
    o.size("height", "Height", 140.0, 90.0, 200.0, 1.0);
    o.size("foot", "Foot under the books", 95.0, 70.0, 165.0, 1.0);
    o.size("width", "Width", 90.0, 50.0, 180.0, 1.0);
    // printed on its side: a thin foot, a wall, and a rib behind the wall that lies on the plate
    o.follows("behind", "0.22 * height");
    let b = o.block(New, ["(foot - behind) / 2", "1.5", "0"], "foot + behind", "3", "width");
    o.block(To(b), ["-2", "height / 2", "0"], "4", "height", "width");
    let (h, l, k) = (o.value("height"), o.value("foot"), -o.value("behind"));
    o.round(b, "1.4", move |s, e| upright_at(0.0, h)(s, e) || upright_at(-4.0, h)(s, e) || upright_at(l, 3.0)(s, e) || upright_at(k, 3.0)(s, e));
    o.turned(Kind::Wedge, To(b), ["-behind / 2 - 1", "2.8", "1.6"], ["90", "0", "180"], &[("width", "behind - 2"), ("depth", "3.2"), ("height", "0.7 * height")]);
    o
}

fn ruler(f: &Font) -> Object {
    let mut o = Object::new(f, "ruler", "Ruler", "desk", 20, "Fifteen centimeters, with a hole to hang it up", &["measure", "school", "scale", "mm"]);
    o.size("width", "Width", 30.0, 22.0, 50.0, 1.0);
    o.size("thick", "Thickness", 2.6, 2.0, 4.0, 0.2);
    let b = o.block(New, ["0", "0", "0"], "164", "width", "thick");
    o.round(b, "3", upright);
    // lines cut in: millimeters, and longer ones every five and ten
    for (count, step, long) in [("151", "1", "4"), ("31", "5", "6"), ("16", "10", "8")] {
        let t = o.block(From(b), ["-75", &format!("width / 2 - {long} / 2 + 0.5"), "thick"], "0.35", &format!("{long} + 1"), "0.6");
        o.row(t, count, step);
    }
    for k in 0..=15 { mark(&mut o, b, [&format!("{}", k * 10 - 75), "width / 2 - 11.5", "thick - 0.2"], &k.to_string(), "3.6", "0.8"); }
    o.drill(b, ["76", "-width / 2 + 6", "thick"], "5");
    o
}
