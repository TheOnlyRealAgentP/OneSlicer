//! The first twenty: boxes, stands, hooks, brackets, small things.

use crate::make::*;
use cadkit::letters::Font;
use cadkit::shapes::Kind;

pub fn all(f: &Font) -> Vec<Object> {
    vec![
        open_box(f), box_with_lid(f), tray(f), drawer_divider(f), desk_organizer(f), phone_stand(f), tablet_stand(f), cable_clip(f), cable_comb(f), wall_hook(f), coat_hook(f), shelf_bracket(f), corner_bracket(f), spacer(f),
        washer(f), knob(f), door_stop(f), key_tag(f), name_sign(f), coaster(f),
    ]
}

/// A box with round corners that is hollow: its inner corners have 2 mm at any wall.
pub fn shell(o: &mut Object, at: [&str; 3], w: &str, d: &str, h: &str, wall: &str) -> u32 {
    let b = o.block(New, at, w, d, h);
    o.round(b, &format!("{wall} + 2"), upright);
    o.hollow(b, wall);
    // the first layer spreads a little: a small slope keeps the foot in size
    o.bevel(b, "0.5", at_height(0.0));
    b
}

fn open_box(f: &Font) -> Object {
    let mut o = Object::new(f, "box", "Box", "blocks", 10, "A plain box, open on top", &["storage", "container", "case"]);
    o.size("width", "Width", 80.0, 20.0, 210.0, 1.0);
    o.size("depth", "Depth", 60.0, 20.0, 210.0, 1.0);
    o.size("height", "Height", 40.0, 8.0, 200.0, 1.0);
    o.size("wall", "Wall", 1.6, 0.8, 4.0, 0.4);
    shell(&mut o, ["0", "0", "0"], "width", "depth", "height", "wall");
    o
}

fn box_with_lid(f: &Font) -> Object {
    let mut o = Object::new(f, "box_with_lid", "Box with lid", "blocks", 11, "The lid sits in the box and lifts off", &["storage", "container", "case", "cover"]);
    o.size("width", "Width", 80.0, 30.0, 100.0, 1.0);
    o.size("depth", "Depth", 60.0, 30.0, 200.0, 1.0);
    o.size("height", "Height", 40.0, 12.0, 200.0, 1.0);
    o.size("wall", "Wall", 1.6, 1.2, 3.2, 0.4);
    o.size("play", "Play of the lid", 0.25, 0.1, 0.6, 0.05);
    o.follows("plate", "wall + 0.4");
    o.follows("beside", "width + 8");
    shell(&mut o, ["0", "0", "0"], "width", "depth", "height", "wall");
    // the lid lies on its outside: a plate, and a frame that goes into the box
    let l = o.block(New, ["beside", "0", "0"], "width", "depth", "plate");
    o.round(l, "wall + 2", upright);
    o.bevel(l, "0.5", at_height(0.0));
    let (inner_w, inner_d) = ("width - 2 * wall - 2 * play", "depth - 2 * wall - 2 * play");
    o.block(To(l), ["beside", "0", "plate - 0.2"], inner_w, inner_d, "5.2");
    let foot = o.value("plate");
    o.round(l, "2 - play", |s, e| upright(s, e) && e.center.z > foot);
    let frame = |v: &str| format!("{v} - 3.2");
    o.block(From(l), ["beside", "0", "plate + 5"], &frame(inner_w), &frame(inner_d), "5");
    // it finds its way into the box
    let (x, w, d, top) = (o.value("beside"), o.value(inner_w), o.value(inner_d), o.value("plate + 5"));
    o.bevel(l, "0.6", move |s, e| at_height(top)(s, e) && e.corners.iter().all(|c| { let p = s.positions()[*c as usize]; (p.x - x).abs() > w / 2.0 - 1.9 + 0.35 || p.y.abs() > d / 2.0 - 1.9 + 0.35 }) && e.corners.iter().any(|c| { let p = s.positions()[*c as usize]; (p.x - x).abs() > w / 2.0 - 0.01 || p.y.abs() > d / 2.0 - 0.01 }));
    o
}

