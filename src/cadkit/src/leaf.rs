//! A drawing of a part on paper: its views where a workshop expects them, sizes, and a title block.
//!
//! What is kept is only what the user chose ([`Leaf`]). The lines and numbers are made from the part each time it changes, so
//! the sheet always shows the part as it is.

use crate::area::Piece;
use crate::design::{EdgeRef, FaceRef};
use crate::prims::Prim;
use crate::sheet::{Hold, Paper, Pen, Sheet, Words, width};
use crate::text::Text;
use crate::views::{Mark, MarkShape, Side, Source, View, view_with};
use serde::{Deserialize, Serialize};
use solidkit::{Job, Solid, Surface, Vec2, Vec3, combine, vec2, vec3};
use std::collections::HashMap;
use std::f64::consts::TAU;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Seat { Front, Side, Top, Slanted }

/// What a size holds on to. It is found again when the part has changed.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Held {
    Edge(EdgeRef),
    Outline { face: FaceRef, second: bool },
    Axis(FaceRef),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Way {
    /// the length of a line
    Long,
    /// the diameter of a full circle, the radius of an arc
    Round,
    /// between two parallel lines, a line and a middle, or two middles
    Apart,
    /// between two middles, only to the side or only up
    Across,
    Up,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Size {
    pub id: u32,
    pub seat: Seat,
    pub way: Way,
    pub a: Held,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub b: Option<Held>,
}

/// What the user chose for the sheet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Leaf {
    pub paper: Paper,
    /// the American arrangement; none: as it is usual with this paper
    pub third: Option<bool>,
    /// on paper : in reality; none: as large as fits
    pub scale: Option<(u32, u32)>,
    pub seats: Vec<Seat>,
    /// lines behind others; none: not on parts where they would confuse
    pub hidden: Option<bool>,
    /// the diameters of holes and pins
    pub holes: bool,
    /// the front view cut open
    pub cut: bool,
    /// the part, when the design has several (0: the first)
    pub body: u32,
    pub sizes: Vec<Size>,
    pub next: u32,
    pub material: String,
    pub person: String,
    pub note: String,
    pub date: String,
}
impl Default for Leaf {
    fn default() -> Self {
        Leaf { paper: Paper::A4, third: None, scale: None, seats: vec![Seat::Front, Seat::Side, Seat::Top, Seat::Slanted], hidden: None, holes: false, cut: false, body: 0, sizes: Vec::new(), next: 1, material: String::new(), person: String::new(), note: String::new(), date: String::new() }
    }
}
impl Leaf {
    pub fn third_angle(&self) -> bool {
        self.third.unwrap_or(self.paper.third_angle())
    }
    /// In the American arrangement the right side stands to the right; in the European one it is the left side.
    pub fn side(&self, seat: Seat) -> Side {
        match seat { Seat::Front => Side::Front, Seat::Top => Side::Top, Seat::Slanted => Side::Slanted, Seat::Side => if self.third_angle() { Side::Right } else { Side::Left } }
    }
    pub fn has(&self, s: Seat) -> bool {
        self.seats.contains(&s)
    }
}

/// The scales of the standard (ISO 5455), large ones first.
pub const SCALES: [(u32, u32); 13] = [(50, 1), (20, 1), (10, 1), (5, 1), (2, 1), (1, 1), (1, 2), (1, 5), (1, 10), (1, 20), (1, 50), (1, 100), (1, 200)];
fn factor(s: (u32, u32)) -> f64 {
    f64::from(s.0) / f64::from(s.1.max(1))
}

/// A line one can touch on the sheet, in millimeters of paper.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub seat: Seat,
    pub mark: Mark,
    /// the same line in the part's millimeters
    pub real: MarkShape,
}
#[derive(Clone, Debug, Default)]
pub struct Done {
    pub sheet: Sheet,
    pub hits: Vec<Hit>,
    /// the numbers of the user's sizes, with the middle of their text and what they say
    pub sizes: Vec<(u32, Vec2, String)>,
    pub scale: (u32, u32),
    pub said: Option<Text>,
    /// sizes whose lines are gone from the part
    pub lost: Vec<u32>,
    /// the part of the front view, when it is cut open
    pub open: Option<Solid>,
}

/// Everything the views of a sheet are made of.
pub struct Views {
    pub solid: Solid,
    pub views: HashMap<Seat, Arc<View>>,
    /// the part cut open, and where: the place of the cut from front to back
    pub open: Option<(Solid, f64)>,
    /// screw threads: their circles are called by the name of the size
    pub screws: Vec<Screw>,
}
/// A thread, on this axis.
#[derive(Clone, Debug)]
pub struct Screw {
    pub at: Vec3,
    pub axis: Vec3,
    pub name: String,
    /// nothing of it is farther from the axis
    pub radius: f64,
}

/// Views that were made already: by the part, the side, whether hidden lines are in it, and whether it is cut open.
#[derive(Default)]
pub struct Known(HashMap<(u64, Side, bool, bool), Arc<View>>, HashMap<u64, Option<(Solid, f64)>>);

