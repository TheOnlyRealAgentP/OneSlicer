//! A small language for the useful objects: named sizes, shapes placed by formulas, edges and faces chosen on the real part.

use cadkit::design::{Computer, Design, EdgeRef, FaceRef, How, Num, Place, State, Store, What};
use cadkit::letters::Font;
use cadkit::many::Many;
use cadkit::shapes::Kind;
use serde_json::{Value, json};
use solidkit::{Curve3, Edge, Face, Job, Solid, Surface, Vec3};

pub struct Object {
    pub id: &'static str,
    pub design: Design,
    pub entry: Value,
    font: Font,
    computer: Computer,
}
pub enum H {
    New,
    /// joined to the part of this step
    To(u32),
    /// cut from it: what is cut hangs below its place
    From(u32),
}
pub use H::*;

/// A formula, or a number when it is one.
pub fn n(f: &str) -> Num {
    f.parse::<f64>().map_or_else(|_| Num::Formula { f: f.into() }, Num::Value)
}

impl Object {
    pub fn new(font: &Font, id: &'static str, name: &str, group: &str, order: u32, line: &str, words: &[&str]) -> Object {
        let mut design = Design::default();
        design.title = name.into();
        let entry = json!({ "id": id, "name": name, "group": group, "line": line, "order": order, "words": words, "sizes": [], "texts": [], "settings": { "enable_support": "0" }, "colors": 1 });
        Object { id, design, entry, font: font.clone(), computer: Computer::default() }
    }
    /// A size people can change.
    pub fn size(&mut self, name: &str, label: &str, value: f64, min: f64, max: f64, step: f64) {
        if name != label.to_lowercase() { self.design.labels.push((name.into(), label.into())) }
        self.design.names.push((name.into(), format!("{} mm", cadkit::text::number(value))));
        self.entry["sizes"].as_array_mut().unwrap().push(json!({ "name": name, "label": label, "value": value, "min": min, "max": max, "step": step }));
    }
    pub fn unit(&mut self, unit: &str) {
        let s = self.entry["sizes"].as_array_mut().unwrap();
        s.last_mut().unwrap()["unit"] = unit.into();
        // not a length
        let name = self.design.names.last().unwrap().0.clone();
        self.design.labels.retain(|l| l.0 != name);
        let label = s.last().unwrap()["label"].as_str().unwrap();
        self.design.labels.push((name, if unit.is_empty() { label.into() } else { format!("{label} ({unit})") }));
        let n = &mut self.design.names.last_mut().unwrap().1;
        *n = n.trim_end_matches(" mm").into();
    }
    /// A value that follows from others.
    pub fn follows(&mut self, name: &str, formula: &str) {
        // (a plain number would be offered as a size)
        let formula = if formula.parse::<f64>().is_ok() { format!("{formula} + 0") } else { formula.into() };
        self.design.names.push((name.into(), formula));
    }
    pub fn setting(&mut self, key: &str, value: &str) {
        self.entry["settings"][key] = value.into();
    }
    pub fn colors(&mut self, n: u32) {
        self.entry["colors"] = n.into();
    }

    pub fn state(&mut self) -> State {
        let s = self.computer.compute(&self.design, &Store { font: Some(self.font.clone()), ..Store::default() }, &Job::new()).unwrap();
        assert!(s.notes.is_empty(), "{}: {:?}", self.id, s.notes);
        s
    }
    pub fn solid(&mut self, body: u32) -> Solid {
        self.state().body(body).unwrap_or_else(|| panic!("{}: no part {body}", self.id)).solid.clone()
    }