fn tray(f: &Font) -> Object {
    let mut o = Object::new(f, "tray", "Tray", "home", 12, "Keys, coins and small things in one place", &["valet", "bowl", "dish", "storage"]);
    o.size("width", "Width", 180.0, 80.0, 210.0, 1.0);
    o.size("depth", "Depth", 120.0, 60.0, 210.0, 1.0);
    o.size("height", "Height", 22.0, 12.0, 60.0, 1.0);
    o.size("wall", "Wall", 2.0, 1.2, 4.0, 0.4);
    let b = o.block(New, ["0", "0", "0"], "width", "depth", "height");
    o.round(b, "14", upright);
    o.hollow(b, "wall");
    // round inside at the floor: coins come out easily, and so does dust
    let floor = o.value("wall");
    o.round(b, "4", at_height(floor));
    o.bevel(b, "1", at_height(0.0));
    o
}

fn drawer_divider(f: &Font) -> Object {
    let mut o = Object::new(f, "drawer_divider", "Drawer divider", "home", 13, "Four compartments, as wide as you like", &["insert", "organizer", "kitchen", "cutlery"]);
    o.size("width", "Width", 150.0, 95.0, 210.0, 1.0);
    o.size("depth", "Depth", 100.0, 65.0, 210.0, 1.0);
    o.size("height", "Height", 45.0, 20.0, 120.0, 1.0);
    o.size("left", "Left column", 50.0, 20.0, 65.0, 1.0);
    o.size("front", "Front row", 35.0, 20.0, 40.0, 1.0);
    o.size("wall", "Wall", 1.2, 0.8, 2.4, 0.4);
    let b = shell(&mut o, ["0", "0", "0"], "width", "depth", "height", "wall");
    // both walls end inside of the outer ones, a little lower
    o.block(To(b), ["-width / 2 + left + 1.5 * wall", "0", "wall / 2"], "wall", "depth - wall", "height - wall / 2 - 2");
    o.block(To(b), ["0", "-depth / 2 + front + 1.5 * wall", "wall / 2"], "width - wall", "wall", "height - wall / 2 - 3");
    o
}

fn desk_organizer(f: &Font) -> Object {
    let mut o = Object::new(f, "desk_organizer", "Desk organizer", "desk", 10, "Pens at the back, small things in front", &["pen", "pencil", "holder", "storage"]);
    o.size("width", "Width", 140.0, 100.0, 200.0, 1.0);
    o.size("depth", "Depth", 90.0, 75.0, 150.0, 1.0);
    o.size("height", "Height", 95.0, 70.0, 140.0, 1.0);
    o.size("front", "Height in front", 40.0, 20.0, 60.0, 1.0);
    o.size("wall", "Wall", 2.0, 1.2, 3.2, 0.4);
    o.follows("step", "round(depth * 0.45; 1)");
    let b = o.block(New, ["0", "0", "0"], "width", "depth", "height");
    // (as much rounder than the compartments as the wall is thick)
    o.round(b, "wall + 2.5", upright);
    o.bevel(b, "0.6", at_height(0.0));
    // the front half is lower
    o.block(From(b), ["0", "-depth / 2 + step / 2 - 5", "height + 1"], "width + 10", "step + 10", "height + 1 - front");
    o.follows("third", "(width - 4 * wall) / 3");
    o.follows("back", "depth - step - 2 * wall");
    for k in ["-1", "0", "1"] { o.block(From(b), [&format!("{k} * (third + wall)"), "depth / 2 - wall - back / 2", "height + 1"], "third", "back", "height + 1 - wall"); }
    // in front one small and one wide compartment
    o.block(From(b), ["-width / 2 + wall + third / 2", "-depth / 2 + wall + (step - wall) / 2", "front + 1"], "third", "step - wall", "front + 1 - wall");
    o.block(From(b), ["-width / 2 + 2 * wall + third + (2 * third + wall) / 2", "-depth / 2 + wall + (step - wall) / 2", "front + 1"], "2 * third + wall", "step - wall", "front + 1 - wall");
    let (w, d) = (o.value("width"), o.value("depth"));
    o.round(b, "2.5", move |s, e| upright(s, e) && e.center.x.abs() < w / 2.0 - 1.0 && e.center.y.abs() < d / 2.0 - 1.0 && e.corners.iter().all(|c| s.positions()[*c as usize].z > 1.0));
    o
}

