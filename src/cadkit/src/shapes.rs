//! The basic shapes and their sizes. Each stands on z = 0 around the z axis, x to the right, y to the back. Shapes that
//! cut hang under z = 0 instead, so that they go into the face they are put on.

use crate::design::Num;
use crate::letters::Font;
use crate::text::{Text, number};
use crate::thread;
use serde::{Deserialize, Serialize};
use solidkit::make::{self, Detail, Extrude, Hole, Path2, Region, SegmentKind};
use solidkit::{ErrorKind, Job, Solid, vec2, vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Box,
    Cylinder,
    Sphere,
    Cone,
    Tube,
    Wedge,
    Ring,
    Slot,
    Text,
    Hole,
    /// a screw standing on its head, its nut, and a lid to screw on
    Bolt,
    Nut,
    Cap,
    Gear,
    /// areas of a drawing, pulled up
    Raised,
    /// areas of a drawing, turned around a line
    Turned,
}

/// One size of a shape: how it is called, what a new shape gets, and what makes sense.
#[derive(Clone, Copy, Debug)]
pub struct Size {
    pub key: &'static str,
    pub name: &'static str,
    pub start: f64,
    pub least: f64,
    pub most: f64,
}
const fn size(key: &'static str, name: &'static str, start: f64) -> Size {
    Size { key, name, start, least: 0.05, most: 2000.0 }
}
/// 0 has a meaning of its own: all the way through, no countersink
const fn or_none(key: &'static str, name: &'static str) -> Size {
    Size { key, name, start: 0.0, least: 0.0, most: 2000.0 }
}

const THREAD: [Size; 3] = [size("diameter", "Thread diameter", 10.0), size("pitch", "Pitch", 1.5), Size { start: 0.3, ..or_none("gap", "Gap") }];

impl Kind {
    pub const ALL: [Kind; 14] =
        [Kind::Box, Kind::Cylinder, Kind::Sphere, Kind::Cone, Kind::Tube, Kind::Wedge, Kind::Ring, Kind::Slot, Kind::Text, Kind::Hole, Kind::Bolt, Kind::Nut, Kind::Cap, Kind::Gear];
    /// Shapes with a screw thread have a diameter, a pitch and a gap.
    pub fn has_thread(self) -> bool {
        matches!(self, Kind::Bolt | Kind::Nut | Kind::Cap)
    }

    pub fn title(self) -> &'static str {
        match self {
            Kind::Box => "Box",
            Kind::Cylinder => "Cylinder",
            Kind::Sphere => "Sphere",
            Kind::Cone => "Cone",
            Kind::Tube => "Tube",
            Kind::Wedge => "Wedge",
            Kind::Ring => "Ring",
            Kind::Slot => "Slot",
            Kind::Text => "Text",
            Kind::Hole => "Hole",
            Kind::Bolt => "Bolt",
            Kind::Nut => "Nut",
            Kind::Cap => "Screw cap",
            Kind::Gear => "Gear",
            Kind::Raised => "Pulled up drawing",
            Kind::Turned => "Turned drawing",
        }
    }

    pub fn sizes(self) -> &'static [Size] {
        const HEIGHT: Size = size("height", "Height", 20.0);
        match self {
            Kind::Box | Kind::Wedge => const { &[size("width", "Width", 20.0), size("depth", "Depth", 20.0), HEIGHT] },
            Kind::Cylinder => const { &[size("diameter", "Diameter", 20.0), HEIGHT] },
            Kind::Sphere => const { &[size("diameter", "Diameter", 20.0)] },
            Kind::Cone => const { &[size("diameter", "Diameter at the bottom", 20.0), or_none("top", "Diameter at the top"), HEIGHT] },
            Kind::Tube => const { &[size("diameter", "Outer diameter", 20.0), size("inner", "Inner diameter", 14.0), HEIGHT] },
            Kind::Ring => const { &[size("diameter", "Outer diameter", 30.0), size("thickness", "Thickness", 6.0)] },
            Kind::Slot => const { &[size("width", "Length", 20.0), size("depth", "Width", 6.0), size("height", "Height", 5.0)] },
            Kind::Text => const { &[size("letters", "Letter height", 10.0), size("height", "Height", 1.0), or_none("room", "Widest (0: any)")] },
            Kind::Bolt => const { &[THREAD[0], THREAD[1], THREAD[2], size("height", "Length", 20.0)] },
            Kind::Nut => const { &[THREAD[0], THREAD[1], THREAD[2], size("height", "Height", 9.0)] },
            Kind::Cap => const { &[THREAD[0], THREAD[1], THREAD[2], size("deep", "Depth inside", 10.0), size("wall", "Wall thickness", 2.4)] },
            Kind::Gear => const { &[Size { key: "teeth", name: "Teeth", start: 20.0, least: 8.0, most: 200.0 }, Size { key: "module", name: "Tooth size (module)", start: 2.0, least: 0.5, most: 20.0 }, size("height", "Height", 8.0), Size { start: 5.0, ..or_none("bore", "Bore (0: none)") }, Size { start: 0.2, ..or_none("gap", "Gap") }] },
            Kind::Raised => const { &[size("height", "Height", 10.0)] },
            Kind::Turned => const { &[Size { key: "angle", name: "Angle", start: 360.0, least: 1.0, most: 360.0 }] },
            Kind::Hole => const { &[size("diameter", "Diameter", 4.5), or_none("deep", "Depth (0: through)"), or_none("head", "Head diameter (0: none)"), or_none("head_deep", "Head depth (0: cone)")] },
        }
    }

    /// What a new shape gets. Who works in inches begins with 3/4 of an inch and not with 0.787, and with a 3/8-16 thread.
    pub fn begins(self, inches: bool) -> Vec<(String, Num)> {
        self.sizes().iter().map(|s| {
            let v = s.start / 25.4;
            let grid = if v >= 0.5 { 4.0 } else if v >= 0.15 { 16.0 } else { 32.0 };
            let v = match s.key {
                _ if !inches || v == 0.0 => s.start,
                "pitch" => 25.4 / 16.0,
                "gap" | "module" | "teeth" | "angle" => s.start,
                _ => (25.4e5 * (v * grid).round() / grid).round() / 1e5,
            };
            (s.key.to_string(), Num::Value(v))
        }).collect()
    }
}

