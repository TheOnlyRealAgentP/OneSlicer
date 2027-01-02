//! Drawing with a finger, a pen or the mouse: lines, rectangles, circles and arcs on a face or on the ground, what they
//! snap to, typed sizes, taking away what is too much, and making a part of it.
//!
//! What was snapped stays so: it becomes a rule of the drawing. Every stroke is made anew from the drawing before it, so
//! whatever the finger did on its way leaves no trace.

use super::*;
use crate::area::{self, Area, AreaRef, filled};
use crate::sketch::{Rule, Shape as Line, Sketch};
use crate::solve;
use crate::tools::Pick;
use solidkit::{Vec2, vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PenTool {
    Line,
    Rectangle,
    Circle,
    Arc,
    /// takes away the piece that is touched, up to where others cross it
    Erase,
    /// moves what is grabbed, picks what is touched
    Move,
    /// rounds the corner that is touched or pulled
    Corner,
    /// a copy beside the whole outline, as far away as the finger
    Offset,
}
impl PenTool {
    fn named(name: &str) -> Option<PenTool> {
        Some(match name { "line" => PenTool::Line, "rectangle" => PenTool::Rectangle, "circle" => PenTool::Circle, "arc" => PenTool::Arc, "erase" => PenTool::Erase, "move" => PenTool::Move, "corner" => PenTool::Corner, "offset" => PenTool::Offset, _ => return None })
    }
    fn hint(self) -> &'static str {
        match self {
            PenTool::Line => "Draw a line, or touch its ends one after the other.",
            PenTool::Rectangle => "Draw from one corner to the other.",
            PenTool::Circle => "Draw from the middle outwards.",
            PenTool::Arc => "Draw from one end to the other. At the end of a line it goes on smoothly.",
            PenTool::Erase => "Touch what is too much.",
            PenTool::Corner => "Touch a corner, or pull it inwards.",
            PenTool::Offset => "Pull a line to the side. A copy of its whole outline comes along.",
            PenTool::Move => "Drag points and lines. Touch a line for its size, or choose an area.",
        }
    }
}

/// The drawing that is open.
pub(super) struct Pen {
    pub step: u32,
    tool: PenTool,
    /// what is picked: one curve, or in the larger modes several things that a rule is meant for
    picks: Vec<Pick>,
    /// the radius the last corner got
    radius: f64,
    /// what the last stroke made: its sizes are shown too
    fresh: Vec<u32>,
    /// the first end, when ends are touched one after the other
    pending: Option<Vec2>,
    /// what becomes a part; none: everything that is enclosed
    areas: Option<Vec<AreaRef>>,
    /// the next touched line is the one it turns around
    around: bool,
    /// a rule that is in the way of a new one, and the new one
    clash: Option<(u32, Rule)>,
    /// it comes from a file that does not say its unit
    guessed: bool,
}

impl Pen {
    /// the one curve that is picked, when it is only one
    fn picked(&self) -> Option<u32> {
        match self.picks[..] { [Pick::Curve(c)] => Some(c), _ => None }
    }
    fn curves(&self) -> Vec<u32> {
        self.picks.iter().filter_map(|p| if let Pick::Curve(c) = p { Some(*c) } else { None }).collect()
    }
}

/// What the screens show of it.
#[derive(Clone, Debug, Serialize)]
pub struct ShownPen {
    pub tool: PenTool,
    pub curves: Vec<ShownCurve>,
    pub points: Vec<P3>,
    pub areas: Vec<ShownArea>,
    /// the plane: a point of it, the way to the right, up, and out
    pub at: P3,
    pub right: P3,
    pub up: P3,
    pub out: P3,
    /// how much can still move
    pub free: usize,
    pub can_raise: bool,
    pub can_turn: bool,
    /// a curve is picked, and can be taken away or made a help line
    pub picked: bool,
    pub help: bool,
    /// several things can be picked, and get rules
    pub many: bool,
    pub picked_points: Vec<P3>,
    /// what fits to what is picked, for `act`: "rule:..."
    pub offers: Vec<ShownRule>,
    /// the rules what is picked has, for `act`: "unsay:..."
    pub rules: Vec<ShownRule>,
}
#[derive(Clone, Debug, Serialize)]
pub struct ShownRule {
    pub id: String,
    pub name: Text,
}
#[derive(Clone, Debug, Serialize)]
pub struct ShownCurve {
    pub points: Vec<P3>,
    pub picked: bool,
    pub help: bool,
    /// it can't move or grow any more
    pub settled: bool,
}
#[derive(Clone, Debug, Serialize)]
pub struct ShownArea {
    /// its border and its holes, closed lines
    pub loops: Vec<Vec<P3>>,
    pub on: bool,
}