impl Views {
    /// Makes what is missing. `progress`: from 0 to 1 over all of it. None: canceled.
    pub fn of(leaf: &Leaf, solid: &Solid, hidden: bool, known: &mut Known, job: &Job, progress: &(dyn Fn(f64) + Sync)) -> Option<Views> {
        let part = solid.fingerprint();
        // of earlier parts only the last few are worth keeping
        if known.0.len() > 24 { known.0.retain(|k, _| k.0 == part); known.1.retain(|k, _| *k == part) }
        let cut = leaf.cut && leaf.has(Seat::Front);
        let open = if cut { known.1.entry(part).or_insert_with(|| cut_open(solid, job)).clone() } else { None };
        if job.is_canceled() { known.1.remove(&part); return None }
        let all: Vec<(Seat, (u64, Side, bool, bool))> = leaf.seats.iter().map(|seat| {
            let (side, opened) = (leaf.side(*seat), *seat == Seat::Front && open.is_some());
            (*seat, (part, side, hidden && *seat != Seat::Slanted && !opened, opened))
        }).collect();
        let mut new: Vec<_> = Vec::new();
        for (_, key) in &all { if !known.0.contains_key(key) && !new.contains(key) { new.push(*key) } }
        // All that are missing at the same time. The first one on the thread that asks: whoever listens there is told by it, and hears how far they are together.
        let far = Mutex::new(vec![0.0f64; new.len()]);
        let make = |n: usize| {
            let (_, side, behind, opened) = new[n];
            let s = if opened { &open.as_ref().expect("just seen").0 } else { solid };
            view_with(s, side, behind, job, &|p| {
                let mut far = far.lock().unwrap_or_else(|e| e.into_inner());
                far[n] = far[n].max(p);
                progress(((all.len() - new.len()) as f64 + far.iter().sum::<f64>()) / all.len() as f64);
            })
        };
        let mut made: Vec<Option<View>> = new.iter().map(|_| None).collect();
        if let Some((here, others)) = made.split_first_mut() {
            rayon::in_place_scope(|scope| {
                for (n, v) in others.iter_mut().enumerate() { let make = &make; scope.spawn(move |_| *v = make(n + 1)) }
                *here = make(0);
            });
        }
        for (key, v) in new.iter().zip(made) { if let Some(v) = v { known.0.insert(*key, Arc::new(v)); } }
        let views = all.iter().map(|(seat, key)| Some((*seat, known.0.get(key)?.clone()))).collect::<Option<HashMap<_, _>>>()?;
        Some(Views { solid: solid.clone(), views, open, screws: Vec::new() })
    }
}
/// The back half of a part: cut where most round holes are cut along their middle, of equals the one in front, so that the rest
/// stays to be seen behind it. Without holes in the middle.
fn cut_open(s: &Solid, job: &Job) -> Option<(Solid, f64)> {
    let b = s.bounds();
    let middle = b.center().y;
    let mut at: Vec<(f64, u32)> = Vec::new();
    for f in s.faces() {
        let Surface::Cylinder { origin, axis, .. } = f.surface else { continue };
        if !f.hollow || axis.unit().y.abs() > 1e-6 || origin.y < b.min.y + 0.05 || origin.y > b.max.y - 0.05 { continue }
        match at.iter_mut().find(|a| (a.0 - origin.y).abs() < 1e-3) { Some(a) => a.1 += 1, None => at.push((origin.y, 1)) }
    }
    let y = at.into_iter().max_by(|a, b| a.1.cmp(&b.1).then(b.0.total_cmp(&a.0))).map_or(middle, |a| a.0);
    let (front, back) = combine::split_by_plane(s, vec3(b.center().x, y, b.center().z), vec3(0.0, 1.0, 0.0), 0, job).ok()?;
    // whichever of the two lies behind
    [front, back].into_iter().map(|o| o.solid).filter(|o| !o.is_empty()).max_by(|a, b| a.bounds().center().y.total_cmp(&b.bounds().center().y)).map(|s| (s, y))
}

// ---- how it is laid out, in millimeters on paper
const FRAME: f64 = 10.0;
const TITLE: (f64, f64) = (125.0, 26.0);
/// first row of sizes beside a view, and from row to row
const ROW: f64 = 8.0;
const NEXT: f64 = 7.0;
const LETTER: f64 = 2.8;
const ARROW: (f64, f64) = (2.6, 0.45);

/// A size to be drawn, in the millimeters of the part and of its view.
enum Dim {
    /// from one place to another; `upright`: how far up, else how far to the side
    Row { a: Vec2, b: Vec2, upright: bool, below: bool, value: f64, id: u32, outer: bool },
    /// along a slanting line
    Along { a: Vec2, b: Vec2, value: f64, id: u32 },
    Round { center: Vec2, radius: f64, text: String, id: u32 },
}

fn line(a: Vec2, b: Vec2) -> Piece {
    Piece { curve: 0, from: a, to: b, center: vec2(0.0, 0.0), sweep: 0.0 }
}
fn piece(p: &Prim) -> Piece {
    match *p {
        Prim::Line { a, b } => line(a, b),
        Prim::Circle { center, radius } => { let e = center + vec2(radius, 0.0); Piece { curve: 0, from: e, to: e, center, sweep: TAU } }
        Prim::Arc { center, from, to } => { let (a, b) = (from - center, to - center); Piece { curve: 0, from, to, center, sweep: (b.y.atan2(b.x) - a.y.atan2(a.x)).rem_euclid(TAU) } }
    }
}
fn bounds(v: &View) -> (Vec2, Vec2) {
    let mut p = crate::prims::Prims::default();
    p.all = v.seen.clone();
    p.bounds().unwrap_or_default()
}
/// A number as people write it on a drawing.
pub fn number(v: f64, inches: bool) -> String {
    let half_up = crate::text::half_up;
    let s = if inches { format!("{:.3}", half_up(v / 25.4, 1000.0)) } else { format!("{:.2}", half_up(v, 100.0)) };
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" { "0".into() } else { s.into() }
}