/// A shape with all its sizes as plain numbers.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape<'a> {
    pub kind: Kind,
    pub sizes: Vec<(&'static str, f64)>,
    pub text: &'a str,
}

fn wrong(s: &'static str) -> Text {
    Text::new(s)
}

impl Shape<'_> {
    pub fn get(&self, key: &str) -> f64 {
        self.sizes.iter().find(|s| s.0 == key).map_or(0.0, |s| s.1)
    }

    pub fn check(&self) -> Result<(), Text> {
        for s in self.kind.sizes() {
            let v = self.get(s.key);
            if !v.is_finite() || v < s.least || v > s.most {
                if s.key == "teeth" { return Err(Text::new("A gear can have between %1% and %2% teeth.").with(number(s.least)).with(number(s.most))) }
                if s.key == "angle" { return Err(Text::new("%1% has to be between %2% and %3% degrees.").with(s.name).with(number(s.least)).with(number(s.most))) }
                return Err(Text::new("%1% has to be between %2% and %3%.").with(s.name).with_length(s.least).with_length(s.most));
            }
        }
        let (d, inner) = (self.get("diameter"), self.get("inner"));
        match self.kind {
            Kind::Tube if d - inner < 0.1 => Err(wrong("The inner diameter has to be smaller than the outer one.")),
            Kind::Ring if d <= 2.0 * self.get("thickness") => Err(wrong("The ring is thicker than its hole allows.")),
            Kind::Slot if self.get("width") <= self.get("depth") => Err(wrong("The slot has to be longer than wide.")),
            Kind::Hole if self.get("deep") > 0.0 && self.get("deep") < 0.05 => Err(wrong("The hole has no depth.")),
            Kind::Gear if self.get("bore") > self.gear().root() - 2.0 => Err(wrong("The bore leaves nothing of the gear.")),
            Kind::Gear if self.get("gap") > self.get("module") => Err(wrong("This gap leaves too little of the teeth.")),
            Kind::Hole if self.get("head") > 0.0 && self.get("head") <= d => Err(wrong("The head has to be wider than the hole.")),
            _ => Ok(()),
        }
    }

    pub fn gear(&self) -> crate::gear::Gear {
        crate::gear::Gear { module: self.get("module"), teeth: self.get("teeth").round().max(3.0) as usize, gap: self.get("gap") }
    }

    /// How far it reaches along z.
    pub fn height(&self) -> f64 {
        match self.kind {
            Kind::Sphere => self.get("diameter"),
            Kind::Ring => self.get("thickness"),
            Kind::Hole => self.get("deep"),
            Kind::Turned => 0.0,
            Kind::Bolt => self.get("height") + thread::head_height(self.get("diameter")),
            Kind::Cap => self.get("deep") + self.get("wall"),
            _ => self.get("height"),
        }
    }

    /// `through`: how deep a hole has to go to come out on the other side.
    pub fn make(&self, cuts: bool, through: f64, detail: Detail, step: u32, font: Option<&Font>, job: &Job) -> Result<Solid, Text> {
        self.check()?;
        let g = |k| self.get(k);
        let (w, d, h, r) = (g("width"), g("depth"), g("height"), g("diameter") / 2.0);
        let made = match self.kind {
            Kind::Box => make::cuboid(vec3(w, d, h), step).and_then(|s| s.moved(vec3(-w / 2.0, -d / 2.0, 0.0))),
            Kind::Wedge => make::wedge(vec3(w, d, h), 0.0, step).and_then(|s| s.moved(vec3(-w / 2.0, -d / 2.0, 0.0))),
            Kind::Cylinder => make::cylinder(r, h, detail, step),
            Kind::Sphere => make::ball(r, detail, step).and_then(|s| s.moved(vec3(0.0, 0.0, -s.bounds().min.z))),
            Kind::Cone => make::cone(r, g("top") / 2.0, h, detail, step),
            Kind::Tube => make::tube(r, g("inner") / 2.0, h, detail, step),
            Kind::Ring => {
                let t = g("thickness") / 2.0;
                make::ring(r - t, t, detail, step).and_then(|s| s.moved(vec3(0.0, 0.0, -s.bounds().min.z)))
            }
            Kind::Slot => {
                let (x, y) = ((w - d) / 2.0, d / 2.0);
                let path = Path2::new(vec2(-x, -y))
                    .line(vec2(x, -y))
                    .to(vec2(x, y), SegmentKind::Arc { bulge: 1.0 })
                    .line(vec2(-x, y))
                    .to(vec2(-x, -y), SegmentKind::Arc { bulge: 1.0 });
                make::extrude(&Region::new(vec![path]), &Extrude::straight(h), detail, step, job)
            }
            Kind::Text => {
                let font = font.ok_or(wrong("The letters are not there."))?;
                let made = |letters: f64| -> Result<Solid, Text> { make::extrude(&font.outline(self.text, letters)?, &Extrude::straight(h), detail, step, job).map_err(|e| said(&e, "This text can't become a solid.")) };
                let s = made(g("letters"))?;
                // a long word in a small room gets smaller letters
                let wide = s.bounds().size().x;
                Ok(if g("room") > 0.0 && wide > g("room") { made(g("letters") * g("room") / wide * 0.999)? } else { s })
            }
            Kind::Bolt | Kind::Nut | Kind::Cap => {
                let spec = thread::Spec { d: g("diameter"), pitch: g("pitch"), gap: g("gap") };
                spec.check()?;
                if spec.gap > spec.most_gap() { return Err(wrong("This gap leaves too little of a thread this fine.")) }
                if h.max(g("deep")) < spec.pitch { return Err(wrong("Too short for a thread.")) }
                match self.kind {
                    Kind::Bolt => thread::bolt(&spec, h, step, job),
                    Kind::Nut => thread::nut(&spec, h, step, job),
                    _ => thread::cap(&spec, g("deep"), g("wall"), step, job),
                }
            }
            Kind::Gear => make::extrude(&self.gear().outline(g("bore")), &Extrude::straight(h), detail, step, job),
            // these come from a drawing, not from sizes alone: `Computer::from_drawing`
            Kind::Raised | Kind::Turned => return Err(wrong("The drawing is gone.")),
            Kind::Hole => {
                let deep = if g("deep") > 0.0 { g("deep") } else { through.max(1.0) };
                let head = (g("head") > 0.0).then_some(g("head") / 2.0);
                let hole = Hole {
                    radius: r,
                    depth: deep,
                    tip_angle: 0.0,
                    // without a depth of its own the head is a cone for countersunk screws
                    countersink: head.filter(|_| g("head_deep") <= 0.0).map(|h| (h, 90.0)),
                    counterbore: head.filter(|_| g("head_deep") > 0.0).map(|h| (h, g("head_deep"))),
                };
                return make::hole(&hole, 0.5, detail, step, job).map_err(|e| said(&e, "This hole can't be made."));
            }
        };
        let s = made.map_err(|e| said(&e, "This shape can't be made."))?;
        if !cuts {
            return Ok(s);
        }
        // a sphere cuts a bowl, everything else sinks in as deep as it is high
        let down = if self.kind == Kind::Sphere { r } else { s.bounds().max.z };
        s.moved(vec3(0.0, 0.0, -down)).map_err(|e| said(&e, "This shape can't be made."))
    }
}