/// Seen from the side and printed like that: a base with two feet, a lip, a leaning back and a strut behind it.
fn stand(o: &mut Object, thick: f64) {
    o.follows("thick", &format!("{thick}"));
    o.follows("foot", "5");
    // where the back starts, and where its upper end is
    o.follows("start", "5 + room + thick / 2 / sin(angle)");
    o.follows("top_x", "start + back * cos(angle)");
    o.follows("top_y", "foot + thick / 2 + back * sin(angle)");
    o.follows("base", "top_x + 28");
    let b = o.block(New, ["base / 2", "foot + thick / 2", "0"], "base", "thick", "width");
    o.block(To(b), ["6", "(foot + thick / 2) / 2", "0"], "12", "foot + thick / 2", "width");
    o.block(To(b), ["base - 6", "(foot + thick / 2) / 2", "0"], "12", "foot + thick / 2", "width");
    // the lip in front of the device
    o.block(To(b), ["2.5", "foot + (thick + lip) / 2", "0"], "5", "thick + lip", "width");
    o.bar(To(b), ["start", "foot + thick / 2"], ["top_x", "top_y"], "thick", "width");
    // what fingers and the device touch is round
    let (tx, ty, a, t, l) = (o.value("top_x"), o.value("top_y"), o.value("angle").to_radians(), thick, o.value("foot + thick + lip"));
    o.round(b, "thick * 0.4", move |s, e| upright(s, e) && ((e.center.x - tx + t / 2.0 * a.sin()).hypot(e.center.y - ty - t / 2.0 * a.cos()) < 0.05 || (e.center.x - tx - t / 2.0 * a.sin()).hypot(e.center.y - ty + t / 2.0 * a.cos()) < 0.05));
    o.round(b, "2", move |s, e| upright(s, e) && (e.center.y - l).abs() < 0.05);
    o.bar(To(b), ["start + 0.6 * back * cos(angle)", "foot + thick / 2 + 0.6 * back * sin(angle)"], ["base - 5", "foot + thick / 2"], "thick * 0.8", "width");
    // the plug of a cable goes down behind the lip and the cable away under the base
    o.turned(Kind::Slot, From(b), ["5 + room / 2", "foot + thick + 1", "width / 2"], ["-90", "90", "0"], &[("width", "min(28; width - 16)"), ("depth", "min(room - 1; 12)"), ("height", "thick + 2")]);
    o.setting("wall_loops", "4");
}
fn phone_stand(f: &Font) -> Object {
    let mut o = Object::new(f, "phone_stand", "Phone stand", "desk", 11, "Stands firmly, with room for the charging cable", &["mobile", "holder", "dock", "charger"]);
    o.size("width", "Width", 70.0, 40.0, 120.0, 1.0);
    o.size("back", "Length of the back", 105.0, 70.0, 140.0, 1.0);
    o.size("room", "Room for the phone", 14.0, 9.0, 25.0, 0.5);
    o.size("lip", "Height of the lip", 10.0, 5.0, 20.0, 1.0);
    o.size("angle", "Angle", 68.0, 55.0, 75.0, 1.0);
    o.unit("°");
    stand(&mut o, 5.0);
    o
}
fn tablet_stand(f: &Font) -> Object {
    let mut o = Object::new(f, "tablet_stand", "Tablet stand", "desk", 12, "For a tablet, a cookbook or notes", &["holder", "dock", "book", "recipe"]);
    o.size("width", "Width", 100.0, 70.0, 200.0, 1.0);
    o.size("back", "Length of the back", 150.0, 100.0, 180.0, 1.0);
    o.size("room", "Room for the tablet", 16.0, 9.0, 30.0, 0.5);
    o.size("lip", "Height of the lip", 14.0, 6.0, 25.0, 1.0);
    o.size("angle", "Angle", 65.0, 55.0, 75.0, 1.0);
    o.unit("°");
    stand(&mut o, 6.0);
    o
}