/// Finds the line of a view that a size holds on to.
pub fn held(h: &Held, s: &Solid, v: &View) -> Option<Mark> {
    let of = match h {
        Held::Edge(e) => Source::Edge(e.find(s)?),
        Held::Outline { face, second } => Source::Outline(face.find(s)?, *second),
        Held::Axis(face) => Source::Axis(face.find(s)?),
    };
    v.marks.iter().find(|m| m.of == of).copied()
}
pub fn hold(m: &Mark, s: &Solid) -> Option<Held> {
    Some(match m.of { Source::Edge(e) => Held::Edge(EdgeRef::of(s, e)?), Source::Outline(f, second) => Held::Outline { face: FaceRef::of(s, f)?, second }, Source::Axis(f) => Held::Axis(FaceRef::of(s, f)?) })
}
/// What is between two lines of a view: how far apart they are, and from where to where.
pub fn between(a: &MarkShape, b: &MarkShape, way: Way) -> Option<(f64, Vec2, Vec2)> {
    let ends = |s: &MarkShape| match *s { MarkShape::Line { a, b } | MarkShape::Axis { a, b } => Some((a, b)), MarkShape::Round { .. } => None };
    let middle = |s: &MarkShape| match *s { MarkShape::Round { center, .. } => Some(center), _ => None };
    let from_line = |(p, q): (Vec2, Vec2), x: Vec2| { let d = (q - p).unit(); let foot = p + d * (x - p).dot(d); ((x - foot).length() > 1e-6).then(|| ((x - foot).length(), foot, x)) };
    match (ends(a), ends(b)) {
        (Some(l), Some(m)) => {
            if (l.1 - l.0).unit().cross((m.1 - m.0).unit()).abs() > 1e-5 { return None }
            // from the nearer ends, so the lines beside the size are short
            let d = (l.1 - l.0).unit();
            let t = |x: Vec2| (x - l.0).dot(d);
            let (lo, hi) = (t(m.0).min(t(m.1)), t(m.0).max(t(m.1)));
            let own = (l.1 - l.0).length();
            let x = if lo > own { m.0 + d * (lo - t(m.0)) } else if hi < 0.0 { m.0 + d * (hi - t(m.0)) } else { m.0 + d * (lo.max(0.0) - t(m.0)) };
            from_line(l, x)
        }
        (Some(l), None) => from_line(l, middle(b)?),
        (None, Some(l)) => from_line(l, middle(a)?),
        (None, None) => {
            let (p, q) = (middle(a)?, middle(b)?);
            let v = match way { Way::Across => (q.x - p.x).abs(), Way::Up => (q.y - p.y).abs(), _ => (q - p).length() };
            (v > 1e-6).then_some((v, p, q))
        }
    }
}

fn dims(leaf: &Leaf, all: &Views, inches: bool, lost: &mut Vec<u32>) -> HashMap<Seat, Vec<Dim>> {
    let mut out: HashMap<Seat, Vec<Dim>> = HashMap::new();
    let has = |s: Seat| leaf.has(s) && all.views.contains_key(&s);
    // overall: width and height in the front view, depth in the side view, or wherever else they can be seen
    let mut over = |seat: Seat, upright: bool| if let Some(v) = all.views.get(&seat) {
        let (l, h) = bounds(v);
        let value = if upright { h.y - l.y } else { h.x - l.x };
        if value > 1e-6 { out.entry(seat).or_default().push(Dim::Row { a: l, b: if upright { vec2(l.x, h.y) } else { vec2(h.x, l.y) }, upright, below: true, value, id: 0, outer: true }) }
    };
    // (what is cut open may be smaller than the part)
    let whole = |upright: bool| all.views.get(&Seat::Front).is_some_and(|v| { let ((l, h), z) = (bounds(v), all.solid.bounds().size()); if upright { h.y - l.y > z.z - 1e-3 } else { h.x - l.x > z.x - 1e-3 } });
    if has(Seat::Front) && (whole(false) || !has(Seat::Top)) { over(Seat::Front, false) } else if has(Seat::Top) { over(Seat::Top, false) }
    if has(Seat::Front) && (whole(true) || !has(Seat::Side)) { over(Seat::Front, true) } else if has(Seat::Side) { over(Seat::Side, true) }
    if has(Seat::Side) { over(Seat::Side, false) } else if has(Seat::Top) { over(Seat::Top, true) }
    for z in &leaf.sizes {
        let (Some(v), true) = (all.views.get(&z.seat), has(z.seat)) else { continue };
        let s = match &all.open { Some(o) if z.seat == Seat::Front => &o.0, _ => &all.solid };
        let (a, b) = (held(&z.a, s, v), z.b.as_ref().map(|b| held(b, s, v)));
        let (Some(a), true) = (a, b != Some(None)) else { lost.push(z.id); continue };
        let list = out.entry(z.seat).or_default();
        let (l, h) = bounds(v);
        let m = (l + h) * 0.5;
        let mut straight = |a: Vec2, b: Vec2, value: f64| {
            let d = b - a;
            if d.x.abs() > 1e-6 && d.y.abs() > 1e-6 { list.push(Dim::Along { a, b, value, id: z.id }); return }
            let upright = d.x.abs() <= 1e-6;
            let mid = (a + b) * 0.5;
            list.push(Dim::Row { a, b, upright, below: if upright { mid.x <= m.x + 1e-6 } else { mid.y <= m.y + 1e-6 }, value, id: z.id, outer: false });
        };
        match (z.way, a.shape, b.flatten()) {
            (Way::Long, MarkShape::Line { a, b }, _) => straight(a, b, (b - a).length()),
            (Way::Round, MarkShape::Round { center, radius, whole }, _) => list.push(Dim::Round { center, radius, text: if whole { format!("Ø{}", number(2.0 * radius, inches)) } else { format!("R{}", number(radius, inches)) }, id: z.id }),
            (_, _, Some(b)) => match between(&a.shape, &b.shape, z.way) {
                Some((value, p, q)) => match z.way {
                    // the line of the size lies level or upright, its ends hang on two places at different heights
                    Way::Across => list.push(Dim::Row { a: p, b: q, upright: false, below: (p.y + q.y) * 0.5 <= m.y + 1e-6, value, id: z.id, outer: false }),
                    Way::Up => list.push(Dim::Row { a: p, b: q, upright: true, below: (p.x + q.x) * 0.5 <= m.x + 1e-6, value, id: z.id, outer: false }),
                    _ => straight(p, q, value),
                },
                None => lost.push(z.id),
            },
            _ => lost.push(z.id),
        }
    }
    if leaf.holes {
        // the same diameter is said once in the whole sheet
        let mut said: Vec<String> = Vec::new();
        for seat in [Seat::Top, Seat::Front, Seat::Side] {
            let (Some(v), true) = (all.views.get(&seat), has(seat)) else { continue };
            let f = leaf.side(seat).frame();
            let named = |c: Vec2, r: f64| all.screws.iter().find(|s| { let p = f.to_local(s.at); s.axis.dot(f.z).abs() > 1.0 - 1e-6 && (vec2(p.x, p.y) - c).length() < 1e-3 && r <= s.radius + 1e-6 }).map(|s| &s.name);
            let mut round: Vec<(Vec2, f64)> = Vec::new();
            for m in &v.marks { if let (MarkShape::Round { center, radius, whole: true }, true) = (m.shape, m.seen) && !round.iter().any(|r| (r.0 - center).length() < 1e-3 && (r.1 - radius).abs() < 1e-3) { round.push((center, radius)) } }
            // of the many circles of a thread the widest is enough
            let widest = |r: &(Vec2, f64)| named(r.0, r.1).is_none() || !round.iter().any(|o| (o.0 - r.0).length() < 1e-3 && o.1 > r.1 && named(o.0, o.1).is_some());
            let mut round: Vec<(Vec2, f64)> = round.iter().filter(|r| widest(r)).copied().collect();
            round.sort_by(|a, b| a.1.total_cmp(&b.1).then((b.0.x + b.0.y).total_cmp(&(a.0.x + a.0.y))));
            let mut k = 0;
            while k < round.len() {
                let (center, radius) = round[k];
                let name = named(center, radius);
                let n = round[k..].iter().take_while(|r| (r.1 - radius).abs() < 5e-3 && named(r.0, r.1) == name).count();
                k += n;
                let what = name.cloned().unwrap_or_else(|| format!("Ø{}", number(2.0 * radius, inches)));
                if said.contains(&what) { continue }
                let text = format!("{}{what}", if n > 1 { format!("{n}× ") } else { String::new() });
                said.push(what);
                out.entry(seat).or_default().push(Dim::Round { center, radius, text, id: 0 });
            }
        }
    }
    out
}