/// What people read when the geometry engine said no.
pub fn said(e: &solidkit::Error, otherwise: &'static str) -> Text {
    match e.kind {
        ErrorKind::Canceled => Text::new("Canceled."),
        ErrorKind::TimeUp => Text::new("This took too long and was stopped."),
        ErrorKind::TooLarge => Text::new("There is not enough memory for this."),
        _ => Text::new(otherwise),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    pub fn shape(kind: Kind, changed: &[(&'static str, f64)]) -> Shape<'static> {
        let sizes = kind.sizes().iter().map(|s| (s.key, changed.iter().find(|c| c.0 == s.key).map_or(s.start, |c| c.1))).collect();
        Shape { kind, sizes, text: "" }
    }
    fn volume(kind: Kind, changed: &[(&'static str, f64)]) -> f64 {
        shape(kind, changed).make(false, 0.0, Detail::FINE, 1, None, &Job::new()).unwrap().volume()
    }

    #[test]
    fn every_shape_has_the_volume_of_the_textbook() {
        for (got, want) in [
            (volume(Kind::Box, &[]), 8000.0),
            (volume(Kind::Wedge, &[]), 4000.0),
            (volume(Kind::Cylinder, &[]), PI * 2000.0),
            (volume(Kind::Sphere, &[]), 4.0 / 3.0 * PI * 1000.0),
            (volume(Kind::Cone, &[]), PI * 2000.0 / 3.0),
            (volume(Kind::Tube, &[]), PI * (100.0 - 49.0) * 20.0),
            (volume(Kind::Ring, &[]), 2.0 * PI * PI * 12.0 * 9.0),
            (volume(Kind::Slot, &[]), (14.0 * 6.0 + PI * 9.0) * 5.0),
        ] {
            assert!((got - want).abs() < want * 0.004, "{got} instead of {want}");
        }
    }

    #[test]
    fn shapes_stand_on_the_ground_and_cutters_hang_below() {
        for kind in Kind::ALL.into_iter().filter(|k| !matches!(k, Kind::Text | Kind::Hole)) {
            let s = shape(kind, &[]);
            let b = s.make(false, 0.0, Detail::NORMAL, 1, None, &Job::new()).unwrap().bounds();
            assert!(b.min.z.abs() < 1e-6 && (b.max.z - s.height()).abs() < 0.05, "{kind:?} {b:?}");
            assert!((b.min.x + b.max.x).abs() < 0.05 && (b.min.y + b.max.y).abs() < 0.05, "{kind:?} {b:?}");
            let c = s.make(true, 0.0, Detail::NORMAL, 1, None, &Job::new()).unwrap().bounds();
            let top = if kind == Kind::Sphere { 10.0 } else { 0.0 };
            assert!((c.max.z - top).abs() < 0.05, "{kind:?} {c:?}");
        }
        let through = shape(Kind::Hole, &[]).make(true, 30.0, Detail::NORMAL, 1, None, &Job::new()).unwrap().bounds();
        assert!((through.min.z + 30.0).abs() < 1e-6 && through.max.z > 0.0);
    }

    #[test]
    fn sizes_that_make_no_sense_are_named() {
        let no = |k, c: &[(&'static str, f64)]| shape(k, c).make(false, 10.0, Detail::NORMAL, 1, None, &Job::new()).unwrap_err().to_string();
        for v in [0.0, -3.0, f64::NAN, f64::INFINITY, 1e9] {
            assert_eq!(no(Kind::Box, &[("width", v)]), "Width has to be between 0.05 mm and 2000 mm.");
            assert_eq!(no(Kind::Hole, &[("diameter", v)]), "Diameter has to be between 0.05 mm and 2000 mm.");
        }
        assert_eq!(no(Kind::Tube, &[("inner", 20.0)]), "The inner diameter has to be smaller than the outer one.");
        assert_eq!(no(Kind::Ring, &[("thickness", 15.0)]), "The ring is thicker than its hole allows.");
        assert_eq!(no(Kind::Slot, &[("depth", 20.0)]), "The slot has to be longer than wide.");
        assert_eq!(no(Kind::Hole, &[("head", 4.0)]), "The head has to be wider than the hole.");
        assert_eq!(no(Kind::Text, &[]), "The letters are not there.");
    }
}