    /// A shape with its middle at x and y and its foot at z (what cuts: its top).
    pub fn put(&mut self, kind: Kind, how: H, at: [&str; 3], sizes: &[(&str, &str)]) -> u32 {
        self.turned(kind, how, at, ["0", "0", "0"], sizes)
    }
    pub fn turned(&mut self, kind: Kind, how: H, at: [&str; 3], turn: [&str; 3], sizes: &[(&str, &str)]) -> u32 {
        for (k, _) in sizes { assert!(kind.sizes().iter().any(|s| s.key == *k), "{}: {kind:?} has no {k}", self.id) }
        let sizes = kind.sizes().iter().map(|s| (s.key.to_string(), sizes.iter().find(|x| x.0 == s.key).map_or(Num::Value(s.start), |x| n(x.1)))).collect();
        let (how, body) = match how { New => (How::New, 0), To(b) => (How::Adds, b), From(b) => (How::Cuts, b) };
        let place = Place { x: n(at[0]), y: n(at[1]), lift: n(at[2]), turn: turn.map(n), ..Place::at(0.0, 0.0) };
        self.design.add(What::Shape { kind, sizes, text: String::new(), place, how, body, drawn: None })
    }
    pub fn block(&mut self, how: H, at: [&str; 3], w: &str, d: &str, h: &str) -> u32 {
        self.put(Kind::Box, how, at, &[("width", w), ("depth", d), ("height", h)])
    }
    pub fn rod(&mut self, how: H, at: [&str; 3], d: &str, h: &str) -> u32 {
        self.put(Kind::Cylinder, how, at, &[("diameter", d), ("height", h)])
    }
    /// Straight down through everything.
    pub fn drill(&mut self, body: u32, at: [&str; 3], d: &str) -> u32 {
        self.put(Kind::Hole, From(body), at, &[("diameter", d)])
    }
    /// A straight bar seen from above, from one point to the other, standing on z = 0.
    pub fn bar(&mut self, how: H, a: [&str; 2], b: [&str; 2], thick: &str, high: &str) -> u32 {
        let (x, y) = (format!("({} + {}) / 2", a[0], b[0]), format!("({} + {}) / 2", a[1], b[1]));
        let long = format!("sqrt(({0} - ({1})) * ({0} - ({1})) + ({2} - ({3})) * ({2} - ({3})))", b[0], a[0], b[1], a[1]);
        // (its angle from the right, up to 90 degrees to both sides)
        let turn = format!("asin(({} - ({})) / {long})", b[1], a[1]);
        let turn = if self.value(&format!("{} - ({})", b[0], a[0])) < 0.0 { format!("180 - {turn}") } else { turn };
        self.turned(Kind::Box, how, [&x, &y, "0"], ["0", "0", &turn], &[("width", &long), ("depth", thick), ("height", high)])
    }
    /// What a formula comes to at the sizes to begin with.
    pub fn value(&self, f: &str) -> f64 {
        let names = self.design.values();
        cadkit::formula::Formula::parse(f).unwrap_or_else(|e| panic!("{f}: {}", e.text)).compute(self.design.unit(), |n| names.get(n)?.as_ref().ok().copied()).unwrap_or_else(|e| panic!("{f}: {}", e.text)).value
    }
    /// Words people can change. The entry of the shelf points at this step.
    pub fn text(&mut self, how: H, at: [&str; 3], words: &str, label: &str, most: u32, letters: &str, high: &str, room: &str) -> u32 {
        let id = self.put(Kind::Text, how, at, &[("letters", letters), ("height", high), ("room", room)]);
        self.design.change(id, |w| if let What::Shape { text, .. } = w { *text = words.into() });
        self.entry["texts"].as_array_mut().unwrap().push(json!({ "step": id, "label": label, "value": words, "max": most }));
        id
    }

    /// The same again to the right.
    pub fn row(&mut self, of: u32, count: &str, step: &str) -> u32 {
        self.grid(of, [count, step], ["1", "0"])
    }
    /// How many and how far apart, to the right and to the back.
    pub fn grid(&mut self, of: u32, across: [&str; 2], along: [&str; 2]) -> u32 {
        self.design.add(What::Repeat { of, many: Many::Row { count: n(across[0]), step: n(across[1]), turn: Num::Value(0.0), rows: n(along[0]), apart: n(along[1]) } })
    }
    /// All around the middle of the design.
    #[allow(dead_code)]
    pub fn circle(&mut self, of: u32, count: &str) -> u32 {
        self.design.add(What::Repeat { of, many: Many::Round { count: n(count), angle: Num::Value(360.0), around: Some([Num::Value(0.0), Num::Value(0.0)]) } })
    }