/// In which row beside the view each size stands: short ones inside, none over another, the overall one outside.
fn rows(list: &[Dim], upright: bool, below: bool) -> Vec<(usize, usize)> {
    let span = |d: &Dim| match d { Dim::Row { a, b, .. } => if upright { (a.y.min(b.y), a.y.max(b.y)) } else { (a.x.min(b.x), a.x.max(b.x)) }, _ => (0.0, 0.0) };
    let mut k: Vec<usize> = (0..list.len()).filter(|k| matches!(&list[*k], Dim::Row { upright: u, below: b, .. } if *u == upright && *b == below)).collect();
    k.sort_by(|a, b| { let key = |d: &Dim| (matches!(d, Dim::Row { outer: true, .. }), span(d).1 - span(d).0); let (x, y) = (key(&list[*a]), key(&list[*b])); x.0.cmp(&y.0).then(x.1.total_cmp(&y.1)) });
    let mut used: Vec<Vec<(f64, f64)>> = Vec::new();
    k.into_iter().map(|k| {
        let s = span(&list[k]);
        let outer = matches!(list[k], Dim::Row { outer: true, .. });
        // sizes side by side share a row; a chain of sizes may touch
        let row = if outer { used.len() } else { used.iter().position(|r| r.iter().all(|o| s.1 <= o.0 + 1e-6 || s.0 >= o.1 - 1e-6)).unwrap_or(used.len()) };
        if row == used.len() { used.push(Vec::new()) }
        used[row].push(s);
        (k, row)
    }).collect()
}

/// Where the views stand: their lower left corners, and the scale of the slanted one.
struct Plan { at: HashMap<Seat, Vec2>, scale: (u32, u32), slanted: (u32, u32), page: (f64, f64) }

/// Room around a view for its sizes.
#[derive(Clone, Copy, Default)]
struct Pad { left: f64, right: f64, below: f64, above: f64 }