/// A hole for a countersunk screw through a leg that stands upright in the print. `turn`: where the head is.
pub fn screw(o: &mut Object, body: u32, at: [&str; 3], turn: [&str; 3]) {
    o.turned(Kind::Hole, From(body), at, turn, &[("diameter", "screw"), ("head", "2 * screw")]);
}
/// The head looks to the right, down, up.
pub const RIGHT: [&str; 3] = ["0", "90", "0"];
pub const DOWN: [&str; 3] = ["90", "0", "0"];
pub const UP: [&str; 3] = ["-90", "0", "0"];

fn cable_clip(f: &Font) -> Object {
    let mut o = Object::new(f, "cable_clip", "Cable clip", "desk", 13, "Holds a cable to a desk or wall with one screw", &["wire", "cord", "holder"]);
    o.size("cable", "Cable", 6.0, 3.0, 20.0, 0.5);
    o.size("width", "Width", 10.0, 9.0, 30.0, 1.0);
    o.size("wall", "Wall", 1.8, 1.2, 3.0, 0.2);
    o.size("screw", "Screw", 3.5, 2.5, 4.0, 0.1);
    o.follows("outer", "cable / 2 + wall");
    o.follows("middle", "2 + outer");
    let b = o.put(Kind::Tube, New, ["0", "middle", "0"], &[("diameter", "2 * outer"), ("inner", "cable"), ("height", "width")]);
    o.block(To(b), ["7", "1.3", "0"], "2 * outer + 14", "2.6", "width");
    // three quarters of the cable are held; it snaps in from above
    o.block(From(b), ["0", "middle + (outer + 1) / 2", "width + 1"], "0.72 * cable", "outer + 1", "width + 2");
    // round noses, so the cable is not scratched
    o.follows("nose", "0.36 * cable + 0.6 * wall");
    for x in ["-nose", "nose"] { o.rod(To(b), [x, "middle + sqrt((cable / 2 + wall / 2) * (cable / 2 + wall / 2) - nose * nose)", "0"], "1.25 * wall", "width"); }
    screw(&mut o, b, ["outer + 7", "2.6", "width / 2"], UP);
    o
}

fn cable_comb(f: &Font) -> Object {
    let mut o = Object::new(f, "cable_comb", "Cable comb", "desk", 14, "Five cables side by side at the edge of the desk", &["wire", "cord", "charger", "holder"]);
    o.size("cable", "Cable", 5.0, 3.0, 12.0, 0.5);
    o.size("width", "Depth", 10.0, 9.0, 30.0, 1.0);
    o.size("screw", "Screw", 3.5, 2.5, 4.0, 0.1);
    o.follows("each", "cable + 4");
    o.follows("high", "cable * 1.25 + 5");
    let b = o.block(New, ["0", "high / 2", "0"], "5 * each + 2", "high", "width");
    o.block(To(b), ["0", "1.6", "0"], "5 * each + 26", "3.2", "width");
    for k in ["-2", "-1", "0", "1", "2"] {
        let x = format!("{k} * each");
        o.rod(From(b), [&x, "4 + cable / 2", "width + 1"], "cable + 0.3", "width + 2");
        o.block(From(b), [&x, "4 + cable / 2 + (high - 3 - cable / 2) / 2", "width + 1"], "0.75 * cable", "high - 3 - cable / 2", "width + 2");
        // a wide entry: a square standing on its corner
        o.turned(Kind::Box, From(b), [&x, "high", "width + 1"], ["0", "0", "45"], &[("width", "(0.75 * cable + 2.4) / sqrt(2)"), ("depth", "(0.75 * cable + 2.4) / sqrt(2)"), ("height", "width + 2")]);
    }
    for x in ["-(2.5 * each + 7)", "2.5 * each + 7"] { screw(&mut o, b, [x, "3.2", "width / 2"], UP); }
    o
}

