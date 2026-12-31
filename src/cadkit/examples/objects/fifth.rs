//! Objects for the version with the makers: what they leave out, because a design with sizes says it better.
use crate::make::*;
use cadkit::letters::Font;

pub fn all(f: &Font) -> Vec<Object> {
    vec![label(f)]
}

fn label(f: &Font) -> Object {
    let mut o = Object::new(f, "label", "Label for spools and boxes", "printer", 16, "Two lines, and a hole for a tie or a screw", &["spool", "filament", "tag", "name", "storage", "bin", "drawer", "text"]);
    o.size("width", "Width", 70.0, 35.0, 200.0, 1.0);
    o.size("height", "Height", 24.0, 14.0, 80.0, 1.0);
    o.size("thick", "Thickness", 1.6, 1.0, 5.0, 0.2);
    o.size("hole", "Hole", 4.0, 2.0, 8.0, 0.1);
    let b = o.block(New, ["0", "0", "0"], "width", "height", "thick");
    o.round(b, "min(3; 0.2 * height)", upright);
    o.drill(b, ["-width / 2 + hole / 2 + 2.5", "0", "thick"], "hole");
    // the letters stand in what the hole leaves free
    o.follows("left", "hole + 4");
    let room = "width - left - 5";
    o.text(To(b), ["left / 2 - 0.5", "0.21 * height", "thick - 0.2"], "PLA", "First line", 18, "0.4 * height", "0.8", room);
    o.text(To(b), ["left / 2 - 0.5", "-0.27 * height", "thick - 0.2"], "White, 215 °C", "Second line", 28, "0.24 * height", "0.8", room);
    o.colors(2);
    o
}