fn plan(leaf: &Leaf, size: &HashMap<Seat, Vec2>, pad: &HashMap<Seat, Pad>, scale: Option<(u32, u32)>) -> Option<Plan> {
    let third = leaf.third_angle();
    let (pw, ph) = leaf.paper.size();
    let is = size.get(&Seat::Slanted).copied();
    let total = |t: (f64, f64, f64)| t.0 + t.1 + t.2;
    let mut best: Option<(f64, Plan)> = None;
    for sc in scale.map_or(SCALES.to_vec(), |s| vec![s]) {
        let f = factor(sc);
        let get = |s: Seat| (size.get(&s).copied().unwrap_or_default() * f, pad.get(&s).copied().unwrap_or_default());
        let ((fs, fp), (ss, sp), (ts, tp)) = (get(Seat::Front), get(Seat::Side), get(Seat::Top));
        // two columns and two rows; what stands in one column or row stands in one line
        let c1 = (fp.left.max(tp.left), fs.x.max(ts.x), fp.right.max(tp.right));
        let c2 = (sp.left, ss.x, sp.right);
        let r1 = (fp.below.max(sp.below), fs.y.max(ss.y), fp.above.max(sp.above));
        let r2 = (tp.below, ts.y, tp.above);
        for page in [(ph, pw), (pw, ph)] {
            let (w, h) = (page.0 - 2.0 * FRAME - 8.0, page.1 - 2.0 * FRAME - TITLE.1 - 8.0);
            let small: Vec<(u32, u32)> = if is.is_some() { SCALES.iter().copied().filter(|i| factor(*i) <= f * 1.0001 && factor(*i) >= f * 0.19).collect() } else { vec![sc] };
            for iso in small {
                let slanted = is.map(|s| s * factor(iso) + vec2(10.0, 12.0));
                // the slanted view: in the free corner, or in a column of its own
                for corner in [true, false] {
                    if is.is_none() && !corner { continue }
                    let free = slanted.filter(|_| corner).unwrap_or_default();
                    let own = slanted.filter(|_| !corner).unwrap_or_default();
                    let (w2, h2) = (total(c2).max(free.x), total(r2).max(free.y));
                    let (tw, th) = (total(c1) + w2 + own.x, (total(r1) + h2).max(own.y));
                    if tw > w || th > h { continue }
                    // the larger the better, first the views, then the slanted one; and rather on its side
                    let worth = f * 1000.0 + factor(iso) * 10.0 + if page.0 > page.1 { 1.0 } else { 0.0 } + if corner { 0.5 } else { 0.0 };
                    if best.as_ref().is_some_and(|b| b.0 >= worth) { continue }
                    // what is left goes between them, but not without end
                    let (cols, lines) = (1.0 + f64::from(u8::from(w2 > 0.0)) + f64::from(u8::from(own.x > 0.0)), 1.0 + f64::from(u8::from(h2 > 0.0)));
                    let (gx, gy) = (((w - tw) / (cols + 1.0)).min(22.0), ((h - th) / (lines + 1.0)).min(18.0));
                    let x0 = FRAME + 4.0 + (w - tw - gx * (cols - 1.0)) / 2.0;
                    let y0 = FRAME + 4.0 + TITLE.1 + (h - th - gy * (lines - 1.0)) / 2.0;
                    // rows from below: American: front, then top; European: top, then front
                    let (yf, yt) = if third { (y0, y0 + total(r1) + gy) } else { (y0 + h2 + if h2 > 0.0 { gy } else { 0.0 }, y0) };
                    let x2 = x0 + total(c1) + gx;
                    let mut at = HashMap::new();
                    for (seat, p) in [
                        (Seat::Front, vec2(x0 + c1.0 + (c1.1 - fs.x) / 2.0, yf + r1.0 + (r1.1 - fs.y) / 2.0)),
                        (Seat::Top, vec2(x0 + c1.0 + (c1.1 - ts.x) / 2.0, yt + r2.0)),
                        (Seat::Side, vec2(x2 + c2.0, yf + r1.0 + (r1.1 - ss.y) / 2.0)),
                    ] { if size.contains_key(&seat) { at.insert(seat, p); } }
                    if let Some(s) = is {
                        let s = s * factor(iso);
                        at.insert(Seat::Slanted, if corner { vec2(x2 + (w2 - s.x) / 2.0, yt + (h2 - s.y) / 2.0 + 2.0) } else { vec2(x2 + w2 + if w2 > 0.0 { gx } else { 0.0 } + 5.0, y0 + (th + gy * (lines - 1.0) - s.y) / 2.0) });
                    }
                    best = Some((worth, Plan { at, scale: sc, slanted: iso, page }));
                }
            }
        }
    }
    best.map(|b| b.1)
}