fn wall_hook(f: &Font) -> Object {
    let mut o = Object::new(f, "wall_hook", "Wall hook", "home", 14, "For bags, headphones or tools, with two screws", &["hanger", "bag", "headphones", "tool"]);
    o.size("height", "Height", 70.0, 65.0, 140.0, 1.0);
    o.size("reach", "Reach", 35.0, 20.0, 70.0, 1.0);
    o.size("width", "Width", 18.0, 14.0, 40.0, 1.0);
    o.size("thick", "Thickness", 6.0, 4.0, 10.0, 0.5);
    o.size("screw", "Screw", 4.5, 3.0, 6.0, 0.1);
    let b = o.block(New, ["thick / 2", "height / 2", "0"], "thick", "height", "width");
    o.block(To(b), ["(thick / 2 + thick + reach) / 2", "20 + thick / 2", "0"], "reach + thick / 2", "thick", "width");
    o.block(To(b), ["reach + thick / 2", "20 + (thick + 13) / 2", "0"], "thick", "thick + 13", "width");
    let v = |o: &Object, f: &str| o.value(f);
    let (t, x) = (v(&o, "thick"), v(&o, "reach + thick"));
    // strong where the hook leaves the plate, round where things hang
    o.round(b, "5", upright_at(t, 20.0 + t));
    o.round(b, "4", upright_at(t, 20.0));
    o.round(b, "min(5; reach - thick - 6)", upright_at(x - t, 20.0 + t));
    o.round(b, "thick * 0.9", upright_at(x, 20.0));
    o.round(b, "thick * 0.4", move |s, e| upright(s, e) && (e.center.y - 33.0 - t).abs() < 0.05 && e.center.x > t + 1.0);
    let h = o.value("height");
    o.round(b, "1.5", move |s, e| upright_at(t, 0.0)(s, e) || upright_at(t, h)(s, e));
    screw(&mut o, b, ["thick", "9", "width / 2"], RIGHT);
    screw(&mut o, b, ["thick", "height - 9", "width / 2"], RIGHT);
    o.setting("wall_loops", "4");
    o.setting("sparse_infill_density", "25%");
    o
}

fn coat_hook(f: &Font) -> Object {
    let mut o = Object::new(f, "coat_hook", "Coat hook", "home", 15, "A long hook for coats and a short one below", &["jacket", "hanger", "hat", "wardrobe"]);
    o.size("height", "Height", 115.0, 95.0, 170.0, 1.0);
    o.size("reach", "Reach", 55.0, 35.0, 80.0, 1.0);
    o.size("width", "Width", 22.0, 14.0, 40.0, 1.0);
    o.size("thick", "Thickness", 7.0, 5.0, 10.0, 0.5);
    o.size("screw", "Screw", 4.5, 3.0, 6.0, 0.1);
    o.follows("rise", "min(0.5 * reach; 0.25 * height)");
    let b = o.block(New, ["thick / 2", "height / 2", "0"], "thick", "height", "width");
    // the long one rises, with a round end that is kind to collars
    o.bar(To(b), ["thick / 2", "height / 2"], ["thick + reach", "height / 2 + rise"], "thick", "width");
    o.rod(To(b), ["thick + reach", "height / 2 + rise", "0"], "1.7 * thick", "width");
    // the short one
    o.block(To(b), ["(thick / 2 + 1.5 * thick + 18) / 2", "15 + thick / 2", "0"], "thick + 18", "thick", "width");
    o.block(To(b), ["thick + 18", "15 + (thick + 9) / 2", "0"], "thick", "thick + 9", "width");
    let t = o.value("thick");
    o.round(b, "4", upright_at(t, 15.0 + t));
    o.round(b, "4", upright_at(0.5 * t + 18.0, 15.0 + t));
    o.round(b, "thick * 0.9", upright_at(1.5 * t + 18.0, 15.0));
    o.round(b, "thick * 0.4", move |s, e| upright(s, e) && (e.center.y - 24.0 - t).abs() < 0.05 && e.center.x > t + 1.0);
    screw(&mut o, b, ["thick", "7.5", "width / 2"], RIGHT);
    screw(&mut o, b, ["thick", "height - 9", "width / 2"], RIGHT);
    o.setting("wall_loops", "4");
    o.setting("sparse_infill_density", "25%");
    o
}