    fn edges(&mut self, body: u32, pick: impl Fn(&Solid, &Edge) -> bool) -> Vec<EdgeRef> {
        let s = self.solid(body);
        let found: Vec<EdgeRef> = (0..s.edges().len() as u32).filter(|e| !s.edges()[*e as usize].smooth && pick(&s, &s.edges()[*e as usize])).map(|e| EdgeRef::of(&s, e).unwrap()).collect();
        assert!(!found.is_empty(), "{}: no such edge", self.id);
        found
    }
    pub fn round(&mut self, body: u32, r: &str, pick: impl Fn(&Solid, &Edge) -> bool) -> u32 {
        let edges = self.edges(body, pick);
        self.design.add(What::Blend { body, edges, bevel: false, size: n(r), other: Num::Value(0.0) })
    }
    /// Which of these edges can't be changed: for finding out.
    #[allow(dead_code)]
    pub fn each(&mut self, body: u32, r: f64, pick: impl Fn(&Solid, &Edge) -> bool) {
        let s = self.solid(body);
        for (k, e) in s.edges().iter().enumerate().filter(|(_, e)| !e.smooth && pick(&s, e)) {
            let (a, b) = ends(&s, e);
            println!("{:?} .. {:?}: {:?}", a, b, solidkit::edit::blend(&s, &[k as u32], &solidkit::edit::Blend::Round { radius: r }, solidkit::make::Detail::NORMAL, 99, &Job::new()).map(|_| ()).map_err(|e| (e.kind, e.place.number)));
        }
    }
    pub fn bevel(&mut self, body: u32, size: &str, pick: impl Fn(&Solid, &Edge) -> bool) -> u32 {
        let edges = self.edges(body, pick);
        self.design.add(What::Blend { body, edges, bevel: true, size: n(size), other: Num::Value(0.0) })
    }
    pub fn face(&mut self, body: u32, pick: impl Fn(&Face) -> bool) -> FaceRef {
        let s = self.solid(body);
        let f = s.faces().iter().position(pick).unwrap_or_else(|| panic!("{}: no such face", self.id));
        FaceRef::of(&s, f as u32).unwrap()
    }
    /// Only walls stay, open at the top.
    pub fn hollow(&mut self, body: u32, wall: &str) -> u32 {
        let z = self.solid(body).bounds().max.z;
        let top = self.face(body, |f| matches!(f.surface, Surface::Plane { normal, .. } if normal.z > 0.99) && (f.center.z - z).abs() < 1e-6);
        self.design.add(What::Hollow { body, open: vec![top], wall: n(wall) })
    }
    pub fn thread(&mut self, body: u32, face: FaceRef, d: &str, pitch: &str, gap: &str, length: &str, lower: bool) -> u32 {
        self.design.add(What::Thread { body, face, diameter: n(d), pitch: n(pitch), gap: n(gap), length: n(length), lower })
    }
}

fn ends(s: &Solid, e: &Edge) -> (Vec3, Vec3) {
    (s.positions()[e.corners[0] as usize], s.positions()[e.corners[e.corners.len() - 1] as usize])
}
/// Along this direction.
pub fn along(d: Vec3) -> impl Fn(&Solid, &Edge) -> bool {
    move |s, e| { let (a, b) = ends(s, e); matches!(e.curve, Curve3::Line) && (b - a).cross(d).length() < 1e-6 }
}
/// Straight up.
pub fn upright(s: &Solid, e: &Edge) -> bool {
    let (a, b) = ends(s, e);
    matches!(e.curve, Curve3::Line) && (a.x - b.x).abs() < 1e-6 && (a.y - b.y).abs() < 1e-6
}
/// Lying in this height, all of it.
pub fn at_height(z: f64) -> impl Fn(&Solid, &Edge) -> bool {
    move |s, e| e.corners.iter().all(|c| (s.positions()[*c as usize].z - z).abs() < 1e-6)
}
/// Upright near this place, seen from above.
pub fn upright_at(x: f64, y: f64) -> impl Fn(&Solid, &Edge) -> bool {
    move |s, e| upright(s, e) && (e.center.x - x).hypot(e.center.y - y) < 0.05
}