/// The sheet of a part. `title`: the name of the part.
pub fn draw(leaf: &Leaf, title: &str, inches: bool, all: &Views, hidden: bool) -> Done {
    let mut done = Done::default();
    let dims = dims(leaf, all, inches, &mut done.lost);
    let area: HashMap<Seat, (Vec2, Vec2)> = all.views.iter().filter(|v| leaf.has(*v.0)).map(|(k, v)| (*k, bounds(v))).collect();
    let size = area.iter().map(|(k, (l, h))| (*k, *h - *l)).collect();
    let pad: HashMap<Seat, Pad> = area.keys().filter(|k| **k != Seat::Slanted).map(|k| {
        let list = dims.get(k).map_or(&[][..], |l| &l[..]);
        let of = |upright, below| match rows(list, upright, below).iter().map(|r| r.1 + 1).max() { Some(n) => ROW + NEXT * (n as f64 - 1.0) + 5.0, None => 4.0 };
        let label = if *k == Seat::Front && all.open.is_some() { 7.0 } else { 0.0 };
        let round = if list.iter().any(|d| matches!(d, Dim::Round { .. } | Dim::Along { .. })) { 9.0 } else { 0.0 };
        (*k, Pad { left: of(true, true), right: of(true, false).max(round * 1.6), below: of(false, true), above: of(false, false).max(round) + label })
    }).collect();
    let p = match plan(leaf, &size, &pad, leaf.scale) {
        Some(p) => p,
        None => {
            if leaf.scale.is_some() { done.said = Some(Text::new("At this scale the views do not fit on the paper. They are drawn as large as they fit.")) }
            match plan(leaf, &size, &pad, None) { Some(p) => p, None => { done.said = Some(Text::new("The part does not fit on this paper.")); return done } }
        }
    };
    done.scale = p.scale;
    done.open = all.open.as_ref().map(|o| o.0.clone());
    let out = &mut done.sheet;
    out.name = title.into();
    out.page = Some(p.page);
    let mut seats: Vec<Seat> = p.at.keys().copied().collect();
    seats.sort_unstable();
    for seat in &seats {
        let (v, (low, high), at) = (&all.views[seat], area[seat], p.at[seat]);
        let f = factor(if *seat == Seat::Slanted { p.slanted } else { p.scale });
        let put = |q: Vec2| at + (q - low) * f;
        let on = |q: &Piece| Piece { from: put(q.from), to: put(q.to), center: put(q.center), ..*q };
        for x in &v.seen { out.lines.push((on(&piece(x)), Pen::Outline)) }
        if *seat == Seat::Slanted {
            if p.slanted != p.scale { out.words.push(Words { at: vec2(put((low + high) * 0.5).x, at.y - 6.0), height: 2.2, text: format!("{} : {}", p.slanted.0, p.slanted.1), turn: 0.0, hold: Hold::Middle, small: true }) }
            continue;
        }
        // a view that is cut open shows what was hidden
        let hidden = hidden && !(*seat == Seat::Front && all.open.is_some());
        if hidden { for x in &v.hidden { out.lines.push((on(&piece(x)), Pen::Hidden)) } }
        for m in &v.marks {
            let shape = match m.shape { MarkShape::Line { a, b } => MarkShape::Line { a: put(a), b: put(b) }, MarkShape::Axis { a, b } => MarkShape::Axis { a: put(a), b: put(b) }, MarkShape::Round { center, radius, whole } => MarkShape::Round { center: put(center), radius: radius * f, whole } };
            // what isn't drawn can't be touched
            if m.seen || hidden { done.hits.push(Hit { seat: *seat, mark: Mark { shape, ..*m }, real: m.shape }); middle(&shape, out) }
        }
        let list = dims.get(seat).map_or(&[][..], |l| &l[..]);
        let (lo, hi) = (put(low), put(high));
        for (upright, below) in [(false, true), (false, false), (true, true), (true, false)] {
            for (k, row) in rows(list, upright, below) {
                let Dim::Row { a, b, value, id, .. } = &list[k] else { continue };
                let away = ROW + NEXT * row as f64;
                let level = match (upright, below) { (false, true) => lo.y - away, (false, false) => hi.y + away, (true, true) => lo.x - away, (true, false) => hi.x + away };
                let t = straight(out, put(*a), put(*b), if upright { vec2(1.0, 0.0) } else { vec2(0.0, 1.0) }, level, &number(*value, inches));
                if *id != 0 { done.sizes.push((*id, t, number(*value, inches))) }
            }
        }
        for d in list {
            match d {
                Dim::Along { a, b, value, id } => {
                    let (a, b) = (put(*a), put(*b));
                    // on the side that looks away from the middle of the view
                    let n = (b - a).left().unit();
                    let n = if n.dot((a + b) * 0.5 - (lo + hi) * 0.5) < 0.0 { n * -1.0 } else { n };
                    let t = straight(out, a, b, n, a.dot(n) + ROW, &number(*value, inches));
                    done.sizes.push((*id, t, number(*value, inches)));
                }
                Dim::Round { center, radius, text, id } => {
                    let t = leader(out, put(*center), radius * f, text, (lo, hi));
                    if *id != 0 { done.sizes.push((*id, t, text.clone())) }
                }
                Dim::Row { .. } => {}
            }
        }
        if let Some((open, y)) = &all.open {
            if *seat == Seat::Front {
                for (a, b) in hatch(open, *y, 2.8 / f) { out.lines.push((line(put(a), put(b)), Pen::Hatch)) }
                out.words.push(Words { at: vec2((lo.x + hi.x) / 2.0, hi.y + pad[seat].above - 5.0), height: 3.5, text: "A – A".into(), turn: 0.0, hold: Hold::Middle, small: false });
            } else if *seat == Seat::Top || !leaf.has(Seat::Top) {
                // where it is cut, looking from the front to the back
                let (a, b, way) = match (seat, leaf.side(*seat)) {
                    (Seat::Top, _) => (vec2(low.x, *y), vec2(high.x, *y), vec2(0.0, 1.0)),
                    (_, Side::Right) => (vec2(*y, low.y), vec2(*y, high.y), vec2(1.0, 0.0)),
                    _ => (vec2(-*y, low.y), vec2(-*y, high.y), vec2(-1.0, 0.0)),
                };
                let (a, b) = (put(a), put(b));
                let d = (b - a).unit();
                let (a, b) = (a - d * 5.0, b + d * 5.0);
                out.lines.push((line(a, b), Pen::Center));
                for (e, o) in [(a, d * -1.0), (b, d)] {
                    out.lines.push((line(e, e - way * 5.0), Pen::Thin));
                    arrow(out, e, way);
                    out.words.push(Words { at: e - way * 7.0 + o * 1.5 - vec2(0.0, 1.5), height: 3.0, text: "A".into(), turn: 0.0, hold: Hold::Middle, small: false });
                }
            }
        }
    }
    block(leaf, title, inches, p.page, p.scale, out);
    done
}