/// Two legs and a web that lies on the plate: nothing hangs in the air, and every screw can be reached.
fn angle(o: &mut Object, web: &str, holes: &[(&str, &str)]) {
    let b = o.block(New, ["thick / 2", "down / 2", "0"], "thick", "down", "width");
    o.block(To(b), ["out / 2", "down - thick / 2", "0"], "out", "thick", "width");
    o.follows("web", web);
    o.turned(Kind::Wedge, To(b), ["thick / 2 + 0.4 * out", "down - thick / 2", "web / 2"], ["90", "0", "0"], &[("width", "0.8 * out"), ("depth", "web"), ("height", "0.8 * down - thick / 2")]);
    o.follows("free", "web + (width - web) / 2");
    for (y, x) in holes {
        screw(o, b, ["thick", y, "free"], RIGHT);
        screw(o, b, [x, "down - thick", "free"], DOWN);
    }
    let (t, d, x) = (o.value("thick"), o.value("down"), o.value("out"));
    o.round(b, "thick * 0.4", move |s, e| upright_at(t, 0.0)(s, e) || upright_at(x, d - t)(s, e));
    o.setting("wall_loops", "4");
    o.setting("sparse_infill_density", "30%");
}
fn shelf_bracket(f: &Font) -> Object {
    let mut o = Object::new(f, "shelf_bracket", "Shelf bracket", "home", 16, "Carries a small shelf, four screws", &["angle", "support", "board", "wall"]);
    o.size("out", "Along the shelf", 100.0, 60.0, 200.0, 1.0);
    o.size("down", "Along the wall", 120.0, 60.0, 200.0, 1.0);
    o.size("width", "Width", 25.0, 18.0, 40.0, 1.0);
    o.size("thick", "Thickness", 6.0, 4.0, 10.0, 0.5);
    o.size("screw", "Screw", 4.5, 3.0, 6.0, 0.1);
    angle(&mut o, "4", &[("down * 0.08 + 3", "out * 0.92 - 3"), ("down * 0.55", "out * 0.5")]);
    o
}
fn corner_bracket(f: &Font) -> Object {
    let mut o = Object::new(f, "corner_bracket", "Corner bracket", "blocks", 20, "Joins two boards at a right angle", &["angle", "furniture", "support", "repair"]);
    o.size("out", "One side", 40.0, 25.0, 90.0, 1.0);
    o.size("down", "Other side", 40.0, 25.0, 90.0, 1.0);
    o.size("width", "Width", 18.0, 14.0, 40.0, 1.0);
    o.size("thick", "Thickness", 4.0, 2.4, 6.0, 0.4);
    o.size("screw", "Screw", 4.0, 2.5, 5.0, 0.1);
    angle(&mut o, "3", &[("down * 0.4", "out * 0.6")]);
    o
}