/// What a finger has hold of while it draws.
#[derive(Clone, Copy, Debug)]
pub(super) enum Stroke {
    New { from: Vec2 },
    Point(u32),
    Curve { id: u32, from: Vec2 },
    Corner(u32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tie {
    Nothing,
    Point(u32),
    Curve(u32),
    Middle(u32),
}
struct Snapped {
    at: Vec2,
    tie: Tie,
    guides: Vec<[Vec2; 2]>,
}

/// Shorter than this nothing is drawn.
const SHORTEST: f64 = 0.2;

/// Everything a stroke needs besides the drawing.
struct Paper {
    mm: f64,
    /// corners and middles of the face under it
    ghosts: Vec<Vec2>,
    sizes: HashMap<String, Result<formula::Quantity, Text>>,
    unit: formula::Unit,
    /// seen in inches
    inches: bool,
}
use std::collections::{HashMap, HashSet};

impl Paper {
    fn size(&self, r: &Rule) -> Option<f64> {
        let kind = if matches!(r, Rule::Angle { .. }) { formula::Kind::Angle } else { formula::Kind::Length };
        match r.value()? {
            Num::Value(v) => Some(*v),
            Num::Formula { f } => Formula::parse(f).ok()?.compute(self.unit, |n| self.sizes.get(n)?.as_ref().ok().copied()).ok()?.to(kind, self.unit).ok(),
        }
    }
    fn solve(&self, s: &mut Sketch, pull: &[(u32, [f64; 2])]) -> bool {
        let v: HashMap<u32, f64> = s.rules.iter().filter_map(|r| Some((r.id, self.size(&r.rule)?))).collect();
        solve::place(s, &|id| v.get(&id).copied(), pull)
    }
    /// Adds a rule when it says something new and goes together with the others.
    fn say(&self, s: &mut Sketch, rule: Rule) {
        let old = s.clone();
        if let Ok((id, done)) = solve::try_rule(s, rule, &|r| self.size(r)) && done.twice.contains(&id) { *s = old }
    }
    fn tie(&self, s: &mut Sketch, p: u32, tie: Tie) {
        match tie {
            Tie::Nothing => {}
            Tie::Point(q) => s.merge(q, p),
            Tie::Curve(curve) => self.say(s, Rule::On { p, curve }),
            Tie::Middle(line) => self.say(s, Rule::Middle { p, line }),
        }
    }

    /// Where a finger at p means: an end or a middle, a curve, level with or upright over where the stroke began, in line with
    /// another point, or the next place of the grid. `not`: points and curves that move along.
    fn snapped(&self, s: &Sketch, p: Vec2, from: Option<Vec2>, not: &[u32]) -> Snapped {
        let reach = SNAP * 1.4 * self.mm;
        let g = grid(self.mm, self.inches);
        let to = |at: Vec2, tie: Tie| Snapped { at, tie, guides: Vec::new() };
        let near = |q: &Vec2| (*q - p).length();
        let free = |id: &u32| !not.contains(id);
        if let Some((id, at)) = s.points.iter().filter(|q| free(&q.id)).map(|q| (q.id, vec2(q.at[0], q.at[1]))).filter(|q| near(&q.1) < reach).min_by(|a, b| near(&a.1).total_cmp(&near(&b.1))) {
            return to(at, Tie::Point(id));
        }
        if let Some(q) = self.ghosts.iter().filter(|q| near(q) < reach).min_by(|a, b| near(a).total_cmp(&near(b))) { return to(*q, Tie::Nothing) }
        let curves = || s.curves.iter().filter(|c| free(&c.id));
        for c in curves() {
            if let Line::Line { a, b } = c.shape && let Some((a, b)) = s.at(a).zip(s.at(b)) && near(&((a + b) * 0.5)) < reach { return to((a + b) * 0.5, Tie::Middle(c.id)) }
        }
        // level with the start and upright over it, or in line with other points
        let (mut at, mut guides, mut held) = (vec2(snap(p.x, g), snap(p.y, g)), Vec::new(), [false; 2]);
        let close = SNAP * 0.8 * self.mm;
        if let Some(f) = from {
            if (p.y - f.y).abs() < close { at.y = f.y; held[1] = true } else if (p.x - f.x).abs() < close { at.x = f.x; held[0] = true }
        }
        let curve = curves().filter_map(|c| s.nearest(c.id, p).map(|q| (c.id, q))).filter(|q| near(&q.1) < close).min_by(|a, b| near(&a.1).total_cmp(&near(&b.1)));
        if let Some((id, q)) = curve {
            // on the curve, and level or upright too where both is possible
            let line = from.filter(|_| held[0] || held[1]).and_then(|f| s.nearest_along(id, f, if held[1] { vec2(1.0, 0.0) } else { vec2(0.0, 1.0) }, p)).filter(|q| near(q) < reach);
            return to(line.unwrap_or(q), Tie::Curve(id));
        }
        for q in s.points.iter().filter(|q| free(&q.id)).map(|q| vec2(q.at[0], q.at[1])).chain(self.ghosts.iter().copied()) {
            if !held[0] && (q.x - p.x).abs() < close * 0.7 { at.x = q.x; held[0] = true; guides.push(q) }
            if !held[1] && (q.y - p.y).abs() < close * 0.7 { at.y = q.y; held[1] = true; guides.push(q) }
        }
        Snapped { at, tie: Tie::Nothing, guides: guides.into_iter().map(|q| [q, at]).collect() }
    }

    /// The drawing with one more curve from where the stroke began to where the finger is, and the number of that curve.
    fn drawn(&self, s: &mut Sketch, tool: PenTool, from: Vec2, to: Vec2) -> (Option<u32>, Vec<[Vec2; 2]>) {
        if tool == PenTool::Offset { return (self.beside(s, from, to), Vec::new()) }
        let a = self.snapped(s, from, None, &[]);
        let b = self.snapped(s, to, matches!(tool, PenTool::Line | PenTool::Arc).then_some(a.at), &[]);
        let guides: Vec<[Vec2; 2]> = a.guides.into_iter().chain(b.guides).collect();
        let d = b.at - a.at;
        if d.length() < SHORTEST || (tool == PenTool::Rectangle && (d.x.abs() < SHORTEST || d.y.abs() < SHORTEST)) { return (None, guides) }
        if a.tie == b.tie && matches!(a.tie, Tie::Point(_)) { return (None, guides) }
        let id = match tool {
            PenTool::Line => {
                let (p, q) = (s.point(a.at.x, a.at.y), s.point(b.at.x, b.at.y));
                let line = s.line(p, q);
                self.tie(s, p, a.tie);
                self.tie(s, q, b.tie);
                if d.y.abs() < 1e-9 { self.say(s, Rule::Level { line }) } else if d.x.abs() < 1e-9 { self.say(s, Rule::Upright { line }) }
                line
            }
            PenTool::Rectangle => {
                let (p, l) = s.rectangle((a.at.x.min(b.at.x), a.at.y.min(b.at.y)), (a.at.x.max(b.at.x), a.at.y.max(b.at.y)));
                for e in [(a.at, a.tie), (b.at, b.tie)] {
                    if let Some(c) = p.iter().find(|c| s.at(**c).is_some_and(|q| (q - e.0).length() < 1e-9)) { self.tie(s, *c, e.1) }
                }
                l[0]
            }
            PenTool::Circle => {
                let c = s.point(a.at.x, a.at.y);
                let radius = if b.tie == Tie::Nothing { (snap(d.length() * 2.0, grid(self.mm, self.inches)) / 2.0).max(SHORTEST) } else { d.length() };
                let id = s.circle(c, radius);
                self.tie(s, c, a.tie);
                if let Tie::Point(p) = b.tie { self.say(s, Rule::On { p, curve: id }) }
                id
            }
            PenTool::Arc => {
                // at the end of one curve it goes on without a kink
                let goes_on = if let Tie::Point(p) = a.tie { s.leaves(p) } else { None };
                let left = |v: Vec2| vec2(-v.y, v.x);
                let (center, turns_left) = match goes_on {
                    Some((_, way)) => {
                        let n = left(way);
                        let k = d.dot(n);
                        if k.abs() < 1e-6 * d.length() { return (None, guides) }
                        let t = d.dot(d) / (2.0 * k);
                        (a.at + n * t, t > 0.0)
                    }
                    None => {
                        let (h, sag) = (d.length() / 2.0, d.length() / 4.0);
                        ((a.at + b.at) * 0.5 + left(d) * (((h * h + sag * sag) / (2.0 * sag) - sag) / d.length()), true)
                    }
                };
                let (c, p, q) = (s.point(center.x, center.y), s.point(a.at.x, a.at.y), s.point(b.at.x, b.at.y));
                let id = s.curve(if turns_left { Line::Arc { center: c, from: p, to: q } } else { Line::Arc { center: c, from: q, to: p } });
                self.tie(s, p, a.tie);
                self.tie(s, q, b.tie);
                if let Some((other, _)) = goes_on { self.say(s, Rule::Touching { a: other, b: id }) }
                id
            }
            PenTool::Erase | PenTool::Move | PenTool::Corner | PenTool::Offset => return (None, guides),
        };
        // a rule that did not fit was left out, so all is still sound; an arc whose ends moved is drawn through them
        (self.solve(s, &[]).then_some(id), guides)
    }

    /// A copy beside the outline that is nearest to where the stroke began, on the side and as far away as the finger.
    fn beside(&self, s: &mut Sketch, from: Vec2, to: Vec2) -> Option<u32> {
        let (c, at) = s.curves.iter().filter(|c| !c.help).filter_map(|c| s.nearest(c.id, from).map(|q| (c.id, q))).filter(|c| (c.1 - from).length() < REACH * self.mm).min_by(|a, b| (a.1 - from).length().total_cmp(&(b.1 - from).length()))?;
        let far = s.nearest(c, to).map_or(0.0, |q| (q - to).length());
        let far = snap(far, grid(self.mm, self.inches));
        if far < SHORTEST { return None }
        // which side of the way the curve goes
        let left = match s.shape(c)? {
            Line::Line { a, b } => { let (d, v) = (s.at(b)? - s.at(a)?, to - at); d.x * v.y - d.y * v.x > 0.0 }
            Line::Circle { center, .. } | Line::Arc { center, .. } => (to - s.at(center)?).length() < s.radius(c)?,
        };
        let old = s.clone();
        let Some((made, _)) = s.beside(c, if left { far } else { -far }) else { *s = old; return None };
        if self.solve(s, &[]) { made.first().copied() } else { *s = old; None }
    }
    /// A corner pulled inwards: the arc comes to where the finger is.
    fn cornered(&self, s: &Sketch, p: u32, to: Option<Vec2>, radius: f64) -> Option<(Sketch, u32)> {
        let (l, m) = s.corner(p)?;
        let at = s.at(p)?;
        let room = s.room_at(p)?;
        let r = match to {
            Some(to) => {
                let way = |l: u32| { let q = s.line_of(l); let far = if (q[0] - at).length() > (q[q.len() - 1] - at).length() { q[0] } else { q[q.len() - 1] }; (far - at) * (1.0 / (far - at).length()) };
                let half = way(l).dot(way(m)).clamp(-1.0, 1.0).acos() / 2.0;
                snap((to - at).length() / (1.0 / half.sin() - 1.0).max(0.05), grid(self.mm, self.inches))
            }
            None => radius,
        };
        // what is too much becomes the largest round number that fits
        let r = if r < room * 0.999 { r } else { (room * 9.0).floor() / 10.0 };
        if r < 0.1 { return None }
        let mut n = s.clone();
        let arc = n.round_corner(p, r)?;
        self.solve(&mut n, &[]).then_some((n, arc))
    }

    /// The drawing after a point or a curve was dragged to where the finger is. None: the rules don't allow it.
    fn moved(&self, s: &Sketch, what: Stroke, to: Vec2) -> Option<(Sketch, Vec<[Vec2; 2]>)> {
        let mut n = s.clone();
        match what {
            Stroke::Point(p) => {
                let mine: Vec<u32> = s.curves.iter().filter(|c| c.points().contains(&p)).flat_map(|c| c.points().into_iter().chain([c.id])).collect();
                let at = self.snapped(s, to, None, &mine);
                if let Tie::Point(q) = at.tie {
                    let mut joined = s.clone();
                    joined.merge(q, p);
                    if joined.is_sound() && self.solve(&mut joined, &[]) { return Some((joined, at.guides)) }
                }
                self.solve(&mut n, &[(p, [at.at.x, at.at.y])]).then_some((n, at.guides))
            }
            Stroke::Curve { id, from } => match s.shape(id)? {
                Line::Line { a, b } => {
                    let g = grid(self.mm, self.inches);
                    let d = to - from;
                    let d = vec2(snap(d.x, g), snap(d.y, g));
                    let (p, q) = (s.at(a)? + d, s.at(b)? + d);
                    self.solve(&mut n, &[(a, [p.x, p.y]), (b, [q.x, q.y])]).then_some((n, Vec::new()))
                }
                Line::Circle { center, .. } => {
                    let r = (snap((to - s.at(center)?).length() * 2.0, grid(self.mm, self.inches)) / 2.0).max(SHORTEST);
                    if let Line::Circle { radius, .. } = &mut n.curves.iter_mut().find(|c| c.id == id)?.shape { *radius = r }
                    self.solve(&mut n, &[]).then_some((n, Vec::new()))
                }
                Line::Arc { center, from: a, to: b } => {
                    // the circle through both ends and the finger
                    let (p, q) = (s.at(a)?, s.at(b)?);
                    let (u, v) = (q - p, to - p);
                    let k = 2.0 * (u.x * v.y - u.y * v.x);
                    if k.abs() < 1e-3 * u.length() * u.length().max(1.0) { return None }
                    let (uu, vv) = (u.dot(u), v.dot(v));
                    let c = p + vec2((v.y * uu - u.y * vv) / k, (u.x * vv - v.x * uu) / k);
                    // the finger on the other side of the line between the ends: it bends the other way
                    if k > 0.0 && let Line::Arc { from, to, .. } = &mut n.curves.iter_mut().find(|c| c.id == id)?.shape { std::mem::swap(from, to) }
                    self.solve(&mut n, &[(center, [c.x, c.y])]).then_some((n, Vec::new()))
                }
            },
            Stroke::New { .. } | Stroke::Corner(_) => None,
        }
    }
}

impl Inner {
    pub(super) fn sketch(&self) -> Option<&Sketch> {
        match &self.design.step(self.pen.as_ref()?.step)?.what { What::Draw { sketch, .. } => Some(sketch), _ => None }
    }
    /// The plane of the open drawing.
    pub(super) fn open_paper(&self) -> Option<Frame> {
        self.paper_frame(self.pen.as_ref()?.step)
    }
    /// The plane of a drawing, as its face is now.
    fn paper_frame(&self, step: u32) -> Option<Frame> {
        let What::Draw { on, plane, .. } = &self.design.step(step)?.what else { return None };
        let now = on.and_then(|r| self.state.bodies.iter().find_map(|b| {
            let f = &b.solid.faces()[r.find(&b.solid)? as usize];
            match f.surface { Surface::Plane { normal, .. } => Some(Plane { at: p3(f.center), out: p3(normal) }), _ => None }
        }));
        // its own shapes may have changed the face: what the drawing was computed with counts
        Some(self.state.drawings.get(&step).map(|d| d.frame).unwrap_or_else(|| now.unwrap_or(*plane).frame()))
    }
    fn paper(&self, mm: f64) -> Paper {
        let ghosts = self.pen.as_ref().and_then(|p| {
            let What::Draw { on: Some(r), .. } = &self.design.step(p.step)?.what else { return None };
            let frame = self.paper_frame(p.step)?;
            let (s, f) = self.state.bodies.iter().find_map(|b| Some((&b.solid, r.find(&b.solid)?)))?;
            let flat = |p: Vec3| { let q = frame.to_local(p); vec2(snap(q.x, 1e-6), snap(q.y, 1e-6)) };
            let mut all: Vec<Vec2> = Vec::new();
            for e in s.faces()[f as usize].loops.iter().flatten().map(|e| &s.edges()[e.0 as usize]) {
                match e.curve {
                    Curve3::Circle { center, .. } => all.push(flat(center)),
                    _ => if let (Some(a), Some(b)) = (e.corners.first(), e.corners.last()) { all.extend([flat(s.positions()[*a as usize]), flat(s.positions()[*b as usize])]) }
                }
            }
            if let Some((l, h)) = outline(s, f, &frame) { all.push(vec2(snap((l.0 + h.0) / 2.0, 1e-6), snap((l.1 + h.1) / 2.0, 1e-6))) }
            all.truncate(400);
            Some(all)
        }).unwrap_or_default();
        Paper { mm, ghosts, sizes: self.design.values(), unit: self.design.unit(), inches: self.inches() }
    }
    fn on_paper(&self, t: &Touch) -> Option<Vec2> {
        let f = self.paper_frame(self.pen.as_ref()?.step)?;
        t.on_plane(f.origin, f.z).map(|p| { let q = f.to_local(p); vec2(q.x, q.y) })
    }
    fn show_guides(&mut self, g: &[[Vec2; 2]]) {
        let Some(f) = self.pen.as_ref().and_then(|p| self.paper_frame(p.step)) else { return };
        self.guides = g.iter().map(|l| l.map(|p| p3(f.to_world(vec3(p.x, p.y, 0.0))))).collect();
    }

    /// "Draw": on the ground at once when there is nothing else, else the next touch says where.
    pub(super) fn draw(&mut self) {
        self.message = None;
        self.selection = Selection::None;
        if self.design.steps.is_empty() { return self.begin_drawing(None, Plane::default()) }
        self.armed = (self.armed != Some(Armed::Draw)).then_some(Armed::Draw);
    }
    pub(super) fn draw_on(&mut self, hit: Option<(u32, FaceId, Vec3, f64)>) {
        let Some((body, face, point, _)) = hit else { return self.begin_drawing(None, Plane::default()) };
        let solid = &self.state.body(body).expect("just hit").solid;
        let Surface::Plane { normal, .. } = solid.faces()[face as usize].surface else {
            self.message = Some(Text::new("Touch a flat face."));
            return;
        };
        self.begin_drawing(FaceRef::of(solid, face), Plane { at: p3(point), out: p3(normal) });
    }
    fn begin_drawing(&mut self, on: Option<FaceRef>, plane: Plane) {
        let mut step = 0;
        self.changing(|d| step = d.add(What::Draw { on, plane, sketch: Sketch::default() }));
        self.open_drawing(step, PenTool::Line);
    }
    pub(super) fn guess_unit(&mut self, guessed: bool) {
        if let Some(p) = &mut self.pen { p.guessed = guessed }
    }
    pub(super) fn open_drawing(&mut self, step: u32, tool: PenTool) {
        self.armed = None;
        self.selection = Selection::None;
        self.pen = Some(Pen { step, tool, picks: Vec::new(), radius: 2.0, fresh: Vec::new(), pending: None, areas: None, around: false, clash: None, guessed: false });
    }
    /// The drawing of the selected shape, or a drawing itself.
    pub(super) fn drawing_of(&self, step: u32) -> Option<u32> {
        match &self.design.step(step)?.what { What::Draw { .. } => Some(step), What::Shape { drawn: Some(d), .. } => self.design.step(d.draw).map(|s| s.id), _ => None }
    }
    pub(super) fn reopen(&mut self, step: u32) {
        if let Some(d) = self.drawing_of(step) { self.open_drawing(d, PenTool::Move) }
    }
    pub(super) fn close_drawing(&mut self) {
        let empty = self.sketch().is_some_and(|s| s.curves.is_empty());
        let Some(p) = self.pen.take() else { return };
        self.guides.clear();
        // nothing was drawn: as if it had never been begun
        if empty {
            if self.undo.last().is_some_and(|u| u.design.step(p.step).is_none() && u.link == self.link) { let u = self.undo.pop().expect("just seen"); self.go_to(u); self.want() } else { self.changing(|d| d.remove(p.step)) }
        }
    }
    /// After undo and the like the open drawing may be gone.
    pub(super) fn keep_pen(&mut self) {
        let there = self.sketch().is_some();
        if !there { self.pen = None }
        let curves: Vec<u32> = self.sketch().map(|s| s.curves.iter().map(|c| c.id).collect()).unwrap_or_default();
        let points: Vec<u32> = self.sketch().map(|s| s.points.iter().map(|p| p.id).collect()).unwrap_or_default();
        if let Some(p) = &mut self.pen { p.picks.retain(|c| match c { Pick::Curve(c) => curves.contains(c), Pick::Point(p) => points.contains(p) }); p.fresh.retain(|c| curves.contains(c)); p.pending = None; p.clash = None }
    }
    pub(super) fn pen_tool(&mut self, name: &str) -> bool {
        let (Some(tool), Some(p)) = (PenTool::named(name), &mut self.pen) else { return false };
        (p.tool, p.pending, p.around, p.clash) = (tool, None, false, None);
        // what was drawn last still shows its size, but the next touch begins a new choice
        p.picks.clear();
        self.message = None;
        true
    }
    pub(super) fn change_sketch(&mut self, with: Sketch) {
        self.guess_unit(false);
        let Some(step) = self.pen.as_ref().map(|p| p.step) else { return };
        self.changing(|d| { d.change(step, |w| if let What::Draw { sketch, .. } = w { *sketch = with }); });
    }

    pub(super) fn pen_tap(&mut self, t: &Touch) {
        self.message = None;
        let (Some(at), Some(s)) = (self.on_paper(t), self.sketch().cloned()) else { return };
        let paper = self.paper(t.mm);
        let near = s.curves.iter().filter_map(|c| s.nearest(c.id, at).map(|q| (c.id, (q - at).length()))).filter(|c| c.1 < REACH * 0.7 * t.mm).min_by(|a, b| a.1.total_cmp(&b.1)).map(|c| c.0);
        let Some(pen) = &mut self.pen else { return };
        pen.clash = None;
        if pen.around {
            match near.filter(|c| matches!(s.shape(*c), Some(Line::Line { .. }))) {
                Some(line) => { pen.around = false; self.turn_around(line) }
                None => self.message = Some(Text::new("Touch a straight line.")),
            }
            return;
        }
        match pen.tool {
            PenTool::Erase => {
                let Some(c) = near else { return };
                let mut n = s.clone();
                n.trim(c, at);
                // ends that lie on what is still there stay on it; the sizes that are left still hold
                if !paper.solve(&mut n, &[]) { n = s.clone(); n.remove(&[c]) }
                self.change_sketch(n);
                self.keep_pen();
            }
            PenTool::Move => {
                pen.fresh.clear();
                if self.many {
                    // a point lies on its lines: it is meant when the finger is on it
                    let point = s.points.iter().map(|p| (p.id, (vec2(p.at[0], p.at[1]) - at).length())).filter(|p| p.1 < REACH * 0.45 * t.mm).min_by(|a, b| a.1.total_cmp(&b.1)).map(|p| Pick::Point(p.0));
                    if let Some(p) = point.or(near.map(Pick::Curve)) {
                        if let Some(k) = pen.picks.iter().position(|q| *q == p) { pen.picks.remove(k); } else { pen.picks.push(p) }
                        return;
                    }
                    if !pen.picks.is_empty() { pen.picks.clear(); return }
                } else if let Some(c) = near { pen.picks = vec![Pick::Curve(c)]; return }
                let all = area::areas(&s);
                pen.picks.clear();
                if let Some(k) = all.iter().position(|a| a.contains(at)) {
                    let mut on = chosen(&pen.areas, &all);
                    if let Some(j) = on.iter().position(|j| *j == k) { on.remove(j); } else { on.push(k) }
                    pen.areas = Some(on.into_iter().map(|k| all[k].name()).collect());
                }
            }
            PenTool::Corner => {
                let radius = pen.radius;
                let p = s.points.iter().filter(|p| s.corner(p.id).is_some()).map(|p| (p.id, (vec2(p.at[0], p.at[1]) - at).length())).filter(|p| p.1 < REACH * t.mm).min_by(|a, b| a.1.total_cmp(&b.1));
                let Some((n, arc)) = p.and_then(|p| paper.cornered(&s, p.0, None, radius)) else {
                    self.message = Some(Text::new("Touch a corner where two straight lines meet."));
                    return;
                };
                self.change_sketch(n);
                if let Some(p) = &mut self.pen { p.picks = vec![Pick::Curve(arc)]; p.fresh = vec![arc] }
            }
            PenTool::Offset => {}
            tool => {
                let Some(from) = pen.pending else { pen.pending = Some(paper.snapped(&s, at, None, &[]).at); return };
                let mut n = s.clone();
                let (made, _) = paper.drawn(&mut n, tool, from, at);
                let Some(made) = made else { return };
                // lines and arcs go on from their end, until they come back to something that is there
                let end = paper.snapped(&s, at, Some(from), &[]);
                let goes_on = matches!(tool, PenTool::Line | PenTool::Arc) && !matches!(end.tie, Tie::Point(_));
                self.change_sketch(n);
                let fresh = self.made_by(tool, made);
                if let Some(p) = &mut self.pen { p.pending = goes_on.then_some(end.at); p.picks = vec![Pick::Curve(made)]; p.fresh = fresh }
            }
        }
    }

    /// The curves whose sizes say how large a new thing is.
    fn made_by(&self, tool: PenTool, curve: u32) -> Vec<u32> {
        // the sides of a rectangle have numbers in a row
        match tool {
            PenTool::Rectangle => vec![curve, curve + 1],
            // its size is the distance, which is said already
            PenTool::Offset => vec![],
            _ => vec![curve],
        }
    }

    pub(super) fn pen_grab(&mut self, t: &Touch) -> Option<Stroke> {
        let at = self.on_paper(t)?;
        let s = self.sketch()?;
        let pen = self.pen.as_ref()?;
        if pen.around { return None }
        let near = |d: f64| d < REACH * 0.8 * t.mm;
        match pen.tool {
            PenTool::Erase => None,
            PenTool::Corner => s.points.iter().filter(|p| s.corner(p.id).is_some()).map(|p| (p.id, (vec2(p.at[0], p.at[1]) - at).length())).filter(|p| near(p.1)).min_by(|a, b| a.1.total_cmp(&b.1)).map(|p| Stroke::Corner(p.0)),
            PenTool::Move => {
                let point = s.points.iter().map(|p| (p.id, (vec2(p.at[0], p.at[1]) - at).length())).filter(|p| near(p.1)).min_by(|a, b| a.1.total_cmp(&b.1));
                let curve = || s.curves.iter().filter_map(|c| s.nearest(c.id, at).map(|q| (c.id, (q - at).length()))).filter(|c| near(c.1)).min_by(|a, b| a.1.total_cmp(&b.1));
                // nothing there: the finger moves the view
                point.map(|p| Stroke::Point(p.0)).or_else(|| curve().map(|c| Stroke::Curve { id: c.0, from: at }))
            }
            _ => Some(Stroke::New { from: at }),
        }
    }
    /// The drawing while a finger is down. `before`: how it was when the finger came.
    pub(super) fn pen_drag(&mut self, stroke: Stroke, before: &Design, t: &Touch) -> Option<Design> {
        let to = self.on_paper(t)?;
        let step = self.pen.as_ref()?.step;
        let What::Draw { sketch, .. } = &before.step(step)?.what else { return None };
        let paper = self.paper(t.mm);
        let (new, guides, picked) = match stroke {
            Stroke::New { from } => {
                let mut n = sketch.clone();
                let (made, guides) = paper.drawn(&mut n, self.pen.as_ref()?.tool, from, to);
                (if made.is_some() { n } else { sketch.clone() }, guides, made)
            }
            Stroke::Corner(p) => { let (n, arc) = paper.cornered(sketch, p, Some(to), 0.0)?; if let (Some(r), Some(pen)) = (n.radius(arc), &mut self.pen) { pen.radius = r } (n, Vec::new(), Some(arc)) }
            _ => match paper.moved(sketch, stroke, to) {
                Some((n, g)) => (n, g, if let Stroke::Curve { id, .. } = stroke { Some(id) } else { None }),
                // where the rules don't let it go, it stays where it was last
                None => return None,
            },
        };
        self.show_guides(&guides);
        let fresh = self.pen.as_ref().map(|p| p.tool).zip(picked).map(|(t, c)| self.made_by(t, c)).unwrap_or_default();
        if let Some(p) = &mut self.pen { p.pending = None; if let Some(c) = picked { p.picks = if p.tool == PenTool::Offset { vec![] } else { vec![Pick::Curve(c)] }; p.fresh = fresh } }
        let mut d = before.clone();
        d.change(step, |w| if let What::Draw { sketch, .. } = w { *sketch = new });
        Some(d)
    }

    /// A part that was just turned around a line in a level drawing, and where that line points: up in the drawing.
    pub(super) fn lying(&self) -> Option<(u32, Vec3)> {
        let Selection::Shape(id) = self.selection else { return None };
        let What::Shape { kind: Kind::Turned, how: How::New, drawn: Some(d), .. } = &self.design.step(id)?.what else { return None };
        if self.design.steps.iter().any(|s| matches!(s.what, What::Move { body, .. } if body == id)) { return None }
        let g = self.state.drawings.get(&d.draw)?;
        let Line::Line { a, b } = g.sketch.shape(d.around?)? else { return None };
        let v = g.sketch.at(b)? - g.sketch.at(a)?;
        let v = if v.y < -1e-9 || (v.y.abs() <= 1e-9 && v.x < 0.0) { v * -1.0 } else { v };
        let up = (g.frame.x * v.x + g.frame.y * v.y).unit();
        (up.is_finite() && up.z.abs() < 0.1).then_some((id, up))
    }
    /// Turns it so that this line points up, and puts it on the ground.
    fn stand_up(&mut self) {
        let Some((body, up)) = self.lying() else { return };
        let Some(s) = self.state.body(body).map(|b| b.solid.clone()) else { return };
        // the turns about x and y that bring `up` to the top
        let turn = vec3(up.y.atan2(up.z).to_degrees(), (-up.x).clamp(-1.0, 1.0).asin().to_degrees(), 0.0);
        let turn = vec3(snap(turn.x, 1e-6), snap(turn.y, 1e-6), 0.0);
        let Ok(there) = s.transformed(&turned(s.bounds().center(), turn)) else { return };
        let lift = snap(-there.bounds().min.z, 1e-6);
        self.changing(|d| { d.add(What::Move { body, by: [0.0.into(), 0.0.into(), lift.into()], turn: [turn.x.into(), turn.y.into(), 0.0.into()] }); });
    }

    /// The things in `act` that belong to a drawing. False: it is something else.
    pub(super) fn pen_act(&mut self, what: &str) -> bool {
        if what == "stand" { self.stand_up(); return true }
        if what == "drawing" && let Selection::Shape(id) = self.selection { self.reopen(id); return true }
        if self.pen.is_some() && let Some(name) = what.strip_prefix("rule:") { self.give_rule(name); return true }
        if self.pen.is_some() && let Some(id) = what.strip_prefix("unsay:").and_then(|i| i.parse::<u32>().ok()) {
            if let Some(mut s) = self.sketch().cloned() { s.rules.retain(|r| r.id != id); self.change_sketch(s) }
            return true;
        }
        let Some(pen) = &mut self.pen else { return false };
        match what {
            "done" => { self.message = None; self.close_drawing() }
            "inches" => if pen.guessed { self.from_inches() },
            "raise" => self.make(Kind::Raised, None),
            "turn_around" => match pen.picked().filter(|c| self.sketch().is_some_and(|s| matches!(s.shape(*c), Some(Line::Line { .. })))) {
                Some(line) => self.turn_around(line),
                None => { if let Some(p) = &mut self.pen { p.around = true; p.pending = None } }
            },
            "take" => {
                let c = pen.curves();
                let Some(mut s) = self.sketch().cloned() else { return true };
                if c.is_empty() { return true }
                s.remove(&c);
                self.change_sketch(s);
                self.keep_pen();
            }
            "help" => {
                let c = pen.curves();
                let Some(mut s) = self.sketch().cloned() else { return true };
                let all = s.curves.iter().filter(|x| c.contains(&x.id)).all(|x| x.help);
                for x in s.curves.iter_mut().filter(|x| c.contains(&x.id)) { x.help = !all }
                self.change_sketch(s);
            }
            "unsay" => {
                let Some((old, new)) = pen.clash.take() else { return true };
                let Some(mut s) = self.sketch().cloned() else { return true };
                s.rules.retain(|r| r.id != old);
                let paper = self.paper(1.0);
                match solve::try_rule(&mut s, new, &|r| paper.size(r)) {
                    Ok(_) => self.change_sketch(s),
                    Err(_) => self.message = Some(Text::new("This size doesn't fit with the rest of the drawing.")),
                }
            }
            _ => return false,
        }
        true
    }
    /// One of the rules or sizes that were offered for what is picked.
    fn give_rule(&mut self, name: &str) {
        let (Some(mut s), Some(pen)) = (self.sketch().cloned(), &self.pen) else { return };
        let (picks, paper) = (pen.picks.clone(), self.paper(1.0));
        self.message = None;
        let mut fresh = Vec::new();
        match (name, &picks[..]) {
            ("join", [Pick::Point(a), Pick::Point(b)]) => s.merge(*a, *b),
            ("center", [Pick::Curve(a), Pick::Curve(b)]) => {
                let middle = |c: u32| match s.shape(c) { Some(Line::Circle { center, .. } | Line::Arc { center, .. }) => Some(center), _ => None };
                if let (Some(a), Some(b)) = (middle(*a), middle(*b)) { s.merge(a, b) }
            }
            ("mirror", _) => {
                let (Some(Pick::Curve(line)), curves) = (picks.last(), pen.curves()) else { return };
                fresh = s.mirrored(&curves, *line).unwrap_or_default();
            }
            _ => { let mut added = 0; for rule in s.rule_for(name, &picks) {
                let old = s.clone();
                match solve::try_rule(&mut s, rule.clone(), &|r| paper.size(r)) {
                    // one of two that belong together may say nothing new
                    Ok((id, done)) if done.twice.contains(&id) => s = old,
                    Ok(_) => added += 1,
                    Err(other) => {
                        let words = other.and_then(|o| s.rules.iter().find(|r| r.id == o)).map(|r| self.words(&r.rule));
                        let e = match words { Some(w) => Text::new("This doesn't go together with %1%.").with(w), None => Text::new("This doesn't fit with the rest of the drawing.") };
                        if let (Some(p), Some(o)) = (&mut self.pen, other) { p.clash = Some((o, rule)) }
                        self.message = Some(e);
                        return;
                    }
                }
            }
                if added == 0 { self.message = Some(Text::new("That is so already: it follows from the other sizes and rules.")) }
            }
        }
        if !s.is_sound() || !paper.solve(&mut s, &[]) {
            self.message = Some(Text::new("This doesn't fit with the rest of the drawing."));
            return;
        }
        let said = self.message.take();
        self.change_sketch(s);
        self.message = said;
        if let Some(p) = &mut self.pen { p.picks = fresh.into_iter().map(Pick::Curve).collect(); p.clash = None }
        self.keep_picks();
    }
    /// What is picked may be gone after a change.
    fn keep_picks(&mut self) {
        let Some(s) = self.sketch() else { return };
        let (c, q): (Vec<u32>, Vec<u32>) = (s.curves.iter().map(|c| c.id).collect(), s.points.iter().map(|p| p.id).collect());
        if let Some(p) = &mut self.pen { p.picks.retain(|x| match x { Pick::Curve(x) => c.contains(x), Pick::Point(x) => q.contains(x) }) }
    }
    fn turn_around(&mut self, line: u32) {
        self.make(Kind::Turned, Some(line));
    }
    /// The drawing becomes a part, or adds to the one it is on.
    fn make(&mut self, kind: Kind, around: Option<u32>) {
        let (Some(pen), Some(s)) = (&self.pen, self.sketch()) else { return };
        let all = area::areas(s);
        if all.is_empty() {
            self.message = Some(Text::new("Nothing is closed yet. Lines have to meet at their ends."));
            return;
        }
        let on = chosen(&pen.areas, &all);
        if on.is_empty() {
            self.message = Some(Text::new("Touch the area that becomes the part."));
            return;
        }
        let (draw, chosen_areas) = (pen.step, pen.areas.clone().unwrap_or_default());
        let areas = if pen.areas.is_some() { chosen_areas } else { Vec::new() };
        let body = match &self.design.step(draw).map(|s| &s.what) { Some(What::Draw { on: Some(r), .. }) => self.state.bodies.iter().find(|b| r.find(&b.solid).is_some()).map(|b| b.id), _ => None };
        let sizes = kind.begins(self.inches());
        let (how, body) = body.map_or((How::New, 0), |b| (How::Adds, b));
        let mut id = 0;
        self.changing(|d| id = d.add(What::Shape { kind, sizes, text: String::new(), place: Place::at(0.0, 0.0), how, body, drawn: Some(Drawn { draw, areas, around }) }));
        self.pen = None;
        self.guides.clear();
        self.selection = Selection::Shape(id);
    }

    /// The sizes of the drawing: those that were said, and the one of the curve that is picked.
    fn pen_sizes(&self) -> Vec<(String, &'static str, &'static str, f64, Vec2, Vec2, Option<String>)> {
        let (Some(s), Some(pen)) = (self.sketch(), &self.pen) else { return Vec::new() };
        let paper = self.paper(1.0);
        let along = |c: u32| -> Option<(Vec2, Vec2)> {
            match s.shape(c)? {
                Line::Line { a, b } => Some((s.at(a)?, s.at(b)?)),
                Line::Circle { center, radius } => { let (c, d) = (s.at(center)?, vec2(radius, radius) * std::f64::consts::FRAC_1_SQRT_2); Some((c - d, c + d)) }
                Line::Arc { center, .. } => Some((s.at(center)?, s.middle(c)?)),
            }
        };
        // a side that stays level or upright has the name people have for it
        let name_of = |line: u32| s.rules.iter().find_map(|r| match r.rule { Rule::Level { line: l } if l == line => Some("Width"), Rule::Upright { line: l } if l == line => Some("Height"), _ => None }).unwrap_or("Length");
        let mut out = Vec::new();
        let mut said = Vec::new();
        for r in &s.rules {
            let Some(v) = paper.size(&r.rule) else { continue };
            let formula = match r.rule.value() { Some(Num::Formula { f }) => Some(f.clone()), _ => None };
            let (name, lead, ends) = match r.rule {
                Rule::Length { line, .. } => { said.push(line); (name_of(line), "", along(line)) }
                Rule::Diameter { curve, .. } => { said.push(curve); ("Diameter", "Ø", along(curve)) }
                Rule::Radius { curve, .. } => { said.push(curve); ("Radius", "R", along(curve)) }
                Rule::Distance { p, q, .. } | Rule::Across { p, q, .. } | Rule::Up { p, q, .. } => ("Distance", "", s.at(p).zip(s.at(q))),
                Rule::FromLine { p, line, .. } => ("Distance", "", s.at(p).and_then(|p| Some((p, s.foot(line, p)?)))),
                Rule::Angle { a, b, .. } => ("Angle", "", s.middle(a).zip(s.middle(b))),
                Rule::Offset { ref pairs, .. } => ("Distance", "", pairs.first().and_then(|q| { let m = s.middle(q.of)?; Some((m, s.nearest(q.copy, m)?)) })),
                _ => continue,
            };
            if let Some((a, b)) = ends { out.push((format!("r{}", r.id), name, lead, v, a, b, formula)) }
        }
        let mut shown: Vec<u32> = pen.fresh.clone();
        if let Some(c) = pen.picked() && !shown.contains(&c) { shown.push(c) }
        for c in shown {
            let (false, Some((a, b))) = (said.contains(&c), along(c)) else { continue };
            let (name, lead, v) = match s.shape(c) { Some(Line::Circle { radius, .. }) => ("Diameter", "Ø", 2.0 * radius), Some(Line::Arc { .. }) => ("Radius", "R", (b - a).length()), _ => (name_of(c), "", (b - a).length()) };
            out.push((format!("c{c}"), name, lead, v, a, b, None));
        }
        out
    }
    pub(super) fn pen_values(&self) -> Vec<Value> {
        self.pen_sizes().into_iter().map(|(key, name, _, v, _, _, formula)| {
            let angle = name == "Angle";
            Value { key, name, value: if angle { number(v) } else { self.said(v) }, unit: if angle { "°" } else if self.inches() { "in" } else { "mm" }, formula }
        }).collect()
    }
    pub(super) fn pen_marks(&self) -> Vec<Mark> {
        let (Some(s), Some(f)) = (self.sketch(), self.pen.as_ref().and_then(|p| self.paper_frame(p.step))) else { return Vec::new() };
        // beside the drawing, away from its middle
        let n = s.points.len().max(1) as f64;
        let mid = s.points.iter().fold(vec2(0.0, 0.0), |m, p| m + vec2(p.at[0], p.at[1])) * (1.0 / n);
        let large = s.points.iter().map(|p| (vec2(p.at[0], p.at[1]) - mid).length()).fold(0.0, f64::max);
        let out = (large * 0.2).clamp(2.0, 16.0);
        self.pen_sizes().into_iter().map(|(key, name, lead, v, a, b, _)| {
            let d = b - a;
            let side = if lead.is_empty() && name != "Angle" && d.length() > 1e-9 { let n = vec2(-d.y, d.x) * (1.0 / d.length()); let k = ((a + b) * 0.5 - mid).dot(n); n * if k < 0.0 { -out } else { out } } else { vec2(0.0, 0.0) };
            let w = |p: Vec2| p3(f.to_world(vec3(p.x, p.y, 0.0)));
            Mark { key, name, value: if name == "Angle" { number(v) } else { self.said(v) }, lead, a: w(a + side), b: w(b + side), from_a: w(a), from_b: w(b), side: None }
        }).collect()
    }
    /// A typed size. What it contradicts is named, and can be taken away instead.
    pub(super) fn pen_set(&mut self, key: &str, typed: &str) -> Result<(), Text> {
        let (Some(mut s), Some(id)) = (self.sketch().cloned(), key.get(1..).and_then(|k| k.parse::<u32>().ok())) else { return Ok(()) };
        let was = if key.starts_with('r') { s.rules.iter().position(|r| r.id == id) } else { None };
        let old = was.map(|at| s.rules[at].rule.clone());
        let angle = matches!(old, Some(Rule::Angle { .. }));
        let kind = if angle { formula::Kind::Angle } else { formula::Kind::Length };
        let parsed = Formula::parse(typed).map_err(|p| p.text)?;
        let names = self.design.values();
        let (v, num) = self.typed(&parsed, typed, kind, &names)?;
        if !angle && !(LEAST_SIZE..=2000.0).contains(&v) { return Err(Text::new("%1% has to be between %2% and %3%.").with("The size").with_length(LEAST_SIZE).with_length(2000.0)) }
        let paper = self.paper(1.0);
        let rule = match old {
            Some(mut r) => { if let Some(n) = r.value_mut() { *n = num } s.rules.retain(|r| r.id != id); r }
            None => match s.shape(id) {
                Some(Line::Line { .. }) => Rule::Length { line: id, value: num },
                Some(Line::Circle { .. }) => Rule::Diameter { curve: id, value: num },
                Some(Line::Arc { .. }) => Rule::Radius { curve: id, value: num },
                None => return Err(Text::new("This line is gone.")),
            },
        };
        match solve::try_rule(&mut s, rule.clone(), &|r| paper.size(r)) {
            Ok((new, _)) => {
                // it keeps its number and its place: who types one size after the other finds them where they were
                if let (Some(at), Some(now)) = (was, s.rules.iter().position(|r| r.id == new)) {
                    let mut said = s.rules.remove(now);
                    said.id = id;
                    s.rules.insert(at.min(s.rules.len()), said);
                }
                self.change_sketch(s);
                if let Some(p) = &mut self.pen { p.clash = None }
                Ok(())
            }
            Err(other) => {
                let words = other.and_then(|o| s.rules.iter().find(|r| r.id == o)).map(|r| self.words(&r.rule));
                if let (Some(p), Some(o)) = (&mut self.pen, other) { p.clash = Some((o, rule)) }
                let e = match words { Some(w) => Text::new("This doesn't go together with %1%.").with(w), None => Text::new("This size doesn't fit with the rest of the drawing.") };
                self.message = Some(e.clone());
                Err(e)
            }
        }
    }
    fn words(&self, r: &Rule) -> String {
        let paper = self.paper(1.0);
        match (r, paper.size(r)) {
            (Rule::Angle { .. }, Some(v)) => format!("the angle of {}°", number(v)),
            (Rule::Diameter { .. }, Some(v)) => format!("the diameter of {} {}", self.said(v), if self.inches() { "in" } else { "mm" }),
            (_, Some(v)) => format!("the size of {} {}", self.said(v), if self.inches() { "in" } else { "mm" }),
            (Rule::Level { .. }, _) => "a line that stays level".into(),
            (Rule::Upright { .. }, _) => "a line that stays upright".into(),
            (Rule::Touching { .. }, _) => "a smooth joint".into(),
            (Rule::On { .. } | Rule::Middle { .. }, _) => "a point that stays on its line".into(),
            _ => "another rule".into(),
        }
    }

    pub(super) fn pen_hint(&self) -> Option<Text> {
        let p = self.pen.as_ref()?;
        Some(Text::new(if p.around { "Touch the line it turns around." } else if p.pending.is_some() { "Touch the other end." } else { p.tool.hint() }))
    }
    pub(super) fn pen_offer(&self) -> Option<Offer> {
        let p = self.pen.as_ref()?;
        if p.guessed { return Some(Offer { text: None, label: Text::new("It is in inches"), act: "inches" }) }
        let (old, _) = p.clash.as_ref()?;
        let r = self.sketch()?.rules.iter().find(|r| r.id == *old)?;
        Some(Offer { text: None, label: if r.rule.value().is_some() { Text::new("Take away %1%").with(self.words(&r.rule)) } else { Text::new("Take away \"%1%\"").with(Sketch::name_of(&r.rule)) }, act: "unsay" })
    }
    pub(super) fn shown_pen(&self) -> Option<ShownPen> {
        let (p, s) = (self.pen.as_ref()?, self.sketch()?);
        let f = self.paper_frame(p.step)?;
        // in ten thousandths of a millimeter: a page with a thousand lines gets half as long
        let w = |q: Vec2| p3(f.to_world(vec3(q.x, q.y, 0.0))).map(|v| snap(v, 1e-4));
        let all = area::areas(s);
        let on = chosen(&p.areas, &all);
        let picked: Vec<&crate::sketch::Curve> = s.curves.iter().filter(|x| p.picks.contains(&Pick::Curve(x.id))).collect();
        let settled: HashSet<u32> = self.state.drawings.get(&p.step).map(|d| d.settled.iter().copied().collect()).unwrap_or_default();
        let still = |c: &crate::sketch::Curve| c.points().iter().all(|p| settled.contains(p)) && (settled.contains(&c.id) || !matches!(c.shape, Line::Circle { .. }));
        let used: HashSet<u32> = s.curves.iter().flat_map(|c| c.points()).collect();
        let about = |r: &Rule| { let (q, c) = r.about(); p.picks.iter().any(|x| match x { Pick::Curve(x) => c.contains(x), Pick::Point(x) => q.contains(x) }) };
        let mut points: Vec<P3> = s.points.iter().filter(|p| used.contains(&p.id)).map(|p| w(vec2(p.at[0], p.at[1]))).collect();
        points.extend(p.pending.map(w));
        Some(ShownPen {
            tool: p.tool,
            curves: s.curves.iter().map(|c| ShownCurve { points: s.line_of(c.id).into_iter().map(w).collect(), picked: p.picks.contains(&Pick::Curve(c.id)), help: c.help, settled: still(c) }).collect(),
            points,
            can_raise: !on.is_empty(),
            can_turn: !on.is_empty() && s.curves.iter().any(|c| matches!(c.shape, Line::Line { .. })),
            areas: all.iter().enumerate().map(|(k, a)| ShownArea { loops: a.lines().into_iter().map(|l| l.into_iter().map(w).collect()).collect(), on: on.contains(&k) }).collect(),
            at: p3(f.origin),
            right: p3(f.x),
            up: p3(f.y),
            out: p3(f.z),
            free: self.state.drawings.get(&p.step).map_or(0, |d| d.free),
            help: !picked.is_empty() && picked.iter().all(|c| c.help),
            picked: !picked.is_empty(),
            many: self.many,
            picked_points: p.picks.iter().filter_map(|x| if let Pick::Point(x) = x { s.at(*x) } else { None }).map(w).collect(),
            offers: if self.many { s.offers(&p.picks).into_iter().map(|(id, name)| ShownRule { id: id.into(), name: Text::new(name) }).collect() } else { Vec::new() },
            rules: if self.many { s.rules.iter().filter(|r| r.rule.value().is_none() && about(&r.rule)).map(|r| ShownRule { id: r.id.to_string(), name: Text::new(Sketch::name_of(&r.rule)) }).collect() } else { Vec::new() },
        })
    }
}

/// Which areas become the part.
fn chosen(names: &Option<Vec<AreaRef>>, all: &[Area]) -> Vec<usize> {
    let Some(names) = names else { return filled(all) };
    let mut on: Vec<usize> = area::find_all(names, all).into_iter().flatten().collect();
    on.sort_unstable();
    on.dedup();
    on
}