fn arrow(out: &mut Sheet, tip: Vec2, way: Vec2) {
    let (w, n) = (way.unit(), way.unit().left());
    let back = tip - w * ARROW.0;
    out.arrows.push([tip, back + n * ARROW.1, back - n * ARROW.1]);
}
/// A size between two places, its line at right angles to `n`, at this distance along n. Gives the middle of its text.
fn straight(out: &mut Sheet, a: Vec2, b: Vec2, n: Vec2, level: f64, text: &str) -> Vec2 {
    let on = |p: Vec2| p + n * (level - p.dot(n));
    let (p, q) = (on(a), on(b));
    for (from, to) in [(a, p), (b, q)] {
        let w = to - from;
        if w.length() > 1.0 { let u = w.unit(); out.lines.push((line(from + u * 0.8, to + u * 1.5), Pen::Thin)) }
    }
    let d = (q - p).unit();
    let long = (q - p).length();
    let wide = width(text, LETTER);
    // too short for its arrows: they stand outside and point inward
    let tight = long < 2.0 * ARROW.0 + 1.0;
    let outside = tight || long < wide + 2.0;
    if tight {
        arrow(out, p, d);
        arrow(out, q, d * -1.0);
        out.lines.push((line(p - d * 5.0, q + d * (5.0 + wide)), Pen::Thin));
    } else {
        arrow(out, p, d * -1.0);
        arrow(out, q, d);
        out.lines.push((line(p, if outside { q + d * (wide + 2.0) } else { q }), Pen::Thin));
    }
    // to be read from below or from the right
    let turn = d.y.atan2(d.x).to_degrees();
    let turn = if turn > 90.0 + 1e-6 { turn - 180.0 } else if turn <= -90.0 + 1e-6 { turn + 180.0 } else { turn };
    let up = { let (s, c) = turn.to_radians().sin_cos(); vec2(-s, c) };
    let m = if outside { q + d * (wide / 2.0 + if tight { 4.0 } else { 1.5 }) } else { (p + q) * 0.5 };
    out.words.push(Words { at: m + up * 0.9, height: LETTER, text: text.into(), turn: if turn.abs() < 1e-9 { 0.0 } else { turn }, hold: Hold::Middle, small: false });
    m + up * (0.9 + LETTER / 2.0)
}
/// A diameter or radius: an arrow at the circle, and its text where there is the most room.
fn leader(out: &mut Sheet, c: Vec2, r: f64, text: &str, (lo, hi): (Vec2, Vec2)) -> Vec2 {
    let wide = width(text, LETTER);
    let mut best = (f64::MAX, 0.0, 0.0);
    for (k, angle) in [45.0f64, 135.0, -45.0, -135.0, 60.0, 30.0, 120.0, 150.0].into_iter().enumerate() {
        for long in [6.0, 10.0, 15.0, 22.0, 30.0] {
            let (s, o) = angle.to_radians().sin_cos();
            let e = c + vec2(o, s) * (r + long);
            let x = if o > 0.0 { e.x } else { e.x - wide - 1.0 };
            let (l, h) = (vec2(x - 0.5, e.y - 0.5), vec2(x + wide + 1.5, e.y + LETTER + 1.8));
            let hits = |a: Vec2, b: Vec2| a.x.max(b.x) > l.x && a.x.min(b.x) < h.x && a.y.max(b.y) > l.y && a.y.min(b.y) < h.y && (0..=12).any(|i| { let p = a.lerp(b, f64::from(i) / 12.0); p.x > l.x && p.x < h.x && p.y > l.y && p.y < h.y });
            let lines = out.lines.iter().filter(|(q, _)| if q.sweep == 0.0 { hits(q.from, q.to) } else { (0..12).any(|i| hits(q.at(f64::from(i) / 12.0), q.at(f64::from(i + 1) / 12.0))) }).count();
            let words = out.words.iter().filter(|w| (w.at.x - (l.x + h.x) / 2.0).abs() < (h.x - l.x) / 2.0 + width(&w.text, w.height) / 2.0 && (w.at.y - (l.y + h.y) / 2.0).abs() < (h.y - l.y) / 2.0 + w.height).count();
            let out_of = [lo.x - l.x, h.x - hi.x, h.y - hi.y, lo.y - l.y].iter().map(|v| (v - 12.0).max(0.0)).sum::<f64>();
            let bad = lines as f64 * 10.0 + words as f64 * 40.0 + out_of * 4.0 + long * 0.2 + k as f64 * 0.1;
            if bad < best.0 { best = (bad, angle, long) }
        }
    }
    let (s, o) = best.1.to_radians().sin_cos();
    let d = vec2(o, s);
    let e = c + d * (r + best.2);
    arrow(out, c + d * r, d * -1.0);
    out.lines.push((line(c + d * r, e), Pen::Thin));
    let end = if o > 0.0 { e.x + wide + 1.0 } else { e.x - wide - 1.0 };
    out.lines.push((line(e, vec2(end, e.y)), Pen::Thin));
    let at = vec2((e.x + end) / 2.0, e.y + 0.9);
    out.words.push(Words { at, height: LETTER, text: text.into(), turn: 0.0, hold: Hold::Middle, small: false });
    at + vec2(0.0, LETTER / 2.0)
}
/// The middle of a round thing: a cross in the circle, a line along it from the side.
fn middle(m: &MarkShape, out: &mut Sheet) {
    let mut add = |a: Vec2, b: Vec2| {
        let near = |p: Vec2, q: Vec2| (p - q).length() < 0.01;
        if !out.lines.iter().any(|(o, p)| *p == Pen::Center && (near(o.from, a) && near(o.to, b) || near(o.from, b) && near(o.to, a))) { out.lines.push((line(a, b), Pen::Center)) }
    };
    match *m {
        MarkShape::Round { center: c, radius: r, whole: true } if r > 0.4 => for d in [vec2(1.0, 0.0), vec2(0.0, 1.0)] { add(c - d * (r + 1.8), c + d * (r + 1.8)) },
        MarkShape::Axis { a, b } => { let d = (b - a).unit() * 2.0; add(a - d, b + d) }
        _ => {}
    }
}

/// Lines over what was cut, 45 degrees, this far apart in the part's millimeters.
fn hatch(s: &Solid, y: f64, step: f64) -> Vec<(Vec2, Vec2)> {
    let p = s.positions();
    let mut sides: Vec<(Vec2, Vec2)> = Vec::new();
    for g in s.faces() {
        let Surface::Plane { origin, normal } = g.surface else { continue };
        if normal.y > -1.0 + 1e-9 || (origin.y - y).abs() > 1e-6 { continue }
        for (e, _) in g.loops.iter().flatten() {
            let e = &s.edges()[*e as usize];
            let n = e.corners.len();
            for k in 0..if e.closed { n } else { n - 1 } { let q = |i: usize| { let q = p[e.corners[i % n] as usize]; vec2(q.x, q.z) }; sides.push((q(k), q(k + 1))) }
        }
    }
    let u = vec2(1.0, 1.0).unit();
    let n = u.left();
    let (lo, hi) = sides.iter().flat_map(|s| [s.0.dot(n), s.1.dot(n)]).fold((f64::MAX, f64::MIN), |b, v| (b.0.min(v), b.1.max(v)));
    let mut out = Vec::new();
    let mut k = (lo / step).floor() * step + step * 0.5;
    while k < hi && out.len() < 4000 {
        let mut t: Vec<f64> = sides.iter().filter(|s| (s.0.dot(n) <= k) != (s.1.dot(n) <= k)).map(|(a, b)| { let w = (k - a.dot(n)) / (b.dot(n) - a.dot(n)); a.lerp(*b, w).dot(u) }).collect();
        t.sort_by(f64::total_cmp);
        for w in t.chunks_exact(2) { if w[1] - w[0] > 1e-3 { out.push((n * k + u * w[0], n * k + u * w[1])) } }
        k += step;
    }
    out
}