fn spacer(f: &Font) -> Object {
    let mut o = Object::new(f, "spacer", "Spacer", "blocks", 21, "A sleeve between two parts, for a screw through it", &["standoff", "sleeve", "bushing", "distance"]);
    o.size("hole", "Hole", 5.3, 3.0, 40.0, 0.1);
    o.size("wall", "Wall", 3.0, 1.6, 15.0, 0.2);
    o.size("height", "Height", 10.0, 1.2, 100.0, 0.2);
    let b = o.put(Kind::Tube, New, ["0", "0", "0"], &[("diameter", "hole + 2 * wall"), ("inner", "hole"), ("height", "height")]);
    let h = o.value("height");
    o.bevel(b, "min(0.4; wall / 6)", move |s, e| at_height(0.0)(s, e) || at_height(h)(s, e));
    o.setting("wall_loops", "4");
    o
}
fn washer(f: &Font) -> Object {
    let mut o = Object::new(f, "washer", "Washer", "blocks", 22, "Spreads the force of a screw, or fills a gap", &["ring", "shim", "disc"]);
    o.size("hole", "Hole", 5.3, 2.0, 60.0, 0.1);
    o.size("ring", "Width of the ring", 5.0, 2.0, 40.0, 0.5);
    o.size("thick", "Thickness", 1.6, 0.4, 10.0, 0.2);
    o.put(Kind::Tube, New, ["0", "0", "0"], &[("diameter", "hole + 2 * ring"), ("inner", "hole"), ("height", "thick")]);
    o.setting("sparse_infill_density", "100%");
    o
}

/// Six sides, sunk in from the top: three blocks turned by 60 degrees have exactly this outline together.
fn hexagon(o: &mut Object, body: u32, at: [&str; 3], flats: &str, deep: &str) {
    let side = format!("({flats}) / sqrt(3)");
    for a in ["0", "60", "120"] { o.turned(Kind::Box, From(body), at, ["0", "0", a], &[("width", &side), ("depth", flats), ("height", deep)]); }
}
fn knob(f: &Font) -> Object {
    let mut o = Object::new(f, "knob", "Knob", "workshop", 10, "Turns a bolt by hand: drop in its head or a nut", &["handle", "grip", "screw", "jig", "bolt"]);
    o.size("diameter", "Diameter", 42.0, 36.0, 80.0, 1.0);
    o.size("height", "Height", 18.0, 13.0, 40.0, 1.0);
    o.size("bolt", "Bolt M", 8.0, 4.0, 12.0, 1.0);
    let b = o.rod(New, ["0", "0", "0"], "diameter", "height");
    let h = o.value("height");
    o.bevel(b, "1.2", at_height(0.0));
    o.round(b, "2.5", at_height(h));
    // six hollows for the fingers
    for k in 0..6 { let a = 60 * k + 30; o.rod(From(b), [&format!("0.57 * diameter * cos({a})"), &format!("0.57 * diameter * sin({a})"), "height + 1"], "0.3 * diameter", "height + 2"); }
    // M4 to M12 have wrenches of 7, 8, 10, 13, 16 or 17, 18 or 19
    hexagon(&mut o, b, ["0", "0", "height"], "1.5 * bolt + 1.4", "0.7 * bolt + 0.6");
    o.drill(b, ["0", "0", "height"], "bolt + 0.5");
    o.setting("wall_loops", "4");
    o
}

fn door_stop(f: &Font) -> Object {
    let mut o = Object::new(f, "door_stop", "Door stop", "home", 17, "A wedge with grooves for a rubber band, so it stays", &["wedge", "door", "holder"]);
    o.size("length", "Length", 110.0, 70.0, 180.0, 1.0);
    o.size("width", "Width", 40.0, 25.0, 80.0, 1.0);
    o.size("height", "Height", 28.0, 15.0, 45.0, 1.0);
    o.follows("slope", "atan((height - 3) / length)");
    let b = o.block(New, ["0", "0", "0"], "length", "width", "3");
    o.put(Kind::Wedge, To(b), ["0", "0", "3"], &[("width", "length"), ("depth", "width"), ("height", "height - 3")]);
    // the grooves: above along the slope, below across
    o.turned(Kind::Box, From(b), ["-0.1 * length", "0", "3 + 0.6 * (height - 3)"], ["0", "slope", "0"], &[("width", "9"), ("depth", "width + 10"), ("height", "1.4")]);
    o.block(From(b), ["-0.1 * length", "0", "1.2"], "9", "width + 10", "4");
    // and one to hang it up
    o.drill(b, ["-length / 2 + 10", "0", "height"], "6");
    o.setting("wall_loops", "4");
    o.setting("sparse_infill_density", "25%");
    o
}

