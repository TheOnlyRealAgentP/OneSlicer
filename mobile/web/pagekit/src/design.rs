//! The design tool of the page: what its panel, its bar of tools and the picture show. Everything about the design itself is decided in the
//! engine (`src/cadkit`), which says what there is to show as JSON; here that becomes HTML. The same tools, words and order as in the app
//! (`CadPage.kt`). What a press does is in `designing.rs`.
use crate::{
    draw::icon,
    state::{Mode, State, Tab},
    units::{self, Unit},
    words::{Notice, Tone, escape as esc},
};
use serde_json::Value;
use std::fmt::Write;

/// What the page remembers of the design tool.
#[derive(Clone, Debug, Default)]
pub struct Design {
    /// what the engine said last ("show"), null before the first time
    pub v: Value,
    /// where the picture is seen from: 16 numbers of the matrix, the eye, width and height of the picture in its own points
    pub cam: Vec<f64>,
    /// width and height of the picture as the page counts
    pub room: (f64, f64),
    /// below the tools and what is said: from here on the picture is free
    pub top: f64,
    /// the size that is typed over the picture, and where that box is
    pub keys: Option<Keys>,
    /// the three ways to combine are offered
    pub combining: bool,
    /// something that takes a moment and is not the engine's own: "Putting it on the plate", "Opening ..."
    pub doing: Option<String>,
    /// what is on the part on the plate besides its shape, and what becomes of it
    pub along: Vec<String>,
    /// the lines of the sheet of paper that is open
    pub paper: Value,
    /// Pro: what is done to a model before it is changed, and whether that is done without a question from now on
    pub ready: Ready,
    pub settled: bool,
    /// all lessons, with how far each one is
    pub lessons: Vec<Value>,
}
/// The question of Pro about a model that is to be changed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ready {
    pub name: String,
    pub triangles: u64,
    /// it comes from a file, so its unit can be another one
    pub file: bool,
    /// "" automatically, "steps", "as_is"
    pub way: String,
    pub no_repair: bool,
    pub no_faces: bool,
    /// places in their lists, 0: found automatically
    pub tolerance: usize,
    pub unit: usize,
    pub remember: bool,
}
const TOLERANCES: [(&str, &str); 4] = [("0", "Automatic"), ("1", "0.01"), ("2", "0.05"), ("3", "0.1")];
const UNITS: [(&str, &str); 4] = [("0", "Automatic"), ("1", "mm"), ("2", "in"), ("3", "m")];
impl Ready {
    /// A choice in the dialog: what, and its value.
    pub fn choose(&mut self, what: &str, value: &str) {
        let n = value.parse::<usize>().unwrap_or(0).min(3);
        match what {
            "way" => self.way = value.into(),
            "repair" => self.no_repair = value != "true",
            "faces" => self.no_faces = value != "true",
            "tolerance" => self.tolerance = n,
            "unit" => self.unit = n,
            "remember" => self.remember = value == "true",
            _ => {}
        }
    }
    /// What the engine is told.
    pub fn how(&self) -> Value {
        match self.way.as_str() {
            "steps" => {
                let mut v = serde_json::json!({"repair": !self.no_repair, "find_faces": !self.no_faces});
                if let Ok(t) = TOLERANCES[self.tolerance].1.parse::<f64>() { v["tolerance"] = t.into() }
                if self.file && self.unit > 0 { v["unit"] = UNITS[self.unit].1.into() }
                v
            }
            "as_is" => serde_json::json!({"repair": false, "find_faces": false}),
            _ => serde_json::json!({}),
        }
    }
}
pub fn ready(r: &Ready) -> String {
    let way = |id: &str, name: &str, sub: &str| format!(r#"<label class="card"><input type="radio" name="d-ready" id="d-ready-{}" data-do="d-ready:way:{id}"{}><span><b>{name}</b><small>{sub}</small></span></label>"#, if id.is_empty() { "auto" } else { id }, if r.way == id { " checked" } else { "" });
    let switch = |id: &str, name: &str, sub: &str, on: bool| format!(r#"<label class="switch"><span><b>{name}</b><small>{sub}</small></span><input type="checkbox" role="switch" id="d-ready-{id}" data-do="d-ready:{id}"{}><i></i></label>"#, if on { " checked" } else { "" });
    let mut o = format!(r#"<div class="for much"><p>{}{}</p>{}{}{}"#, esc(&r.name), if r.triangles > 0 { format!(", a mesh of {} triangles", crate::words::number(r.triangles as f64, 0)) } else { String::new() },
        way("", "Prepare it automatically", "Closes gaps, finds flat faces, round holes and edges"), way("steps", "Choose what is done", "Pick the steps"), way("as_is", "Open it as it is", "Keep every triangle"));
    if r.way == "steps" {
        o += &switch("repair", "Repair the surface", "Closes gaps, joins shells that overlap", !r.no_repair);
        o += &switch("faces", "Find flat and round faces", "They can then be pulled and resized", !r.no_faces);
        if !r.no_faces { o += "<h3>How far a face may lie from the triangles, in mm</h3>"; o += &seg("d-ready-tolerance", "How far a face may lie from the triangles, in mm", &TOLERANCES, &r.tolerance.to_string(), "d-ready:tolerance"); }
        if r.file { o += "<h3>Unit of the file</h3>"; o += &seg("d-ready-unit", "Unit of the file", &UNITS, &r.unit.to_string(), "d-ready:unit"); }
    }
    o + &format!(r#"<label class="check"><span>Do the same next time</span><span class="tick"><input type="checkbox" id="d-ready-remember" data-do="d-ready:remember"{}></span></label><button class="main" id="d-ready-go" data-do="d-ready-go">Open</button></div>"#, if r.remember { " checked" } else { "" })
}
#[derive(Clone, Debug, PartialEq)]
pub struct Keys {
    pub key: String,
    pub at: (f64, f64),
}

type P3 = [f64; 3];
type P2 = (f64, f64);

/// The tools that make a shape, in the order of the app; `MORE` are the ones Easy has only the first two of.
const SHAPES: [(&str, &str, &str); 5] = [("box", "Box", "box"), ("cylinder", "Cylinder", "cylinder"), ("sphere", "Sphere", "ball"), ("cone", "Cone", "cone"), ("text", "Text", "text")];
const MORE: [(&str, &str, &str); 8] = [("tube", "Tube", "tube"), ("wedge", "Wedge", "wedge"), ("ring", "Ring", "touch"), ("slot", "Slot", "size"), ("bolt", "Bolt", "screw"), ("nut", "Nut", "hexnut"), ("cap", "Screw cap", "screwcap"), ("gear", "Gear", "cog")];
const EDGES: [(&str, &str, &str); 6] = [("round", "Round", "roundedge"), ("bevel", "Bevel", "beveledge"), ("hollow", "Hollow", "hollow"), ("thread", "Thread", "screwthread"), ("repeat", "Repeat", "pattern"), ("mirror", "Mirror", "mirror")];
const PENS: [(&str, &str, &str); 8] = [("move", "Select", "pointer"), ("line", "Line", "line"), ("rectangle", "Rectangle", "rectangle"), ("circle", "Circle", "circle"), ("arc", "Arc", "arc"), ("erase", "Take away", "trim"), ("corner", "Round", "roundedge"), ("offset", "Beside", "copies")];
/// what the bar over a selected thing can offer
const ACTS: [(&str, &str, &str); 8] = [("drawing", "Open the drawing", "sketch"), ("copy", "Copy", "copies"), ("repeat", "Repeat", "pattern"), ("mirror", "Mirror", "mirror"), ("part", "The whole part", "package"), ("remove", "Remove", "trash"), ("combine", "Combine", "combine"), ("flatten", "Flat bottom", "layflat")];
/// what can be made to fit to a thread
const MATES: [(&str, &str, &str); 3] = [("nut", "Nut", "hexnut"), ("cap", "Screw cap", "screwcap"), ("bolt", "Bolt", "screw")];
/// Values that are never below zero: a phone shows the keys for numbers, which often have no minus. Formulas are for Pro, and inches are typed
/// as "1 1/2" too: those get all keys.
const DIGITS: [&str; 21] = ["diameter", "width", "depth", "height", "top", "inner", "thickness", "letters", "room", "pitch", "gap", "deep", "wall", "length", "head", "head_deep", "teeth", "module", "bore", "count", "rows"];
/// rules between two things that are sizes
const SIZES: [&str; 5] = ["apart", "angle", "distance", "across", "up"];

fn t<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn list<'a>(v: &'a Value, k: &str) -> impl DoubleEndedIterator<Item = &'a Value> + Clone {
    v[k].as_array().map(Vec::as_slice).unwrap_or_default().iter()
}
fn point(v: &Value) -> Option<P3> {
    let l = v.as_array().filter(|l| l.len() == 3)?;
    Some([l[0].as_f64()?, l[1].as_f64()?, l[2].as_f64()?])
}
fn on(yes: bool) -> &'static str {
    if yes { "true" } else { "false" }
}

/// A sentence of the engine with its gaps filled: {"msg": "%1% parts", "args": ["2"]}.
pub fn sentence(v: &Value) -> String {
    let mut s = t(v, "msg").to_string();
    for (i, a) in list(v, "args").enumerate() { s = s.replace(&format!("%{}%", i + 1), a.as_str().unwrap_or("")); }
    s
}
pub fn said(v: &Value, k: &str) -> Option<String> {
    v[k].is_object().then(|| sentence(&v[k]))
}