/// The frame, and what the drawing is of.
fn block(leaf: &Leaf, title: &str, inches: bool, (w, h): (f64, f64), scale: (u32, u32), out: &mut Sheet) {
    let (a, b) = (vec2(FRAME, FRAME), vec2(w - FRAME, h - FRAME));
    for (p, q) in [(a, vec2(b.x, a.y)), (vec2(b.x, a.y), b), (b, vec2(a.x, b.y)), (vec2(a.x, b.y), a)] { out.lines.push((line(p, q), Pen::Frame)) }
    let (x0, y0, x1, y1) = (w - FRAME - TITLE.0, FRAME, w - FRAME, FRAME + TITLE.1);
    out.lines.push((line(vec2(x0, y0), vec2(x0, y1)), Pen::Frame));
    out.lines.push((line(vec2(x0, y1), vec2(x1, y1)), Pen::Frame));
    let rows = [y0 + 8.0, y0 + 16.0];
    for y in rows { out.lines.push((line(vec2(x0, y), vec2(x1, y)), Pen::Thin)) }
    // a small word over each value; a cell for nothing isn't there
    let words = &mut out.words;
    let mut cell = |x: f64, y: f64, wide: f64, name: &str, value: &str, height: f64| {
        words.push(Words { at: vec2(x + 1.2, y - 2.4), height: 1.5, text: name.into(), turn: 0.0, hold: Hold::Start, small: true });
        // long words get smaller, and end when even that is not enough
        let (mut value, mut size) = (value.to_string(), height);
        while width(&value, size) > wide - 2.4 && size > height * 0.6 { size *= 0.95 }
        if width(&value, size) > wide - 2.4 { while !value.is_empty() && width(&value, size) + size > wide - 2.4 { value.pop(); } value.push_str("..") }
        words.push(Words { at: vec2(x + 1.2, y - 3.1 - height), height: size, text: value, turn: 0.0, hold: Hold::Start, small: false });
    };
    cell(x0, y1, TITLE.0, "Part", if title.is_empty() { "Untitled part" } else { title }, 4.0);
    let mut second: Vec<(&str, &str, f64)> = Vec::new();
    if !leaf.material.is_empty() { second.push(("Material", &leaf.material, 1.4)) }
    if !leaf.person.is_empty() { second.push(("Drawn by", &leaf.person, 1.4)) }
    if !leaf.note.is_empty() { second.push(("Note", &leaf.note, 2.0)) }
    if !leaf.date.is_empty() { second.push(("Date", &leaf.date, 1.0)) }
    let all: f64 = second.iter().map(|c| c.2).sum();
    let mut stops = Vec::new();
    let mut x = x0;
    for (name, value, share) in &second { let wide = TITLE.0 * share / all; cell(x, rows[1], wide, name, value, 2.6); x += wide; stops.push((x, rows[0], rows[1])) }
    let mut x = x0;
    for (name, value, wide) in [("Scale", format!("{} : {}", scale.0, scale.1), 28.0), ("Sizes in", if inches { "inches".into() } else { "mm".to_string() }, 26.0), ("Paper", leaf.paper.name().into(), 26.0)] { cell(x, rows[0], wide, name, &value, 2.6); x += wide; stops.push((x, y0, rows[0])) }
    for (x, a, b) in stops { if x < x1 - 0.1 { out.lines.push((line(vec2(x, a), vec2(x, b)), Pen::Thin)) } }
    symbol(vec2((x + x1) / 2.0, y0 + 4.0), leaf.third_angle(), out);
}
/// The sign that says how the views are arranged: a cone and what is seen of it, where that view would stand.
fn symbol(m: Vec2, third: bool, out: &mut Sheet) {
    let (small, large, long) = (1.3, 2.6, 5.5);
    // American: the circles stand at the small end, on the left; European: at the large end, on the right
    let (cone, round) = if third { (m + vec2(4.5, 0.0), m - vec2(5.0, 0.0)) } else { (m - vec2(4.5, 0.0), m + vec2(5.0, 0.0)) };
    let (l, r) = (cone.x - long / 2.0, cone.x + long / 2.0);
    let q = [vec2(l, cone.y - small), vec2(r, cone.y - large), vec2(r, cone.y + large), vec2(l, cone.y + small)];
    for k in 0..4 { out.lines.push((line(q[k], q[(k + 1) % 4]), Pen::Thin)) }
    for r in [small, large] { let e = round + vec2(r, 0.0); out.lines.push((Piece { curve: 0, from: e, to: e, center: round, sweep: TAU }, Pen::Thin)) }
    out.lines.push((line(vec2(l - 1.2, cone.y), vec2(r + 1.2, cone.y)), Pen::Center));
    out.lines.push((line(round - vec2(large + 1.0, 0.0), round + vec2(large + 1.0, 0.0)), Pen::Center));
    out.lines.push((line(round - vec2(0.0, large + 1.0), round + vec2(0.0, large + 1.0)), Pen::Center));
}