fn key_tag(f: &Font) -> Object {
    let mut o = Object::new(f, "key_tag", "Key tag", "home", 18, "Your word on a tag for the key ring", &["keychain", "label", "name", "ring"]);
    o.size("length", "Length", 55.0, 35.0, 120.0, 1.0);
    o.size("width", "Width", 22.0, 14.0, 60.0, 1.0);
    o.size("thick", "Thickness", 3.0, 2.0, 6.0, 0.2);
    let b = o.block(New, ["0", "0", "0"], "length", "width", "thick");
    o.round(b, "min(0.3 * width; 0.25 * length)", upright);
    let t = o.value("thick");
    o.bevel(b, "0.5", move |s, e| at_height(0.0)(s, e) || at_height(t)(s, e));
    o.drill(b, ["-length / 2 + 6.5", "0", "thick"], "5");
    o.text(To(b), ["4.5", "0", "thick - 0.2"], "KEYS", "Text", 14, "0.5 * width", "1", "length - 17");
    o.colors(2);
    o
}

fn name_sign(f: &Font) -> Object {
    let mut o = Object::new(f, "name_sign", "Name sign", "home", 19, "For a door, a desk or a shelf", &["door", "label", "plate", "office"]);
    o.size("width", "Width", 160.0, 60.0, 210.0, 1.0);
    o.size("height", "Height", 50.0, 25.0, 150.0, 1.0);
    o.size("thick", "Thickness", 3.0, 2.0, 6.0, 0.2);
    o.follows("top", "thick + 1.2");
    let b = o.block(New, ["0", "0", "0"], "width", "height", "top");
    o.round(b, "6", upright);
    o.bevel(b, "0.5", at_height(0.0));
    // a frame around it, as high as the letters
    o.block(From(b), ["0", "0", "top"], "width - 5", "height - 5", "1.2");
    let (w, h) = (o.value("width"), o.value("height"));
    o.round(b, "3.5", move |s, e| upright(s, e) && e.center.x.abs() < w / 2.0 - 1.0 && e.center.y.abs() < h / 2.0 - 1.0);
    o.text(To(b), ["0", "0", "thick - 0.2"], "Welcome", "Text", 24, "0.4 * height", "1.4", "width - 18");
    o.colors(2);
    o
}

fn coaster(f: &Font) -> Object {
    let mut o = Object::new(f, "coaster", "Coaster", "kitchen", 10, "The cup stands on rings, so it does not stick", &["cup", "glass", "mug", "table"]);
    o.size("diameter", "Diameter", 95.0, 70.0, 140.0, 1.0);
    o.size("height", "Height", 6.0, 4.4, 14.0, 0.2);
    let b = o.rod(New, ["0", "0", "0"], "diameter", "height");
    let h = o.value("height");
    o.bevel(b, "0.8", at_height(0.0));
    o.rod(From(b), ["0", "0", "height"], "diameter - 7", "2.4");
    o.bevel(b, "0.6", at_height(h));
    for k in ["0.78", "0.54", "0.3"] { o.put(Kind::Tube, To(b), ["0", "0", "height - 2.6"], &[("diameter", &format!("{k} * diameter")), ("inner", &format!("{k} * diameter - 5")), ("height", "1.2")]); }
    o
}