// ---- where things are in the picture --------------------------------------------------------------------------------------------------------------

/// The eye of the 3D view: takes places of the design to the picture, as the page counts.
struct Eye<'a> {
    c: &'a [f64],
    room: P2,
}
impl Eye<'_> {
    fn of(d: &Design) -> Option<Eye<'_>> {
        (d.cam.len() == 21 && d.cam[19] > 0. && d.cam[20] > 0. && d.room.0 > 0.).then_some(Eye { c: &d.cam, room: d.room })
    }
    fn at(&self, p: P3) -> P2 {
        let c = self.c;
        let f = |r: usize| c[r] * p[0] + c[4 + r] * p[1] + c[8 + r] * p[2] + c[12 + r];
        let w = f(3);
        let w = if w.abs() < 1e-9 { 1e-9 } else { w };
        ((f(0) / w + 1.) / 2. * self.room.0, (1. - f(1) / w) / 2. * self.room.1)
    }
    fn from(&self) -> P3 {
        [self.c[16], self.c[17], self.c[18]]
    }
    /// How many points of the page a millimeter takes there.
    fn scale(&self, p: P3) -> f64 {
        let e = self.from();
        let v = [p[0] - e[0], p[1] - e[1], p[2] - e[2]];
        // some direction across the line of sight
        let u = if v[0].hypot(v[1]) > 1e-3 * v[2].abs() { [-v[1], v[0], 0.] } else { [1., 0., 0.] };
        let l = u[0].hypot(u[1]).max(1e-9);
        let (a, b) = (self.at(p), self.at([p[0] + u[0] / l, p[1] + u[1] / l, p[2]]));
        (a.0 - b.0).hypot(a.1 - b.1)
    }
    /// Is the side of the part that looks this way turned to the eye?
    fn sees(&self, at: P3, out: P3) -> bool {
        let e = self.from();
        (0..3).map(|i| (e[i] - at[i]) * out[i]).sum::<f64>() > 0.
    }
}

/// Is the whole box in the picture? Nothing when nobody can tell.
pub fn in_sight(d: &Design, low: P3, high: P3) -> Option<bool> {
    let eye = Eye::of(d)?;
    Some((0..8).all(|i| {
        let (x, y) = eye.at([if i & 1 == 0 { low[0] } else { high[0] }, if i & 2 == 0 { low[1] } else { high[1] }, if i & 4 == 0 { low[2] } else { high[2] }]);
        x >= 0. && y >= 0. && x <= d.room.0 && y <= d.room.1
    }))
}
/// The box around everything there is to see, when there is something.
pub fn bounds(v: &Value) -> Option<(P3, P3)> {
    point(&v["low"]).zip(point(&v["high"])).filter(|(l, h)| l != h)
}

const TAG: P2 = (84., 32.);
/// In the middle of its line, or beside it when the line is too short to be seen around the tag.
fn tag_spot(a: P2, b: P2) -> P2 {
    let l = (b.0 - a.0).hypot(b.1 - a.1);
    if l > TAG.0 * 1.2 { return ((a.0 + b.0) / 2., (a.1 + b.1) / 2.) }
    let u = if l > 1. { ((b.0 - a.0) / l, (b.1 - a.1) / l) } else { (1., 0.) };
    (b.0 + u.0 * TAG.0 * 0.7, b.1 + u.1 * TAG.0 * 0.7)
}
/// Tags of small things would lie on each other: the later ones move down until each can be read and hit.
fn apart(at: Vec<P2>) -> Vec<P2> {
    let mut out: Vec<P2> = Vec::with_capacity(at.len());
    for p in at {
        let mut q = p;
        // half a point less than a tag is high: moved down by its height it could still touch the other one after rounding, for ever
        while let Some(o) = out.iter().find(|o| (o.0 - q.0).abs() < TAG.0 && (o.1 - q.1).abs() < TAG.1 - 0.5) { q.1 = o.1 + TAG.1; }
        out.push(q);
    }
    out
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}
impl Rect {
    fn meets(&self, o: &Rect) -> bool {
        self.x < o.x + o.w && o.x < self.x + self.w && self.y < o.y + o.h && o.y < self.y + self.h
    }
}
/// Where something has to go to lie on none of `off`: up, else to the side, and where there is no room for either it stays.
fn clear(r: Rect, off: &[Rect], room: Rect) -> Rect {
    let free = |r: &Rect| !off.iter().any(|o| o.meets(r));
    let mut up = r;
    // each round ends above something it lay on, so it never comes back to it
    while up.y >= room.y {
        let Some(top) = off.iter().filter(|o| o.meets(&up)).map(|o| o.y).min_by(f64::total_cmp) else { return up };
        up.y = top - r.h - 2.;
    }
    let mut beside: Vec<f64> = off.iter().flat_map(|o| [o.x + o.w + 2., o.x - r.w - 2.]).filter(|x| *x >= room.x && x + r.w <= room.x + room.w).collect();
    beside.sort_by(|a, b| (a - r.x).abs().total_cmp(&(b - r.x).abs()));
    beside.into_iter().map(|x| Rect { x, ..r }).find(free).unwrap_or(r)
}

/// The sizes of the design that are seen from here: those of both sides of a shape are there, the side one looks at counts.
fn marks<'a>(v: &'a Value, eye: &Eye) -> Vec<&'a Value> {
    let all: Vec<&Value> = list(v, "marks").collect();
    let mut out: Vec<&Value> = Vec::new();
    for m in &all {
        if out.iter().any(|o| o["key"] == m["key"]) { continue }
        let mine = || all.iter().filter(|x| x["key"] == m["key"]);
        let seen = mine().find(|x| match (point(&x["side"]), point(&x["from_a"]), point(&x["from_b"])) {
            (Some(s), Some(a), Some(b)) => eye.sees([(a[0] + b[0]) / 2., (a[1] + b[1]) / 2., (a[2] + b[2]) / 2.], s),
            _ => true,
        });
        out.push(seen.or_else(|| mine().next()).unwrap_or(m));
    }
    out
}

/// The way of a line through the picture, for a path.
fn way(eye: &Eye, l: &Value, close: bool) -> String {
    let mut o = String::new();
    for (i, p) in l.as_array().into_iter().flatten().filter_map(point).enumerate() {
        let (x, y) = eye.at(p);
        let _ = write!(o, "{}{x:.1} {y:.1}", if i == 0 { 'M' } else { 'L' });
    }
    if close && !o.is_empty() { o.push('Z') }
    o
}
fn head(at: P2, from: P2, s: f64) -> String {
    let (dx, dy) = (at.0 - from.0, at.1 - from.1);
    let n = dx.hypot(dy).max(1e-4);
    let (x, y) = (dx / n, dy / n);
    format!("M{:.1} {:.1}L{:.1} {:.1}L{:.1} {:.1}Z", at.0, at.1, at.0 - x * s - y * s * 0.36, at.1 - y * s + x * s * 0.36, at.0 - x * s + y * s * 0.36, at.1 - y * s - x * s * 0.36)
}

/// What lies on the design in the picture and moves with it: the lines of a drawing, sizes with their arrows, handles, and the bar of what is
/// selected.
pub fn scene(s: &State) -> String {
    let d = &s.design;
    let v = &d.v;
    if v["leaf"].is_object() { return crate::paper::sheet(&d.paper) }
    let Some(eye) = Eye::of(d).filter(|_| v.is_object()) else { return String::new() };
    let mut o = format!(r#"<svg viewBox="0 0 {0:.0} {1:.0}" width="{0:.0}" height="{1:.0}" aria-hidden="true" focusable="false">"#, d.room.0, d.room.1);
    let mut twice = |class: &str, d: &str| if !d.is_empty() { let _ = write!(o, r#"<path class="halo {class}" d="{d}"/><path class="{class}" d="{d}"/>"#); };
    let pen = &v["pen"];
    if pen.is_object() {
        for a in list(pen, "areas") {
            let ways: String = list(a, "loops").map(|l| way(&eye, l, true)).collect();
            twice(if a["on"] == true { "ar on" } else { "ar" }, &ways);
        }
        for c in list(pen, "curves") {
            let mut k = String::from("cu");
            if c["help"] == true { k += " help" }
            if c["picked"] == true { k += " on" } else if pen["many"] == true && c["settled"] == true { k += " good" }
            twice(&k, &way(&eye, &c["points"], false));
        }
    }
    for l in list(v, "loose") { twice(if l["help"] == true { "cu thin help" } else { "cu thin" }, &way(&eye, &l["points"], false)); }
    if !pen.is_object() {
        // places of an opened model where its surface still runs through itself
        for b in list(&v["report"], "places") {
            let (Some(l), Some(h)) = (point(&b[0]), point(&b[1])) else { continue };
            let c = |i: usize| eye.at([if i & 1 == 0 { l[0] - 1. } else { h[0] + 1. }, if i & 2 == 0 { l[1] - 1. } else { h[1] + 1. }, if i & 4 == 0 { l[2] - 1. } else { h[2] + 1. }]);
            let w: String = (0..8usize).flat_map(|i| [1, 2, 4].into_iter().filter(move |b| i & b == 0).map(move |b| (i, i | b))).map(|(a, b)| { let (a, b) = (c(a), c(b)); format!("M{:.1} {:.1}L{:.1} {:.1}", a.0, a.1, b.0, b.1) }).collect();
            twice("bad", &w);
        }
    }
    for g in list(v, "guides") { twice("guide", &way(&eye, g, false)); }
    let sizes = marks(v, &eye);
    for m in &sizes {
        let (Some(a), Some(b)) = (point(&m["a"]), point(&m["b"])) else { continue };
        let (p, q) = (eye.at(a), eye.at(b));
        for (from, to) in [(&m["from_a"], p), (&m["from_b"], q)] {
            if let Some(f) = point(from).map(|f| eye.at(f)).filter(|f| (f.0 - to.0).hypot(f.1 - to.1) > 0.5) { twice("helps", &format!("M{:.1} {:.1}L{:.1} {:.1}", f.0, f.1, to.0, to.1)); }
        }
        twice("size", &format!("M{:.1} {:.1}L{:.1} {:.1}", p.0, p.1, q.0, q.1));
        twice("tip", &(head(p, q, 8.) + &head(q, p, 8.)));
    }
    for h in list(v, "handles") {
        let (Some(at), Some(dir)) = (point(&h["at"]), point(&h["dir"])) else { continue };
        if !eye.sees(at, dir) { continue }
        let l = 26. / eye.scale(at).max(1e-3);
        let (p, q) = (eye.at(at), eye.at([at[0] + dir[0] * l, at[1] + dir[1] * l, at[2] + dir[2] * l]));
        let n = (q.0 - p.0).hypot(q.1 - p.1).max(1.);
        twice("stem", &format!("M{:.1} {:.1}L{:.1} {:.1}", p.0, p.1, q.0, q.1));
        twice("pull", &head((q.0 + (q.0 - p.0) / n * 6., q.1 + (q.1 - p.1) / n * 6.), p, 15.));
    }
    for (l, class, r) in [("points", "dot", 3.5), ("picked_points", "dot on", 5.)] {
        for p in list(pen, l).filter_map(point) {
            let (x, y) = eye.at(p);
            twice(class, &format!("M{:.1} {:.1}h{w}v{w}h-{w}Z", x - r, y - r, w = 2. * r));
        }
    }
    o += "</svg>";
    // the tags with the numbers: a press on one opens the box to type in
    let unit = if v["inches"] == true { "in" } else { "mm" };
    let at = apart(sizes.iter().filter_map(|m| Some(tag_spot(eye.at(point(&m["a"])?), eye.at(point(&m["b"])?)))).collect());
    let mut taken = Vec::new();
    for (m, p) in sizes.iter().zip(at) {
        let (x, y) = (p.0.clamp(TAG.0 / 2., (d.room.0 - TAG.0 / 2.).max(TAG.0 / 2.)), p.1.clamp(TAG.1 / 2., (d.room.1 - TAG.1 / 2.).max(TAG.1 / 2.)));
        taken.push(Rect { x: x - TAG.0 / 2., y: y - TAG.1 / 2., w: TAG.0, h: TAG.1 });
        let (key, lead) = (esc(t(m, "key")), t(m, "lead"));
        let _ = write!(o, r#"<button class="tag" id="d-size-{key}" data-do="d-keys:{key}" aria-expanded="{}" style="left:{x:.0}px;top:{y:.0}px" aria-label="{}: {} {unit}">{}{}<small>{unit}</small></button>"#, on(d.keys.as_ref().is_some_and(|k| k.key == t(m, "key"))), esc(t(m, "name")), esc(t(m, "value")), if lead.is_empty() { String::new() } else { format!("{}\u{a0}", esc(lead)) }, esc(t(m, "value")));
    }
    o + &bar_of(s, &eye, &taken)
}

/// The bar over what is selected.
fn bar_of(s: &State, eye: &Eye, tags: &[Rect]) -> String {
    let (d, v) = (&s.design, &s.design.v);
    let Some(spot) = point(&v["spot"]) else { return String::new() };
    if v["armed"].is_string() || matches!(t(v, "selected"), "" | "none") || busy(d).is_some() || d.keys.is_some() { return String::new() }
    // a phone with its sheet half open: the little that is left of the picture is for the part, and the panel has the rest
    if s.phone && !s.lying && s.sheet > 0 { return String::new() }
    let many = v["parts"].as_u64().unwrap_or(0) > 1;
    let acts: Vec<_> = ACTS.iter().filter(|a| list(v, "actions").any(|x| x == a.0) && (a.0 != "combine" || many)).collect();
    let (x, y) = eye.at(spot);
    // about as wide as it will be: its name, and a button for each
    let w = (30. + 7.6 * t(v, "name").chars().count() as f64 + 42. * acts.len() as f64).min(d.room.0 - 8.);
    let top = d.top.min(d.room.1 - 50.).max(4.);
    let r = Rect { x: (x - w / 2.).clamp(4., (d.room.0 - w - 4.).max(4.)), y: (y - 44. - 40.).clamp(top, (d.room.1 - 50.).max(top)), w, h: 44. };
    let r = clear(r, tags, Rect { x: 4., y: top, w: d.room.0 - 8., h: d.room.1 });
    let mut o = format!(r#"<div class="chosen" id="d-chosen" role="toolbar" aria-label="{0}" style="left:{1:.0}px;top:{2:.0}px"><b>{0}</b>"#, esc(t(v, "name")), r.x, r.y);
    for (id, name, ic) in acts { let _ = write!(o, r#"<button id="d-act-{id}" data-do="{}" aria-label="{name}" title="{name}">{}</button>"#, if *id == "combine" { "d-combine:join".into() } else { format!("d-act:{id}") }, icon(ic)); }
    o + "</div>"
}

// ---- the tools ------------------------------------------------------------------------------------------------------------------------------------

/// The bar of the tools. While one draws they are the pens.
fn tools(s: &State) -> String {
    let v = &s.design.v;
    let parts = v["parts"].as_u64().unwrap_or(0);
    let armed = if v["pen"].is_object() { t(&v["pen"], "tool") } else { t(v, "armed") };
    let one = |x: &(&str, &str, &str), does: &str, able: bool| format!(r#"<button id="d-tool-{0}" data-do="d-{does}:{0}" aria-pressed="{1}" title="{2}"{3}>{4}<span>{2}</span></button>"#, x.0, on(armed == x.0), x.1, if able { "" } else { " disabled" }, icon(x.2));
    let mut groups: Vec<String> = Vec::new();
    if !s.phone {
        let b = |id: &str, name: &str, able: bool| format!(r#"<button id="d-{id}" data-do="d-{id}" title="{name}"{}>{}<span>{name}</span></button>"#, if able { "" } else { " disabled" }, icon(id));
        groups.push(b("undo", "Undo", v["can_undo"] == true) + &b("redo", "Redo", v["can_redo"] == true));
    }
    if v["pen"].is_object() {
        let more = v["pen"]["many"] == true;
        groups.push(one(&PENS[0], "pen", true));
        groups.push(PENS[1..5].iter().map(|p| one(p, "pen", true)).collect());
        groups.push(PENS[5..if more { 8 } else { 6 }].iter().map(|p| one(p, "pen", true)).collect());
    } else {
        // the ways to begin come first and are always in sight
        groups.push(one(&("draw", "Draw", "sketch"), "tool", true) + &one(&("open", "Open", "folder"), "tool", true));
        groups.push(one(&("hole", "Hole", "hole"), "tool", parts > 0) + &SHAPES.iter().map(|x| one(x, "tool", true)).collect::<String>());
        groups.push(EDGES.iter().map(|x| one(x, "tool", parts > 0)).collect());
        groups.push(one(&("combine", "Combine", "combine"), "tool", parts > 1) + &MORE[..if s.mode() == Mode::Easy { 2 } else { MORE.len() }].iter().map(|x| one(x, "tool", true)).collect::<String>());
    }
    format!(r#"<div class="tools all designs" role="toolbar" aria-label="{}">{}</div>"#, if v["pen"].is_object() { "Drawing tools" } else { "Design tools" }, groups.iter().map(|g| format!("<div>{g}</div>")).collect::<String>())
}

/// What the engine works on, or the page itself: words, percent (below 0: nobody knows), and whether it can be left.
pub fn busy(d: &Design) -> Option<(String, i64, bool)> {
    if let Some(b) = d.v["busy"].as_object().map(|_| &d.v["busy"]) { return Some((sentence(&b["what"]), b["percent"].as_i64().unwrap_or(-1), b["can_cancel"] == true)) }
    d.doing.as_ref().map(|t| (t.clone(), -1, false))
}

/// What lies still over the picture: tools, what to do next, and the box for a number.
pub fn over(s: &State) -> String {
    let (d, v) = (&s.design, &s.design.v);
    if v["leaf"].is_object() { return crate::paper::over(s) }
    let mut o = tools(s);
    let button = |id: &str, does: &str, name: &str| format!(r#"<button id="{id}" data-do="{does}">{}</button>"#, esc(name));
    if d.combining {
        o += &format!(r#"<div class="told" id="d-combining" role="group" aria-label="How to combine">{}</div>"#, [("join", "Join", "combine"), ("cut", "Cut away", "subtract"), ("common", "Keep the overlap", "touch")].map(|(id, name, ic)| format!(r#"<button id="d-combine-{id}" data-do="d-combine:{id}">{}{name}</button>"#, icon(ic))).concat());
    } else {
        let work = busy(d);
        let offer = v["offer"].as_object().filter(|_| work.is_none()).map(|_| &v["offer"]);
        let words = work.as_ref().map(|(w, p, _)| if *p >= 0 { format!("{w}  {p} %") } else { w.clone() }).or_else(|| said(v, "message")).or_else(|| offer.and_then(|x| said(x, "text"))).or_else(|| said(v, "hint"));
        if let Some(w) = words {
            let mut acts = String::new();
            if let Some(x) = offer { acts += &button("d-offer", &format!("d-act:{}", esc(t(x, "act"))), &said(x, "label").unwrap_or_default()); }
            if v["pen"].is_object() && !straight(d) { acts += &button("d-straight", "d-straight", "Look straight at it"); }
            if work.is_none() && list(v, "actions").any(|a| a == "inches") { acts += &button("d-inches", "d-act:inches", "From inches"); }
            else if work.as_ref().is_some_and(|b| b.2) { acts += &button("d-cancel", "d-cancel_open", "Cancel"); }
            else if v["armed"].is_string() && work.is_none() { acts += &button("d-cancel", "d-disarm", "Cancel"); }
            let _ = write!(o, r#"<div class="told" id="d-told" role="status"{}><p>{}</p>{acts}</div>"#, if work.is_some() { r#" aria-busy="true""# } else { "" }, esc(&w));
        }
    }
    if let Some((k, now)) = d.keys.as_ref().and_then(|k| Some((k, list(v, "values").find(|x| t(x, "key") == k.key)?))) {
        let (name, value, unit) = (esc(t(now, "name")), esc(t(now, "value")), esc(t(now, "unit")));
        // beside the size, where there is room
        let (w, h) = (226., 104.);
        let (x, y) = ((k.at.0 - w / 2.).clamp(6., (d.room.0 - w - 6.).max(6.)), (k.at.1 + 22.).clamp(6., (d.room.1 - h - 6.).max(6.)));
        let _ = write!(o, r#"<div class="keys" id="d-keys" role="group" aria-label="{name}" style="left:{x:.0}px;top:{y:.0}px"><label for="d-key">{name}<small>was {value}</small></label><div><span class="num"><input id="d-key" data-do="d-typed" inputmode="{}" value="{value}" aria-label="{name}, {unit}" autocomplete="off" enterkeyhint="done"><small>{unit}</small></span><button class="main" id="d-key-set" data-do="d-keys-set">Set</button></div></div>"#, keys_for(s, now));
    }
    o
}

/// Is the open drawing looked at straight on?
pub fn straight(d: &Design) -> bool {
    let (Some(out), Some(eye)) = (point(&d.v["pen"]["out"]), Eye::of(d)) else { return true };
    // both the eye and what it looks at lie on a line along the plane's own direction: two places one above the other are one in the picture
    let mid = point(&d.v["low"]).zip(point(&d.v["high"])).map_or([0.; 3], |(l, h)| [(l[0] + h[0]) / 2., (l[1] + h[1]) / 2., (l[2] + h[2]) / 2.]);
    let e = eye.from();
    let f = [e[0] - mid[0], e[1] - mid[1], e[2] - mid[2]];
    let n = f.iter().map(|x| x * x).sum::<f64>().sqrt().max(1e-9);
    // (the middle of the lines may lie a little beside the middle of the picture)
    (0..3).map(|i| f[i] / n * out[i]).sum::<f64>() > 0.985
}

fn keys_for(s: &State, v: &Value) -> &'static str {
    if s.mode() == Mode::Pro || v["unit"] == "in" || v["formula"].is_string() || !DIGITS.contains(&t(v, "key")) { "text" } else { "decimal" }
}

// ---- the panel --------------------------------------------------------------------------------------------------------------------------------------

/// The one main thing to do.
pub fn main_action(s: &State, id: &str) -> String {
    let v = &s.design.v;
    if v["leaf"].is_object() { return crate::paper::main_action(s, id) }
    let one = |does: &str, ic: &str, name: &str, able: bool| format!(r#"<button class="main" id="go{id}" data-do="{does}"{}>{}<span>{name}</span></button>"#, if able { "" } else { " disabled" }, icon(ic));
    if v["pen"].is_object() { return one("d-act:raise", "pull", "Pull up", v["pen"]["can_raise"] == true) }
    one("d-print", "onplate", "Print this", v["parts"].as_u64().unwrap_or(0) > 0 && busy(&s.design).is_none() && s.slicing.is_none())
}

fn field(does: &str, id: &str, name: &str, sub: &str, value: &str, unit: &str, keys: &str) -> String {
    let (name, value, unit) = (esc(name), esc(value), esc(unit));
    format!(r#"<label class="line-num"><span>{name}{}</span><span class="num"><input id="{}" data-do="{}" inputmode="{keys}" value="{value}" aria-label="{name}{}{unit}" autocomplete="off"><small>{unit}</small></span></label>"#, if sub.is_empty() { String::new() } else { format!("<code>{}</code>", esc(sub)) }, esc(id), esc(does), if unit.is_empty() { "" } else { ", " })
}
pub fn wide(id: &str, does: &str, ic: &str, name: &str, able: bool) -> String {
    format!(r#"<button class="wide" id="{id}" data-do="{does}"{}>{}<span>{}</span></button>"#, if able { "" } else { " disabled" }, if ic.is_empty() { String::new() } else { icon(ic) }, esc(name))
}
pub fn seg(name: &str, label: &str, items: &[(&str, &str)], now: &str, does: &str) -> String {
    let mut o = format!(r#"<div class="seg" id="{name}" role="radiogroup" aria-label="{label}">"#);
    for (id, text) in items { let _ = write!(o, r#"<label><input type="radio" name="{name}" id="{name}-{id}" data-do="{does}:{id}"{}><span>{text}</span></label>"#, if *id == now { " checked" } else { "" }); }
    o + "</div>"
}
pub fn section(title: &str, body: &str) -> String {
    if body.is_empty() { return String::new() }
    format!("<section>{}{body}</section>", if title.is_empty() { String::new() } else { format!("<h2>{}</h2>", esc(title)) })
}
pub fn note(text: &str) -> String {
    format!(r#"<p class="q">{}</p>"#, esc(text))
}
/// A number of the engine for people: at most so many digits after the point.
fn short(v: f64, digits: usize) -> String {
    let t = format!("{v:.digits$}");
    let t = if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.').to_string() } else { t };
    if t == "-0" { "0".into() } else { t }
}
fn length(mm: f64, inches: bool) -> String {
    if inches { units::short(mm, Unit::Inch, 1) } else { short(mm, 1) }
}
/// a volume in cubic centimeters or inches
fn volume(mm3: f64, inches: bool) -> String {
    if inches { format!("{} in\u{b3}", short(mm3 / 16387.064, 3)) } else { format!("{} cm\u{b3}", short(mm3 / 1000., 1)) }
}
pub fn sizes(v: &Value, inches: bool) -> Option<String> {
    let p = point(v)?;
    Some(format!("{} {}", p.map(|x| length(x, inches)).join(" \u{d7} "), if inches { "in" } else { "mm" }))
}

/// The panel beside the picture.
pub fn panel(s: &State) -> String {
    let (d, v) = (&s.design, &s.design.v);
    if !v.is_object() { return r#"<section class="wait" aria-busy="true"><p>Getting the design tool ready</p></section>"#.into() }
    if v["leaf"].is_object() { return crate::paper::panel(s) }
    if v["pen"].is_object() { return drawing(s) }
    let inches = v["inches"] == true;
    let empty = v["empty"] == true;
    let working = busy(d).is_some();
    let parts = v["parts"].as_u64().unwrap_or(0);
    let selected = !matches!(t(v, "selected"), "" | "none");
    let title = if selected { t(v, "name") } else if !t(v, "title").is_empty() { t(v, "title") } else if !empty { "Untitled part" } else if working { "A file is on its way" } else { "New part" };
    // the line under the name is colored while the part one sees is a first look
    let mut o = format!(r#"<header class="named{}"><h2 id="d-title">{}</h2>{}</header>"#, if v["first_look"] == true { r#" first" title="The exact part is being worked out"# } else { "" }, esc(title), if empty && !working { String::new() } else { format!(r#"<button class="quiet" id="d-new" data-do="d-new">{}<span>New part</span></button>"#, icon("newfile")) });
    // sizes of the whole design that have a name; everything that uses one follows it
    o += &section("Sizes", &list(v, "names").map(|n| field(&format!("d-name:{}", t(n, "name")), &format!("d-name-{}", t(n, "name")), t(n, "label"), "", t(n, "value"), t(n, "unit"), if s.mode() == Mode::Pro || n["unit"] == "in" { "text" } else { "decimal" })).collect::<String>());
    // what is selected
    let mut b = String::new();
    if let Some(p) = v["pick"].as_object().map(|_| &v["pick"]) {
        let opts: String = list(p, "options").enumerate().map(|(i, x)| format!(r#"<option value="{0}"{1}>{0}</option>"#, esc(x.as_str().unwrap_or("")), if p["now"] == i { " selected" } else { "" })).collect();
        let _ = write!(b, r#"<label class="line-num"><span>{}</span><select id="d-pick" data-do="d-pick">{opts}</select></label>"#, esc(t(p, "name")));
    }
    if let Some(x) = v["text"].as_str() { let _ = write!(b, r#"<label class="typed"><span>Text</span><input type="text" id="d-value-text" data-do="d-text" value="{}" autocomplete="off"></label>"#, esc(x)); }
    // the head of a screw hole is only there for those who ask for it
    for x in list(v, "values").filter(|x| (s.mode() != Mode::Easy || x["value"] != "0" || !t(x, "key").starts_with("head")) && (s.mode() == Mode::Pro || x["value"] != "0" || x["key"] != "other")) {
        b += &field(&format!("d-set:{}", t(x, "key")), &format!("d-value-{}", t(x, "key")), t(x, "name"), &x["formula"].as_str().map_or(String::new(), |f| format!("= {f}")), t(x, "value"), t(x, "unit"), keys_for(s, x));
    }
    let kind = t(v, "kind");
    if matches!(kind, "round" | "bevel") { b += "<h3>The edge gets</h3>"; b += &seg("d-edge", "The edge gets", &[("round", "Round"), ("bevel", "Bevel")], kind, "d-edge"); }
    if let Some(how) = v["how"].as_str() { b += "<h3>This shape</h3>"; b += &seg("d-how", "This shape", &[("adds", "Adds"), ("cuts", "Cuts"), ("new", "Separate")], how, "d-how"); }
    if let Some(now) = v["again"].as_str() {
        if matches!(now, "both" | "apart" | "only") { b += "<h3>The mirrored half</h3>"; b += &seg("d-again", "The mirrored half", &[("both", "Joined"), ("apart", "Separate"), ("only", "Only it")], now, "d-keep"); }
        else {
            b += "<h3>More of it</h3>";
            b += &seg("d-again", "More of it", &[("row", "Row"), ("grid", "Grid"), ("round", "Circle"), ("mirror", "Mirror")], if now == "across" { "mirror" } else { now }, "d-many");
            if matches!(now, "mirror" | "across") { b += &wide("d-across", "d-act:across", "", if now == "mirror" { "Front to back instead" } else { "Left to right instead" }, true); }
        }
    }
    // only a part of the pin or hole: from which end
    if kind == "thread" && list(v, "values").any(|x| x["key"] == "length" && x["value"] != "0") { b += &wide("d-other_end", "d-act:other_end", "", "From the other end", true); }
    if list(v, "mates").next().is_some() {
        let l: String = MATES.iter().filter(|m| list(v, "mates").any(|x| x == m.0)).map(|(id, name, ic)| wide(&format!("d-mate-{id}"), &format!("d-act:mate:{id}"), ic, name, !working)).collect();
        let _ = write!(b, r#"<h3>Make what fits</h3><div class="two">{l}</div>"#);
    }
    for l in list(v, "filament") { b += &note(&sentence(l)); }
    o += &section("", &b);
    if parts > 0 {
        let size = sizes(&v["size"], inches).unwrap_or_default();
        o += &section(&if parts == 1 { "The whole part".to_string() } else { format!("All {parts} parts") }, &format!(r#"<dl class="facts"><div><dt>Size</dt><dd id="d-whole">{}</dd></div><div><dt>Volume</dt><dd>{}</dd></div></dl>{}"#, esc(&size), volume(v["volume"].as_f64().unwrap_or(0.), inches), wide("d-paper", "d-paper", "drawing", "Drawing on paper", !working)));
        o += &crate::cut_open::panel(v);
    }
    if v["lesson"].is_null() && !empty { o += &section("From the plate", &d.along.iter().map(|l| note(l)).collect::<String>()); }
    o += &source(s, working, parts, inches);
    if v["drawing"] == true && parts == 0 { o += &save_drawing(); }
    if s.mode() != Mode::Easy && list(v, "steps").next().is_some() {
        let l: String = list(v, "steps").enumerate().map(|(i, x)| format!(r#"<li{}><span>{}  {}</span><button class="quiet" id="d-step-{3}" data-do="d-select:{3}">Show</button></li>"#, if x["left_out"] == true { r#" class="bad""# } else { "" }, i + 1, esc(t(x, "name")), x["id"])).collect();
        o += &section("Steps", &format!(r#"<ol class="steps">{l}</ol>"#));
    }
    let notes: String = list(v, "steps").filter(|x| x["note"].is_object()).map(|x| format!(r#"<div class="note {}">{}<div><b>{}</b><p>{}</p><p><button data-do="d-select:{}">Show</button></p></div></div>"#, if x["left_out"] == true { "bad" } else { "warn" }, icon("warn"), esc(t(x, "name")), esc(&sentence(&x["note"])), x["id"])).collect();
    o += &section("", &notes);
    if empty && !working { o += &begin(s); }
    o
}

/// On an empty sheet: how to begin.
fn begin(s: &State) -> String {
    let l = &s.design.lessons;
    if l.is_empty() { return String::new() }
    let mut o = String::new();
    for x in l {
        let (at, of) = (x["at"].as_u64().unwrap_or(0), list(x, "steps").count() as u64);
        let how = if at >= of { "Done".into() } else if at > 0 { format!("Step {} of {of}", at + 1) } else { format!("{} min", x["minutes"]) };
        let _ = write!(o, r#"<li><button class="row" id="d-lesson-{0}" data-do="d-lesson:{0}"><span><b>{1}</b><small>{2}</small></span><small class="n">{how}</small></button></li>"#, esc(t(x, "id")), esc(t(x, "title")), esc(t(x, "about")));
    }
    section("Learn it", &format!(r#"<p class="q">A lesson points at the next thing to press and waits until it is done. What you are working on is put aside and comes back afterwards.</p><ul class="lessons">{o}</ul>"#))
}

/// A model that was opened: where it is from, what its license allows, what was changed on it.
fn source(s: &State, working: bool, parts: u64, inches: bool) -> String {
    let v = &s.design.v;
    let x = &v["source"];
    let mut b = String::new();
    if !t(x, "name").is_empty() {
        let _ = write!(b, "<b>{}</b>", esc(t(x, "name")));
        let site = t(x, "page").split("://").last().unwrap_or("").split('/').next().unwrap_or("").trim_start_matches("www.").to_string();
        for (lead, w) in [("From", site.as_str()), ("By", t(x, "author")), ("License:", t(x, "license"))] { if !w.is_empty() { b += &note(&format!("{lead} {w}")); } }
        if let Some(a) = said(v, "allows") { b += &note(&a); }
        let r = &v["report"];
        for l in list(r, "lines") { b += &note(&sentence(l)); }
        if list(r, "lines").next().is_some() {
            let far = r["largest_distance"].as_f64().unwrap_or(0.);
            b += &note(&if far < 0.0005 { "Preparing it did not move the surface.".to_string() } else { format!("Preparing it moved the surface by {} mm at most.", short(far, 3)) });
        }
    }
    if v["original"] == true {
        let c = &v["compared"];
        if parts > 0 { b += &wide("d-compare", if c.is_object() { "d-compare:off" } else { "d-compare:on" }, "compare", if c.is_object() { "Hide the changes" } else { "Show the changes" }, !working); }
        if c.is_object() {
            let f = |k: &str| c[k].as_f64().unwrap_or(0.);
            let _ = write!(b, r#"<ul class="diff"><li class="added"><i></i>Added<b>{}</b></li><li class="gone"><i></i>Taken away<b>{}</b></li></ul>"#, volume(f("added"), inches), volume(f("removed"), inches));
            b += &note(&format!("Before: {}, {}", sizes(&c["size"], inches).unwrap_or_default(), volume(f("volume"), inches)));
        }
        b += &wide("d-original", "d-original", "reset", "Back to the original", !working);
    }
    if s.mode() == Mode::Pro && s.design.settled && v["original"] == true { b += r#"<p class="q">Models are prepared the way you chose. <button class="chip" id="d-ask-again" data-do="d-ask-again">Ask again</button></p>"#; }
    section(if t(x, "name").is_empty() { "" } else { "Opened model" }, &b)
}

/// A drawing is worth something without a part too: for a laser, for another program, for paper.
fn save_drawing() -> String {
    section("Save the drawing", &format!(r#"<div class="three">{}</div>{}"#, ["DXF", "SVG", "PDF"].map(|k| wide(&format!("d-save-{}", k.to_lowercase()), &format!("d-save:{}", k.to_lowercase()), "", k, true)).concat(), note("The PDF has the real size when it is printed at 100 %.")))
}

/// What belongs to an open drawing: its sizes, what one can do with the line that is picked, and the ways out.
fn drawing(s: &State) -> String {
    let v = &s.design.v;
    let p = &v["pen"];
    let many = p["many"] == true;
    let mut o = format!(r#"<header class="named"><h2 id="d-title">Drawing</h2><button class="quiet" id="d-done" data-do="d-act:done">{}<span>Done</span></button></header>"#, icon("check"));
    let picked = list(p, "curves").filter(|c| c["picked"] == true).count();
    let several = picked + list(p, "picked_points").count() > 1;
    let offers = || -> String {
        let of = |sizes: bool| -> String { list(p, "offers").filter(|x| SIZES.contains(&t(x, "id")) == sizes).map(|x| format!(r#"<button class="chip" id="d-rule-{0}" data-do="d-act:rule:{0}">{1}</button>"#, esc(t(x, "id")), esc(&sentence(&x["name"])))).collect() };
        [("Make it", of(false)), ("Add a size", of(true))].into_iter().map(|(h, l)| if l.is_empty() { l } else { section(h, &format!(r#"<div class="offers">{l}</div>"#)) }).collect()
    };
    // several things are picked for a rule: then the rules come first
    if several { o += &offers(); }
    // four corners have four times a "Radius": where a name is there more than once, the engine's key tells the fields apart
    let called = |x: &Value| { let name = t(x, "name"); let id = format!("d-value-{}", name.replace(' ', "_")); if list(v, "values").filter(|y| t(y, "name") == name).count() > 1 { format!("{id}-{}", esc(t(x, "key"))) } else { id } };
    let mut b: String = list(v, "values").map(|x| field(&format!("d-set:{}", t(x, "key")), &called(x), t(x, "name"), &x["formula"].as_str().map_or(String::new(), |f| format!("= {f}")), t(x, "value"), t(x, "unit"), "text")).collect();
    if b.is_empty() { b = note(if list(p, "curves").next().is_none() { "Sizes appear here while you draw." } else if many { "Select a line for its size, or several things for a rule." } else { "Select a line to see its size." }); }
    o += &section("", &b);
    if !several { o += &offers(); }
    let rules: String = list(p, "rules").map(|x| format!(r#"<li><span>{0}</span><button class="quiet square" id="d-unsay-{1}" data-do="d-act:unsay:{1}" aria-label="Take away: {0}">{2}</button></li>"#, esc(&sentence(&x["name"])), esc(t(x, "id")), icon("close"))).collect();
    if !rules.is_empty() { o += &section("What holds here", &format!(r#"<ul class="steps">{rules}</ul>"#)); }
    // how much is open, what green means, and what to do about it
    if many && list(p, "curves").next().is_some() {
        let free = p["free"].as_u64().unwrap_or(0);
        o += &section("", &if free == 0 { format!(r#"<b class="good">Everything is settled</b>{}"#, note("No line can move by accident. Sizes can still be changed.")) } else { format!("<b>Not fixed yet: {free}</b>{}", note("Green lines are settled. For the others type a size, pick lines for a rule, or keep a corner in place.")) });
    }
    let mut b = wide("d-turn_around", "d-act:turn_around", "turn", "Turn around a line", p["can_turn"] == true);
    if p["picked"] == true {
        if s.mode() != Mode::Easy || p["help"] == true { b += &wide("d-help", "d-act:help", "line", if p["help"] == true { "Make it an outline again" } else { "Only a help line" }, true); }
        b += &wide("d-take", "d-act:take", "trash", if picked > 1 { "Remove these lines" } else { "Remove this line" }, true);
    }
    o += &section("", &b);
    if list(p, "curves").next().is_some() { o += &save_drawing(); }
    o
}

/// What a closed sheet of a phone still says.
pub fn info(s: &State) -> (String, String) {
    let v = &s.design.v;
    let name = if !matches!(t(v, "selected"), "" | "none") { t(v, "name") } else if t(v, "title").is_empty() { if v["empty"] == false { "Untitled part" } else { "New part" } } else { t(v, "title") };
    (esc(name), if v["leaf"].is_object() { "On paper".into() } else if v["pen"].is_object() { "Drawing".into() } else { sizes(&v["size"], v["inches"] == true).filter(|_| v["parts"].as_u64().unwrap_or(0) > 0).unwrap_or_else(|| "Shapes, drawings, lessons".into()) })
}

// ---- the lessons ------------------------------------------------------------------------------------------------------------------------------------

/// The card of the lesson that runs, in the place of the guide's card. Its steps go on by themselves.
pub fn card(s: &State) -> Option<String> {
    let l = s.design.v["lesson"].as_object().filter(|_| s.tab == Tab::Design).map(|_| &s.design.v["lesson"])?;
    let (at, of) = (l["at"].as_u64().unwrap_or(0) + 1, l["of"].as_u64().unwrap_or(1));
    let next = if at >= of { r#"<button class="wide" id="d-next" data-do="d-lesson_next">Finish</button>"# } else if l["waits"] == true { r#"<button class="quiet" id="d-next" data-do="d-lesson_next">Do it for me</button>"# } else { r#"<button class="wide" id="d-next" data-do="d-lesson_next">Next</button>"# };
    Some(format!(r#"<p class="at"><b>{}</b><small>{at} of {of}</small></p><div class="said"><h2>{}</h2><p>{}</p></div><div class="acts">{next}</div><button class="quiet square" id="guide-close" data-do="d-lesson_leave" aria-label="Leave this lesson">{}</button>"#, esc(t(l, "title")), esc(t(l, "name")), esc(t(l, "text")), icon("close")))
}
/// The same for a screen reader.
pub fn spoken(v: &Value) -> String {
    let l = &v["lesson"];
    if l.is_object() { format!("Step {}: {}. {}", l["at"].as_u64().unwrap_or(0) + 1, t(l, "name"), t(l, "text")) } else { String::new() }
}
/// Which step it is, for what is done once for each.
pub fn step(s: &State) -> String {
    let l = &s.design.v["lesson"];
    if l.is_object() { format!("{} {}", t(l, "id"), l["at"]) } else { String::new() }
}
/// Where the control of the step is, the best place first. Nothing when no lesson runs.
pub fn marks_of_step(s: &State) -> Option<Vec<String>> {
    let l = s.design.v["lesson"].as_object().filter(|_| s.tab == Tab::Design && s.dialog.is_none()).map(|_| &s.design.v["lesson"])?;
    let (what, id) = t(l, "target").split_once(':').unwrap_or((t(l, "target"), ""));
    let one = |x: &str| vec![x.to_string()];
    Some(match what {
        "hint" => one("#d-told"),
        "main" => vec!["#go".into(), "#go2".into()],
        "undo" | "redo" => vec![format!("#d-{what}"), format!("#{what}")],
        // a rule is offered when the lines for it are picked: until then the sentence says what to do
        "rule" => vec![format!("#d-rule-{id}"), "#d-told".into()],
        "tool" | "size" | "name" => vec![format!("#d-{what}-{id}")],
        "value" => { let id = id.replace(' ', "_"); vec![format!(".num:has(#d-value-{id})"), format!("#d-value-{id}"), format!("#d-size-{id}")] }
        "act" => match id.split_once(':') { Some((_, mate)) => vec![format!("#d-mate-{mate}")], None => vec![format!("#d-act-{id}"), format!("#d-{id}")] },
        "mode" => vec![".modes label:has(#mode-middle)".into(), "#mode-now".into()],
        "" => vec![],
        // how, again, done, paper, pick
        x => vec![format!("#d-{x}")],
    })
}

/// The part of the plate that "Edit" means: the first one that is chosen (a design of several parts comes onto the plate with all of them chosen, and
/// each of them leads to it), or the only one there is.
pub fn to_edit(s: &State) -> Option<(usize, Value)> {
    let parts = s.parts();
    let n = (0..parts.len()).find(|i| s.chosen(*i)).or((parts.len() == 1).then_some(0))?;
    Some((n, parts[n].clone()))
}

/// What is on an object of the plate besides its shape: said before anything is done to it.
pub fn goes_along(o: &Value) -> Vec<String> {
    let painted: Vec<&str> = [("supports_painted", "supports"), ("seam_painted", "seams"), ("mm_painted", "colors"), ("fuzzy_painted", "fuzzy skin"), ("ironing_painted", "ironing")].iter().filter(|x| o[x.0] == true).map(|x| x.1).collect();
    let mut l = Vec::new();
    if let Some((last, first)) = painted.split_last() {
        let names = if first.is_empty() { last.to_string() } else { format!("{} and {last}", first.join(", ")) };
        l.push(format!("Painted {names} stay where the surface stays, also when the part is moved or turned. On faces you pull or take away the paint goes."));
    }
    if o["variable_layer_height"] == true { l.push("Layer heights that vary are set back when the part gets higher or lower.".into()) }
    if list(o, "volumes").any(|v| v["text"] == true || v["svg"] == true) { l.push("A text or drawing from the plate becomes a plain shape as soon as you change it here.".into()) }
    l
}

/// What was lost when the part went back to the plate: paint on faces that were changed, layer heights that varied. `r` is the answer of "cad.print".
pub fn lost(r: &Value) -> Option<Notice> {
    let said: Vec<String> = [("supports", "supports"), ("seam", "seams"), ("color", "colors"), ("fuzzy", "fuzzy skin"), ("ironing", "ironing")].iter().filter_map(|(k, name)| {
        let x = r["paint_lost"][k].as_f64().filter(|x| *x > 0.)?;
        Some(if x > 0.995 { format!("all {name}") } else { format!("{} % of the {name}", ((x * 100.) as i64).max(1)) })
    }).collect();
    let heights = r["heights_lost"] == true;
    let more = "The part has another height, so its varying layer heights were set back. Undo brings them back.";
    if said.is_empty() { return heights.then(|| Notice::new(Tone::Info, "The layer heights were set back", more, &[])) }
    Some(Notice::new(Tone::Info, "Painting went with the faces that were changed", format!("{}. Undo brings it back.{}", said.join(", "), if heights { format!(" {more}") } else { String::new() }), &[]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// as the engine says it after a box was placed
    fn sample() -> State {
        let mut s = crate::state::tests::sample();
        s.tab = Tab::Design;
        s.design.v = json!({"title": "", "empty": false, "selected": "shape", "name": "Box", "how": "new", "kind": "box", "parts": 1, "inches": false, "size": [20.0, 30.0, 10.0], "volume": 6000.0, "spot": [0.0, 0.0, 10.0],
            "can_undo": true, "can_redo": false, "actions": ["copy", "repeat", "mirror", "part", "remove"], "armed": null, "hint": null, "message": null, "busy": null, "low": [-10.0, -15.0, 0.0], "high": [10.0, 15.0, 10.0],
            "values": [{"key": "width", "name": "Width", "value": "20", "unit": "mm", "formula": null}, {"key": "depth", "name": "Depth", "value": "30", "unit": "mm", "formula": "Width + 10"}, {"key": "x", "name": "To the right", "value": "0", "unit": "mm"}],
            "handles": [{"id": "height", "at": [0.0, 0.0, 10.0], "dir": [0.0, 0.0, 1.0]}, {"id": "below", "at": [0.0, 0.0, 0.0], "dir": [0.0, 0.0, -1.0]}],
            "marks": [{"key": "width", "name": "Width", "value": "20", "lead": "", "a": [-10.0, -20.0, 0.0], "b": [10.0, -20.0, 0.0], "from_a": [-10.0, -15.0, 0.0], "from_b": [10.0, -15.0, 0.0], "side": [0.0, -1.0, 0.0]},
                      {"key": "width", "name": "Width", "value": "20", "lead": "", "a": [-10.0, 20.0, 0.0], "b": [10.0, 20.0, 0.0], "from_a": [-10.0, 15.0, 0.0], "from_b": [10.0, 15.0, 0.0], "side": [0.0, 1.0, 0.0]}],
            "steps": [{"id": 1, "name": "Box", "note": null, "left_out": false}], "source": {}, "settled": true, "scene": 3, "drawn": 3});
        // from the front and above, a picture of 800 x 600
        s.design.cam = camera([0., -100., 60.], (800., 600.));
        s.design.room = (800., 600.);
        s
    }
    /// a plain camera that looks at the middle of the design
    fn camera(eye: P3, size: P2) -> Vec<f64> {
        let n = |v: P3| { let l = v.iter().map(|x| x * x).sum::<f64>().sqrt(); v.map(|x| x / l) };
        let x = |a: P3, b: P3| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let dot = |a: P3, b: P3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let f = n([-eye[0], -eye[1], -eye[2]]);
        let r = n(x(f, [0., 0., 1.]));
        let u = x(r, f);
        let (near, far, k) = (1., 1000., 1. / (15f64.to_radians()).tan());
        let view = [[r[0], r[1], r[2], -dot(r, eye)], [u[0], u[1], u[2], -dot(u, eye)], [-f[0], -f[1], -f[2], dot(f, eye)], [0., 0., 0., 1.]];
        let proj = [[k * size.1 / size.0, 0., 0., 0.], [0., k, 0., 0.], [0., 0., -(far + near) / (far - near), -2. * far * near / (far - near)], [0., 0., -1., 0.]];
        let mut out = Vec::new();
        for c in 0..4 { for r in 0..4 { out.push((0..4).map(|i| proj[r][i] * view[i][c]).sum::<f64>()); } }
        out.extend(eye);
        out.extend([size.0, size.1]);
        out
    }

    #[test]
    fn the_picture_and_the_page_agree() {
        let s = sample();
        let e = Eye::of(&s.design).unwrap();
        let near = |a: P2, b: P2| assert!((a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01, "{a:?} {b:?}");
        near(e.at([0., 0., 0.]), (400., 300.));
        // right is right, up is up
        assert!(e.at([10., 0., 0.]).0 > 400. && e.at([0., 0., 10.]).1 < 300. && e.at([0., 50., 0.]).1 < 300.);
        assert!(e.sees([0., -15., 5.], [0., -1., 0.]) && !e.sees([0., 15., 5.], [0., 1., 0.]));
        // a picture with twice the points on a fine screen is as large on the page
        let mut fine = s.design.clone();
        fine.cam[19] = 1600.;
        fine.cam[20] = 1200.;
        near(Eye::of(&fine).unwrap().at([3., 4., 5.]), e.at([3., 4., 5.]));
        // 1 mm where one looks at: 600 points are twice the tangent of 15 degrees times the distance
        let far = (100f64.powi(2) + 60f64.powi(2)).sqrt();
        assert!((e.scale([0., 0., 0.]) - 600. / (2. * far * 15f64.to_radians().tan())).abs() < 0.05);
        assert_eq!(bounds(&s.design.v), Some(([-10., -15., 0.], [10., 15., 10.])));
        assert_eq!((in_sight(&s.design, [-10., -15., 0.], [10., 15., 10.]), in_sight(&s.design, [-10., -15., 0.], [10., 15., 90.])), (Some(true), Some(false)));
    }

    #[test]
    fn sizes_are_shown_on_the_side_that_is_seen() {
        let s = sample();
        let h = scene(&s);
        crate::view::tests::sound(&h);
        assert_eq!(h.matches(r#"id="d-size-width""#).count(), 1);
        assert!(h.contains(r#"aria-label="Width: 20 mm""#), "{h}");
        // the arrow at the top is there, the one below is not
        assert_eq!(h.matches(r#"class="pull""#).count(), 1);
        // the bar over the part has what the engine offers, and Combine only with several parts
        assert!(h.contains("d-act:mirror") && !h.contains("d-combine"));
        let mut armed = s.clone();
        armed.design.v["armed"] = "hole".into();
        assert!(!scene(&armed).contains("d-chosen"));
        let mut none = s;
        none.design.cam.clear();
        assert_eq!(scene(&none), "");
    }

    #[test]
    fn tags_keep_apart_and_the_bar_keeps_off_them() {
        // the same numbers each time
        let mut seed = 7u64;
        let mut r = |to: f64| { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (seed >> 33) as f64 / (1u64 << 31) as f64 * to };
        for _ in 0..20_000 {
            let n = 2 + r(6.) as usize;
            let at = apart((0..n).map(|_| (400. + r(60.), 300. + r(200.))).collect());
            for i in 0..n { for k in 0..i { assert!((at[i].0 - at[k].0).abs() >= TAG.0 || (at[i].1 - at[k].1).abs() >= TAG.1 - 0.51, "{at:?}"); } }
            let room = Rect { x: 4., y: r(100.), w: 380., h: 600. };
            let bar = Rect { x: 4. + r(140.), y: room.y + r(300.), w: 120. + r(120.), h: 44. };
            let off: Vec<Rect> = (0..n).map(|_| Rect { x: r(330.), y: r(500.), w: TAG.0, h: TAG.1 }).collect();
            let to = clear(bar, &off, room);
            assert!(to == bar || !off.iter().any(|o| o.meets(&to)), "{bar:?} {off:?} {to:?}");
            assert!(to.y >= room.y && to.y <= bar.y && to.x >= room.x && to.x + to.w <= room.x + room.w + 1e-9);
        }
    }

    #[test]
    fn the_panel_says_what_the_engine_says() {
        let mut s = sample();
        let h = panel(&s);
        crate::view::tests::sound(&h);
        assert!(!h.contains("worked out"));
        s.design.v["first_look"] = json!(true);
        assert!(panel(&s).contains(r#"<header class="named first" title="The exact part is being worked out">"#));
        for x in [r#"id="d-value-width""#, "= Width + 10", "20 × 30 × 10 mm", "6 cm³", r#"id="d-how-new" data-do="d-how:new" checked"#, "Drawing on paper", "New part"] { assert!(h.contains(x), "{x}: {h}"); }
        // the keys of a phone: numbers where nothing below zero is possible, all for what may be, and for formulas
        assert!(h.contains(r#"data-do="d-set:width" inputmode="decimal""#) && h.contains(r#"data-do="d-set:x" inputmode="text""#) && h.contains(r#"data-do="d-set:depth" inputmode="text""#));
        // the steps are for those who want more than Easy
        assert!(!h.contains("<h2>Steps</h2>"));
        s.choice.mode = "middle".into();
        assert!(panel(&s).contains("<h2>Steps</h2>") && over(&s).contains("d-tool-gear") && main_action(&s, "").contains("Print this"));
        s.choice.mode = "easy".into();
        assert!(over(&s).contains("d-tool-wedge") && !over(&s).contains("d-tool-gear"));
        // a text from outside is text
        s.design.v["title"] = "<img src=x>".into();
        s.design.v["selected"] = "none".into();
        assert!(!panel(&s).contains("<img"));
        s.design.v["inches"] = true.into();
        assert!(panel(&s).contains(" in</dd>"));
    }

    #[test]
    fn what_is_said_and_what_can_be_done_about_it() {
        let mut s = sample();
        assert!(!over(&s).contains("d-told"));
        s.design.v["hint"] = json!({"msg": "Touch the face the %1% goes into.", "args": ["hole"]});
        s.design.v["armed"] = "hole".into();
        let h = over(&s);
        crate::view::tests::sound(&h);
        assert!(h.contains("Touch the face the hole goes into.") && h.contains(r#"data-do="d-disarm""#) && h.contains(r#"id="d-tool-hole" data-do="d-tool:hole" aria-pressed="true""#), "{h}");
        s.design.v["busy"] = json!({"what": {"msg": "Hollowing out", "args": []}, "percent": 44, "can_cancel": true, "opens": false});
        let h = over(&s);
        assert!(h.contains("Hollowing out  44 %") && h.contains("d-cancel_open") && main_action(&s, "").contains("disabled"));
        s.design.v["busy"] = Value::Null;
        s.design.keys = Some(Keys { key: "width".into(), at: (790., 590.) });
        let h = over(&s);
        crate::view::tests::sound(&h);
        // the box stays inside of the picture
        assert!(h.contains(r#"id="d-keys""#) && h.contains("left:568px;top:490px"), "{h}");
        // a value that is gone has no box
        s.design.keys = Some(Keys { key: "gone".into(), at: (0., 0.) });
        assert!(!over(&s).contains(r#"id="d-keys""#));
    }

    #[test]
    fn a_drawing_has_its_own_tools_and_panel() {
        let mut s = sample();
        s.choice.mode = "middle".into();
        s.design.v["pen"] = json!({"tool": "line", "many": true, "free": 3, "out": [0.0, 0.0, 1.0], "can_raise": true, "can_turn": false, "picked": true, "help": false, "points": [[0.0, 0.0, 0.0]], "picked_points": [],
            "curves": [{"points": [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]], "picked": true, "help": false, "settled": false}, {"points": [[10.0, 0.0, 0.0], [10.0, 10.0, 0.0]], "picked": false, "help": false, "settled": true}],
            "areas": [{"loops": [[[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0]]], "on": true}], "offers": [{"id": "level", "name": {"msg": "Level", "args": []}}, {"id": "apart", "name": {"msg": "Distance", "args": []}}], "rules": [{"id": "r4", "name": {"msg": "Square", "args": []}}]});
        let (p, o, g) = (panel(&s), over(&s), scene(&s));
        for h in [&p, &o, &g] { crate::view::tests::sound(h); }
        assert!(p.contains("Not fixed yet: 3") && p.contains("d-act:rule:level") && p.contains("Add a size") && p.contains("d-act:unsay:r4") && p.contains("Remove this line") && p.contains("d-save:dxf"), "{p}");
        assert!(o.contains("d-pen:offset") && !o.contains("d-tool:box") && main_action(&s, "").contains("Pull up"));
        assert!(g.contains(r#"class="cu on""#) && g.contains(r#"class="cu good""#) && g.contains(r#"class="ar on""#));
        // seen from the side it can be turned back to
        assert!(o.contains("d-straight") || !o.contains("d-told"));
        s.design.v["hint"] = json!({"msg": "Touch where the line begins.", "args": []});
        assert!(over(&s).contains("d-straight"));
        s.design.cam = camera([0., -1., 150.], (800., 600.));
        assert!(!over(&s).contains("d-straight"));
    }

    #[test]
    fn an_opened_model_says_where_it_is_from() {
        let mut s = sample();
        s.design.v["source"] = json!({"name": "Bracket", "page": "https://www.printables.com/model/1", "license": "CC BY", "author": "Somebody"});
        s.design.v["original"] = true.into();
        s.design.v["report"] = json!({"lines": [{"msg": "%1% faces were found.", "args": ["12"]}], "largest_distance": 0.0, "places": [[[0.0, 0.0, 0.0], [1.0, 1.0, 1.0]]]});
        s.design.v["compared"] = json!({"added": 1500.0, "removed": 0.0, "size": [20.0, 20.0, 20.0], "volume": 8000.0});
        s.design.along = vec!["Painted colors stay.".into()];
        let h = panel(&s);
        crate::view::tests::sound(&h);
        for x in ["From printables.com", "By Somebody", "License: CC BY", "12 faces were found.", "did not move the surface", "Hide the changes", "1.5 cm³", "Before: 20 × 20 × 20 mm, 8 cm³", "Back to the original", "Painted colors stay."] { assert!(h.contains(x), "{x}: {h}"); }
        assert!(scene(&s).contains(r#"class="bad""#));
    }

    #[test]
    fn pro_is_asked_how_a_model_is_prepared() {
        let mut r = Ready { name: "a<b>.stl".into(), triangles: 12345, file: true, ..Default::default() };
        crate::view::tests::sound(&ready(&r));
        assert!(ready(&r).contains("a&lt;b&gt;.stl, a mesh of 12") && !ready(&r).contains("Unit of the file"));
        assert_eq!(r.how(), json!({}));
        for (k, v) in [("way", "steps"), ("repair", "false"), ("tolerance", "2"), ("unit", "2"), ("remember", "true")] { r.choose(k, v); }
        crate::view::tests::sound(&ready(&r));
        assert!(ready(&r).contains("Unit of the file"));
        assert_eq!(r.how(), json!({"repair": false, "find_faces": true, "tolerance": 0.05, "unit": "in"}));
        // a part of the plate has its unit
        r.file = false;
        assert_eq!(r.how(), json!({"repair": false, "find_faces": true, "tolerance": 0.05}));
        r.choose("faces", "false");
        assert!(!ready(&r).contains("How far"));
        r.choose("way", "as_is");
        assert_eq!(r.how(), json!({"repair": false, "find_faces": false}));
    }

    #[test]
    fn what_was_lost_is_said() {
        assert!(lost(&json!({"objects": []})).is_none() && lost(&json!({"paint_lost": {"seam": 0.0}})).is_none());
        let n = lost(&json!({"paint_lost": {"supports": 1.0, "color": 0.004}, "heights_lost": true})).unwrap();
        assert!(n.text.starts_with("all supports, 1 % of the colors. Undo") && n.text.contains("another height"), "{}", n.text);
        assert_eq!(lost(&json!({"heights_lost": true})).unwrap().title, "The layer heights were set back");
        assert!(goes_along(&json!({"volumes": [{"text": false}]})).is_empty());
        let mut s = sample();
        s.project = json!({"objects": [{"name": "a"}, {"name": "b"}], "selection": []});
        assert!(to_edit(&s).is_none());
        s.project["selection"] = json!([{"obj": 1}]);
        assert_eq!(to_edit(&s).unwrap().0, 1);
        s.project = json!({"objects": [{"name": "a"}], "selection": []});
        assert_eq!(to_edit(&s).unwrap().1["name"], "a");
        let l = goes_along(&json!({"supports_painted": true, "seam_painted": true, "mm_painted": true, "variable_layer_height": true, "volumes": [{"svg": true}]}));
        assert!(l.len() == 3 && l[0].starts_with("Painted supports, seams and colors stay"), "{l:?}");
    }

    /// Every step of every lesson points at something that the page has.
    #[test]
    fn a_lesson_has_its_card_and_marks() {
        let mut s = sample();
        assert!(card(&s).is_none() && marks_of_step(&s).is_none() && step(&s).is_empty());
        s.design.v["lesson"] = json!({"id": "jar", "title": "A jar", "at": 1, "of": 5, "name": "Hollow <it>", "text": "Tap Hollow and touch the top.", "target": "tool:hollow", "waits": true});
        let h = card(&s).unwrap();
        crate::view::tests::sound(&h);
        assert!(h.contains("2 of 5") && h.contains("Hollow &lt;it&gt;") && h.contains("Do it for me"), "{h}");
        assert_eq!((step(&s), spoken(&s.design.v)), ("jar 1".into(), "Step 2: Hollow <it>. Tap Hollow and touch the top.".into()));
        let mut seen = 0;
        for f in std::fs::read_dir(format!("{}/../../../work/orca/src/cadkit/lessons", env!("CARGO_MANIFEST_DIR"))).or_else(|_| std::fs::read_dir(format!("{}/../../src/cadkit/lessons", env!("CARGO_MANIFEST_DIR")))).unwrap() {
            let l: Value = serde_json::from_slice(&std::fs::read(f.unwrap().path()).unwrap()).unwrap();
            for l in l.as_array().map_or(vec![&l], |l| l.iter().collect()) { for x in list(l, "steps") {
                s.design.v["lesson"]["target"] = x["target"].clone();
                let target = t(x, "target").to_string();
                let m = marks_of_step(&s).unwrap();
                assert!(target.is_empty() || !m.is_empty(), "{x}");
                for q in &m { assert!(!q.contains(' ') || q.starts_with('.'), "{q}") }
                if let Some(tool) = target.strip_prefix("tool:") {
                    let mut pen = s.clone();
                    pen.design.v["pen"] = json!({"tool": "move"});
                    let id = format!(r#"id="d-tool-{tool}""#);
                    assert!(over(&s).contains(&id) || over(&pen).contains(&id), "{tool} is not in Easy");
                }
                seen += 1;
            } }
        }
        assert!(seen > 80, "{seen}");
        s.design.v["lesson"]["at"] = 4.into();
        assert!(card(&s).unwrap().contains("Finish"));
        s.tab = Tab::Prepare;
        assert!(card(&s).is_none());
    }

    #[test]
    fn an_empty_sheet_offers_the_lessons() {
        let mut s = sample();
        s.design.v = json!({"empty": true, "selected": "none", "parts": 0});
        s.design.lessons = vec![json!({"id": "jar", "title": "A jar", "about": "A thread", "minutes": 3, "at": 2, "steps": [{}, {}, {}, {}]}), json!({"id": "box", "title": "A box", "about": "", "minutes": 2, "at": 0, "steps": [{}]})];
        let h = panel(&s);
        crate::view::tests::sound(&h);
        assert!(h.contains("d-lesson:jar") && h.contains("Step 3 of 4") && h.contains("2 min") && h.contains("New part") && !h.contains(r#"id="d-new""#));
        assert_eq!(info(&s).0, "New part");
        s.design.v = Value::Null;
        assert!(panel(&s).contains("Getting the design tool ready"));
    }
}
