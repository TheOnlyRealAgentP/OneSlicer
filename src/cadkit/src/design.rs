//! A design: its steps, and what comes out of them.
//!
//! Nothing here changes in place. A change makes a new list of steps that shares the old ones, so undo is keeping the old
//! list. The result of every step is kept too: after a change only the steps behind it are computed again. A step that
//! can't be done is left out with a note, and the design goes on with the part as it was before it.

use crate::area::{self, Area, AreaRef};
use crate::formula::{self, Formula, Quantity, Unit};
use crate::letters::Font;
use crate::many::{Keep, Many};
use crate::shapes::{Kind, Shape, said};
use crate::sketch::{Shape as Line, Sketch};
use crate::solve;
use crate::text::Text;
use crate::thread;
use serde::{Deserialize, Serialize};
use solidkit::combine::{self, Effect, Outcome};
use solidkit::edit::Blend;
use solidkit::make::{self, Detail};
use solidkit::{Box3, Curve3, EdgeId, ErrorKind, FaceId, FaceName, Frame, Job, Solid, Surface, Transform, Vec3, edit, vec2, vec3};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

pub const MOST_STEPS: usize = 2000;
pub type P3 = [f64; 3];

pub fn v3(p: P3) -> Vec3 {
    vec3(p[0], p[1], p[2])
}
pub fn p3(v: Vec3) -> P3 {
    [v.x, v.y, v.z]
}

/// A number that was typed or dragged, or that comes from a formula.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Num {
    Value(f64),
    Formula { f: String },
}
impl From<f64> for Num {
    fn from(v: f64) -> Self {
        Num::Value(v)
    }
}

/// A face as a step remembers it: the step and role that made it, and where it was.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FaceRef {
    pub step: u32,
    pub role: u32,
    pub piece: u32,
    pub near: P3,
}
impl FaceRef {
    pub fn of(solid: &Solid, face: FaceId) -> Option<FaceRef> {
        let f = solid.faces().get(face as usize)?;
        Some(FaceRef { step: f.name.step, role: f.name.role, piece: f.name.piece, near: p3(f.center) })
    }
    pub fn find(&self, solid: &Solid) -> Option<FaceId> {
        solid.find_face(FaceName { step: self.step, role: self.role, piece: self.piece }, v3(self.near))
    }
}

/// An edge as a step remembers it: the faces on both sides of it, and where it was.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EdgeRef {
    pub faces: [FaceRef; 2],
    pub piece: u32,
    pub near: P3,
}
impl EdgeRef {
    pub fn of(solid: &Solid, edge: EdgeId) -> Option<EdgeRef> {
        let e = solid.edges().get(edge as usize)?;
        Some(EdgeRef { faces: [FaceRef::of(solid, e.faces[0])?, FaceRef::of(solid, e.faces[1])?], piece: e.piece, near: p3(e.center) })
    }
    pub fn find(&self, solid: &Solid) -> Option<EdgeId> {
        solid.find_edge(self.faces[0].find(solid)?, self.faces[1].find(solid)?, self.piece, v3(self.near))
    }
}

/// A plane to put things on.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Plane {
    pub at: P3,
    pub out: P3,
}
impl Default for Plane {
    fn default() -> Self {
        Plane { at: [0.0; 3], out: [0.0, 0.0, 1.0] }
    }
}
impl Plane {
    /// Its origin is where the origin of the design falls onto the plane, x follows the x axis of the design, and on the
    /// sides of a part "up" is up. So things on a face stay where they are when only the size of the face changes.
    pub fn frame(&self) -> Frame {
        let z = v3(self.out).unit();
        let z = if z.is_finite() && z.length() > 0.5 { z } else { Vec3::Z };
        let origin = z * v3(self.at).dot(z);
        let x = if z.x.abs() < 0.9 { Vec3::X } else { Vec3::Y };
        let f = Frame::with_x(origin, z, x);
        if f.y.z < -1e-9 { Frame { x: f.x * -1.0, y: f.y * -1.0, ..f } } else { f }
    }
}

/// Where a shape is: on a face (or on the ground), at x and y of that plane, lifted, and turned.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<FaceRef>,
    /// the plane of that face when the shape was put there; used when the face is gone
    pub plane: Plane,
    pub x: Num,
    pub y: Num,
    pub lift: Num,
    /// about x, y and z of the plane, in degrees
    pub turn: [Num; 3],
}
impl Place {
    pub fn at(x: f64, y: f64) -> Self {
        Place { on: None, plane: Plane::default(), x: x.into(), y: y.into(), lift: 0.0.into(), turn: [0.0.into(), 0.0.into(), 0.0.into()] }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum How {
    /// a part of its own
    New,
    Adds,
    Cuts,
}

/// The part of a drawing a shape is made from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Drawn {
    /// the step of the drawing
    pub draw: u32,
    /// none: all that is enclosed, without the holes
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub areas: Vec<AreaRef>,
    /// the line it turns around
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub around: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum What {
    Shape {
        kind: Kind,
        sizes: Vec<(String, Num)>,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        text: String,
        place: Place,
        how: How,
        /// the part it adds to or cuts
        body: u32,
        /// what of which drawing it is made from; it stands where the drawing is
        #[serde(default, skip_serializing_if = "Option::is_none")]
        drawn: Option<Drawn>,
    },
    /// A drawing on a face or on the ground. It can be all there is.
    Draw {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on: Option<FaceRef>,
        /// the plane of that face when the drawing was begun
        plane: Plane,
        sketch: Sketch,
    },
    /// A model that was opened and prepared; the solid itself is kept beside the steps. One of several parts of an object
    /// has a name, and a number for the plate.
    Open { model: u32, #[serde(default, skip_serializing_if = "String::is_empty")] name: String, #[serde(default, skip_serializing_if = "no_key")] key: u32 },
    Pull { body: u32, face: FaceRef, by: Num },
    /// a hole or pin gets another diameter
    Resize { body: u32, face: FaceRef, diameter: Num },
    /// a hole, pin or pocket moves along the axes of the design
    Shift { body: u32, face: FaceRef, by: [Num; 3] },
    /// a hole, pin or pocket goes, and the part closes over it
    Remove { body: u32, face: FaceRef },
    /// the whole part, first turned about its middle, then moved
    Move { body: u32, by: [Num; 3], turn: [Num; 3] },
    Combine { body: u32, with: u32, op: Op },
    /// the whole part larger or smaller, around the middle of its foot
    Scale { body: u32, by: Num },
    /// cut flat at this height above the lowest point
    Flatten { body: u32, height: Num },
    /// edges, and all that go on from them without a kink, get round or a slope. `other`: the slope begins at another
    /// distance on the second face, 0: at the same
    Blend { body: u32, edges: Vec<EdgeRef>, bevel: bool, size: Num, #[serde(default = "nothing", skip_serializing_if = "is_nothing")] other: Num },
    /// only walls stay; without open faces it is closed all around
    Hollow { body: u32, open: Vec<FaceRef>, wall: Num },
    /// a screw thread on a pin or in a hole. `gap`: between screw and nut when both are printed. `length` 0: all of it, else from
    /// the upper end, or with `lower` from the other one
    Thread { body: u32, face: FaceRef, diameter: Num, pitch: Num, gap: Num, #[serde(default = "nothing", skip_serializing_if = "is_nothing")] length: Num, #[serde(default, skip_serializing_if = "std::ops::Not::not")] lower: bool },
    /// a shape once more at other places, again and again
    Repeat { of: u32, many: Many },
    /// the whole part, mirrored at a flat face of its own
    Mirror { body: u32, face: FaceRef, keep: Keep },
    Delete { body: u32 },
}

fn no_key(k: &u32) -> bool {
    *k == 0
}
fn nothing() -> Num {
    Num::Value(0.0)
}
fn is_nothing(n: &Num) -> bool {
    *n == nothing()
}

impl What {
    /// A step that a finger began and that came to nothing.
    pub fn does_nothing(&self) -> bool {
        let zero = |n: &[Num]| n.iter().all(|n| *n == Num::Value(0.0));
        match self {
            What::Pull { by, .. } => zero(std::slice::from_ref(by)),
            What::Shift { by, .. } => zero(by),
            What::Move { by, turn, .. } => zero(by) && zero(turn),
            _ => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    Join,
    Cut,
    Common,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub id: u32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
    pub what: What,
}

/// Where an opened model comes from.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Source {
    pub name: String,
    pub page: String,
    pub license: String,
    pub author: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Design {
    pub title: String,
    pub inches: bool,
    /// values with names, and their formulas
    #[serde(default)]
    pub names: Vec<(String, String)>,
    /// what people read instead of a name, where that says more
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<(String, String)>,
    pub steps: Vec<Arc<Step>>,
    /// the number of the next step; numbers are never used twice, because faces are named after them
    pub next: u32,
    #[serde(default)]
    pub source: Source,
    /// nuts, caps and screws made for a thread, and that thread: they follow it
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mates: Vec<(u32, u32)>,
    /// the drawing on paper, when there is one
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leaf: Option<crate::leaf::Leaf>,
}
impl Default for Design {
    fn default() -> Self {
        Design { title: String::new(), inches: false, names: Vec::new(), labels: Vec::new(), steps: Vec::new(), next: 1, source: Source::default(), mates: Vec::new(), leaf: None }
    }
}

impl Design {
    pub fn unit(&self) -> Unit {
        if self.inches { Unit::Inch } else { Unit::Millimeter }
    }
    pub fn step(&self, id: u32) -> Option<&Arc<Step>> {
        self.steps.iter().find(|s| s.id == id)
    }
    /// Adds a step at the end and gives its number.
    pub fn add(&mut self, what: What) -> u32 {
        let id = self.next;
        self.next += 1;
        self.steps.push(Arc::new(Step { id, off: false, what }));
        id
    }
    pub fn change(&mut self, id: u32, with: impl FnOnce(&mut What)) -> bool {
        let Some(s) = self.steps.iter_mut().find(|s| s.id == id) else { return false };
        with(&mut Arc::make_mut(s).what);
        true
    }
    pub fn remove(&mut self, id: u32) {
        self.steps.retain(|s| s.id != id);
    }
    pub fn values(&self) -> HashMap<String, Result<Quantity, Text>> {
        formula::compute_all(&self.names, self.unit())
    }
}

#[derive(Clone, Debug)]
pub struct Body {
    /// the step that made it
    pub id: u32,
    pub solid: Solid,
}

/// Something about a step that the user should know. `left_out`: it could not be done.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub step: u32,
    pub text: Text,
    pub left_out: bool,
    /// the size was too large; this one fits
    pub most: Option<f64>,
}

/// What there is to see of a step that changes edges or takes out the inside.
#[derive(Clone, Debug, Default)]
pub struct Extra {
    /// where its arrow is, and the way out of the part
    pub at: Vec3,
    pub out: Vec3,
    /// the edges it is about, or the place that is in its way: pairs of points
    pub lines: Vec<[f32; 3]>,
}

/// What there is after a step.
#[derive(Clone, Debug, Default)]
pub struct State {
    pub bodies: Vec<Body>,
    pub notes: Vec<Note>,
    /// where each shape stands, and what it looks like by itself
    pub shapes: HashMap<u32, (Frame, Solid)>,
    pub extras: HashMap<u32, Arc<Extra>>,
    pub drawings: HashMap<u32, Arc<Drawing>>,
    /// how each part was moved, turned and scaled as a whole: what was painted on it goes along
    pub moved: HashMap<u32, Transform>,
    /// what each part was before it was hollowed out, by that step
    pub whole: HashMap<u32, Solid>,
    /// what came of each screw thread
    pub threads: HashMap<u32, thread::Made>,
    /// the shapes with all sizes as numbers, for those who repeat them
    pub(crate) made: HashMap<u32, Arc<Step>>,
    /// what is repeated by a step, and all places in the plane of the first one
    pub(crate) sets: HashMap<u32, (u32, Vec<Transform>)>,
    /// the plane each shape was put on, as it was then
    pub(crate) planes: HashMap<u32, Frame>,
    /// which part a shape, a rounding or a drawing belongs to, and how that part was moved since then
    pub(crate) of: HashMap<u32, u32>,
    pub(crate) went: HashMap<u32, Transform>,
}
/// A drawing with all its rules kept.
#[derive(Clone, Debug)]
pub struct Drawing {
    pub frame: Frame,
    pub sketch: Sketch,
    pub areas: Vec<Area>,
    /// how much can still move
    pub free: usize,
    /// rules that say nothing new
    pub twice: Vec<u32>,
    /// points and circles that can't move or grow any more
    pub settled: Vec<u32>,
}
fn frame_moved(f: &Frame, t: &Transform) -> Frame {
    Frame { origin: t.point(f.origin), x: t.vector(f.x).unit(), y: t.vector(f.y).unit(), z: t.vector(f.z).unit() }
}
impl State {
    pub(crate) fn go_along(&mut self, body: u32, t: &Transform) {
        let m = self.moved.entry(body).or_default();
        *m = m.then(t);
        for (step, _) in self.of.iter().filter(|o| *o.1 == body) {
            // what is made from a drawing later belongs where the part is by then
            if let Some(d) = self.drawings.get_mut(step) { let d = Arc::make_mut(d); d.frame = frame_moved(&d.frame, t); continue }
            let w = self.went.entry(*step).or_default();
            *w = w.then(t);
        }
    }
    /// A shape where it is now: its part may have been moved since it was made.
    pub fn shape(&self, step: u32) -> Option<(Frame, Solid)> {
        let (f, s) = self.shapes.get(&step)?;
        Some(match self.went.get(&step) { Some(t) => (frame_moved(f, t), s.transformed(t).unwrap_or_else(|_| s.clone())), None => (*f, s.clone()) })
    }
    /// A thread where it is now.
    pub fn thread(&self, step: u32) -> Option<thread::Made> {
        let m = self.threads.get(&step)?.clone();
        Some(match self.went.get(&step) { Some(t) => thread::Made { at: t.point(m.at), axis: t.vector(m.axis).unit(), ..m }, None => m })
    }
    /// The plane a shape is on, where it is now.
    pub fn plane(&self, step: u32) -> Option<Frame> {
        let f = self.planes.get(&step)?;
        Some(self.went.get(&step).map_or(*f, |t| frame_moved(f, t)))
    }
    pub fn extra(&self, step: u32) -> Option<Arc<Extra>> {
        let x = self.extras.get(&step)?;
        let Some(t) = self.went.get(&step) else { return Some(x.clone()) };
        let line = |p: &[f32; 3]| { let q = t.point(vec3(f64::from(p[0]), f64::from(p[1]), f64::from(p[2]))); [q.x as f32, q.y as f32, q.z as f32] };
        Some(Arc::new(Extra { at: t.point(x.at), out: if x.out == Vec3::ZERO { x.out } else { t.vector(x.out).unit() }, lines: x.lines.iter().map(line).collect() }))
    }
    pub fn body(&self, id: u32) -> Option<&Body> {
        self.bodies.iter().find(|b| b.id == id)
    }
    pub fn note(&self, step: u32) -> Option<&Note> {
        self.notes.iter().find(|n| n.step == step)
    }
}

/// Opened models by number.
pub type Models = HashMap<u32, Model>;
/// An opened model, with a number made from all of it: two designs may use the same place in the list for different models.
#[derive(Clone)]
pub struct Model {
    pub solid: Solid,
    pub print: u64,
    /// the triangles as they came, in millimeters
    pub raw: Option<Arc<Raw>>,
}
impl From<Solid> for Model {
    fn from(solid: Solid) -> Self {
        Model { print: solid.fingerprint(), solid, raw: None }
    }
}
pub struct Raw {
    pub corners: Vec<[f32; 3]>,
    pub triangles: Vec<[u32; 3]>,
}

/// Everything besides the steps that they need.
#[derive(Clone, Default)]
pub struct Store {
    pub models: Arc<Models>,
    pub font: Option<Font>,
}

const MOST_KEPT: usize = 400;
/// Fewer new steps than this are done before a first look would be worth it, and a first look that has to do more of them one by one is given up.
const FEW: usize = 12;

/// What a result is for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum For {
    /// it is kept, saved and printed: always step by step
    Good,
    /// a finger drags: a size that is too large is shown as large as it fits
    Dragging,
    /// shown until the good one is there
    FirstLook,
}

/// So many steps are done in one go for the result that is kept, too, where their order makes no difference, and proved at the end. They are counted from the
/// beginning of the design, and only full blocks are done that way: what comes out depends on the design, not on how it came about.
const BLOCK: usize = 24;
/// So many blocks are one large one as soon as all of them are full: the longer the quicker.
const LARGE_BLOCK: usize = 4;

/// A result that is kept: when it was used last, and up to where its block is done step by step because together did not work.
struct Kept {
    used: u64,
    state: State,
    apart: usize,
}
/// A step with its values, the key of all up to it, and where its block ends, if that is full (else 0).
struct Planned<'a> {
    step: &'a Arc<Step>,
    fixed: Result<Step, Text>,
    key: u64,
    full: usize,
}
/// On the way through the steps.
#[derive(Default)]
struct Walk {
    state: State,
    /// steps before this one are done one by one: together did not work for them
    apart: usize,
    /// from here on the results are not kept: they rest on some that were made in one go
    loose: bool,
    one_by_one: usize,
}

/// Computes designs and keeps the results of their steps.
#[derive(Default)]
pub struct Computer {
    /// (for tests) another length of a block; 1: every step by itself
    block: Option<usize>,
    states: HashMap<u64, Kept>,
    shapes: HashMap<u64, (u64, Solid)>,
    /// the keys of the design that was shown last while a finger dragged, and what there is before the step it drags
    pulled: Vec<u64>,
    before: Option<(u64, State)>,
    clock: u64,
    /// a finger drags: a size that is too large is cut down to what fits
    live: bool,
    shortened: bool,
    /// while several steps are done in one go: how far the part reaches with what is added before
    reach: Option<Box3>,
    /// the step that is being worked on, for those who watch
    pub now: std::sync::Arc<std::sync::atomic::AtomicU32>,
}

struct Values<'a> {
    names: &'a HashMap<String, Result<Quantity, Text>>,
    unit: Unit,
}
impl Values<'_> {
    fn get(&self, n: &Num, kind: formula::Kind) -> Result<f64, Text> {
        match n {
            Num::Value(v) if v.is_finite() => Ok(*v),
            Num::Value(_) => Err(Text::new("This number can't be read.")),
            Num::Formula { f } => {
                let f = Formula::parse(f).map_err(|p| p.text)?;
                f.compute(self.unit, |n| self.names.get(n)?.as_ref().ok().copied()).map_err(|p| p.text)?.to(kind, self.unit)
            }
        }
    }
    fn length(&self, n: &Num) -> Result<f64, Text> {
        self.get(n, formula::Kind::Length)
    }
    fn vector(&self, n: &[Num; 3]) -> Result<Vec3, Text> {
        Ok(vec3(self.length(&n[0])?, self.length(&n[1])?, self.length(&n[2])?))
    }
    /// The step with all formulas replaced by their values: two steps that come to the same are the same.
    fn fixed(&self, s: &Step) -> Result<Step, Text> {
        let mut s = s.clone();
        let len = |n: &mut Num| -> Result<(), Text> { *n = self.length(n)?.into(); Ok(()) };
        let deg = |n: &mut Num| -> Result<(), Text> { *n = self.get(n, formula::Kind::Angle)?.into(); Ok(()) };
        match &mut s.what {
            What::Shape { sizes, place, .. } => {
                sizes.iter_mut().try_for_each(|(k, n)| if k == "angle" { deg(n) } else if k == "teeth" { *n = self.get(n, formula::Kind::Plain)?.into(); Ok(()) } else { len(n) })?;
                [&mut place.x, &mut place.y, &mut place.lift].into_iter().try_for_each(len)?;
                place.turn.iter_mut().try_for_each(deg)?;
            }
            What::Draw { sketch, .. } => {
                for r in &mut sketch.rules { let angle = matches!(r.rule, crate::sketch::Rule::Angle { .. }); if let Some(n) = r.rule.value_mut() { if angle { deg(n)? } else { len(n)? } } }
            }
            What::Pull { by, .. } => len(by)?,
            What::Resize { diameter, .. } => len(diameter)?,
            What::Shift { by, .. } => by.iter_mut().try_for_each(len)?,
            What::Move { by, turn, .. } => {
                by.iter_mut().try_for_each(len)?;
                turn.iter_mut().try_for_each(deg)?;
            }
            What::Flatten { height, .. } => len(height)?,
            What::Blend { size, other, .. } => [size, other].into_iter().try_for_each(len)?,
            What::Hollow { wall, .. } => len(wall)?,
            What::Thread { diameter, pitch, gap, length, .. } => [diameter, pitch, gap, length].into_iter().try_for_each(len)?,
            What::Scale { by, .. } => *by = self.get(by, formula::Kind::Plain)?.into(),
            What::Repeat { many, .. } => match many {
                Many::Row { count, step, turn, rows, apart } => { for n in [count, rows] { *n = self.get(n, formula::Kind::Plain)?.into() } len(step)?; len(apart)?; deg(turn)? }
                Many::Round { count, angle, around } => { *count = self.get(count, formula::Kind::Plain)?.into(); deg(angle)?; around.iter_mut().flatten().try_for_each(len)? }
                Many::Mirror { at, .. } => at.iter_mut().try_for_each(len)?,
            },
            What::Mirror { .. } | What::Open { .. } | What::Remove { .. } | What::Combine { .. } | What::Delete { .. } => {}
        }
        Ok(s)
    }
}

/// Three turns, one after the other about x, y and z.
pub(crate) fn turned(about: Vec3, d: Vec3) -> Transform {
    Transform::turned(about, Vec3::X, d.x).then(&Transform::turned(about, Vec3::Y, d.y)).then(&Transform::turned(about, Vec3::Z, d.z))
}

fn gone(what: &'static str) -> Text {
    Text::new(what)
}
const NO_BODY: &str = "The part it belongs to is gone.";
const NO_FACE: &str = "The face it belongs to is gone.";

fn changed(o: Outcome, nothing: &'static str, empty: &'static str) -> Result<Solid, Text> {
    match o.effect {
        Effect::Changed => Ok(o.solid),
        Effect::Nothing => Err(gone(nothing)),
        Effect::Empty => Err(gone(empty)),
    }
}

/// Why a step gave nothing: the job was stopped (then the whole computation ends), or a reason for the user.
enum Stop {
    Canceled,
    No(Text),
    /// too large; this much fits
    Fits(Text, f64),
}
impl From<Text> for Stop {
    fn from(t: Text) -> Self {
        Stop::No(t)
    }
}

fn engine<T>(r: solidkit::Result<T>, otherwise: &'static str) -> Result<T, Stop> {
    r.map_err(|e| if e.kind == ErrorKind::Canceled { Stop::Canceled } else { Stop::No(said(&e, otherwise)) })
}

/// A fault inside the geometry engine costs one step, never the tool.
fn survive<T, E>(otherwise: E, work: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).unwrap_or(Err(otherwise))
}

/// The words for a size that was too large, for one there is no room for at all, and for what the engine can't do.
fn fits(e: solidkit::Error, size: f64, most: &'static str, room: &'static str, not: &'static str) -> Stop {
    match (e.kind, e.place.number.filter(|n| *n > 0.0)) {
        (ErrorKind::Canceled, _) => Stop::Canceled,
        (ErrorKind::DoesNotFit, Some(n)) => Stop::Fits(Text::new(most).with_length(size).with_length(n), n),
        (ErrorKind::DoesNotFit, None) => Stop::No(Text::new(room)),
        _ => Stop::No(said(&e, not)),
    }
}

fn edge_line(s: &Solid, e: &solidkit::Edge) -> Vec<[f32; 3]> {
    let mut p: Vec<[f32; 3]> = e.corners.iter().map(|c| { let p = s.positions()[*c as usize]; [p.x as f32, p.y as f32, p.z as f32] }).collect();
    if e.closed && let Some(f) = p.first().copied() { p.push(f) }
    p.windows(2).flatten().copied().collect()
}
/// The edges of the place an error is about.
fn place_lines(s: &Solid, p: &solidkit::Place) -> Option<Vec<[f32; 3]>> {
    let mut all: Vec<EdgeId> = p.edges.clone();
    for f in &p.faces {
        all.extend(s.faces().get(*f as usize).into_iter().flat_map(|f| f.loops.iter().flatten().map(|e| e.0)));
    }
    all.sort_unstable();
    all.dedup();
    let lines: Vec<[f32; 3]> = all.iter().filter_map(|e| s.edges().get(*e as usize)).flat_map(|e| edge_line(s, e)).take(20_000).collect();
    (!lines.is_empty()).then_some(lines)
}
/// Where the arrow of a rounding is: on its first edge, away from the part.
fn edge_extra(s: &Solid, edges: &[EdgeId], chain: &[EdgeId]) -> Extra {
    let lines = chain.iter().filter_map(|e| s.edges().get(*e as usize)).flat_map(|e| edge_line(s, e)).take(20_000).collect();
    let Some(e) = edges.first().and_then(|e| s.edges().get(*e as usize)) else { return Extra { lines, ..Extra::default() } };
    let at = match e.curve { Curve3::Line { .. } => e.center, _ => s.positions()[e.corners[e.corners.len() / 2] as usize] };
    let out = e.faces.iter().filter_map(|f| { let f = &s.faces()[*f as usize]; f.surface.normal_at(at).map(|n| if f.hollow { n * -1.0 } else { n }) }).fold(Vec3::ZERO, |a, n| a + n).unit();
    Extra { at, out: if out.is_finite() && out.length() > 0.5 { out } else { Vec3::Z }, lines }
}

fn hash(parts: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    parts.hash(&mut h);
    h.finish()
}

impl Computer {
    /// (for tests) with blocks of another length; 1: every step by itself
    pub fn with_block(block: usize) -> Computer {
        Computer { block: Some(block), ..Computer::default() }
    }
    /// None when the job was canceled.
    pub fn compute(&mut self, design: &Design, store: &Store, job: &Job) -> Option<State> {
        self.compute_for(design, store, job, false)
    }
    /// The same while a finger drags (`live`): steps that follow each other are done in one go where their order makes no difference, which is many times
    /// faster for parts with many of them. Such results are only looked at and never kept: what is kept and saved always comes from
    /// one step after the other, however the design was made.
    ///
    /// All of it is done by one of the threads that share the work. Asked from outside, each of the many small steps would have to wake one of them and
    /// put this one to sleep: that took longer than the steps.
    pub fn compute_for(&mut self, design: &Design, store: &Store, job: &Job, live: bool) -> Option<State> {
        rayon::scope(|_| self.compute_inside(design, store, job, if live { For::Dragging } else { For::Good }))
    }
    /// The same part sooner, to be looked at until the good result is there: everything in one go that can be. None when that would not be sooner.
    pub fn first_look(&mut self, design: &Design, store: &Store, job: &Job) -> Option<State> {
        rayon::scope(|_| self.compute_inside(design, store, job, For::FirstLook))
    }
    fn compute_inside(&mut self, design: &Design, store: &Store, job: &Job, what: For) -> Option<State> {
        self.clock += 1;
        self.live = what == For::Dragging;
        let names = design.values();
        let values = Values { names: &names, unit: design.unit() };
        let all: Vec<&Arc<Step>> = design.steps.iter().filter(|s| !s.off).take(MOST_STEPS).collect();
        let block = self.block.unwrap_or(BLOCK).max(1);
        // Each step gets a key of all that comes before it and itself: the same key, the same result.
        let mut steps = Vec::with_capacity(all.len());
        // (what was made without letters is another thing)
        let mut key = u64::from(store.font.is_some());
        for (n, step) in all.iter().enumerate() {
            let fixed = values.fixed(step);
            key = match &fixed {
                Ok(s) => hash((key, serde_json::to_string(s).unwrap_or_default())),
                Err(t) => hash((key, step.id, t.to_string())),
            };
            if let What::Open { model, .. } = &step.what {
                key = hash((key, store.models.get(model).map(|m| m.print)));
            }
            // as long as a block is not full its steps are done one by one, and those results are no part of the full one
            let end = |length: usize| Some((n / length + 1) * length).filter(|e| *e <= all.len());
            let full = if block > 2 { end(LARGE_BLOCK * block).or(end(block)) } else { None };
            if full.is_some() { key = hash((key, full == end(LARGE_BLOCK * block), "block")) }
            steps.push(Planned { step, fixed, key, full: full.unwrap_or(0) });
        }
        // the last result that is known
        let (mut at, mut w) = (0, Walk::default());
        for (n, s) in steps.iter().enumerate() {
            if let Some(k) = self.states.get_mut(&s.key) {
                k.used = self.clock;
                (at, w.state, w.apart) = (n + 1, k.state.clone(), k.apart);
            }
        }
        if what == For::FirstLook && steps.len() - at < FEW && at < steps.len() { return None }
        if what == For::Dragging {
            // One step is pulled again and again: what comes before it is done once.
            let same = steps.iter().zip(&self.pulled).take_while(|(s, k)| s.key == **k).count();
            self.pulled = steps.iter().map(|s| s.key).collect();
            if same > at && same < steps.len() {
                match &self.before {
                    Some((k, state)) if *k == steps[same - 1].key => (w.state, w.loose) = (state.clone(), true),
                    _ => {
                        self.walk(&mut w, &steps, at..same, &values, store, job, what)?;
                        self.before = Some((steps[same - 1].key, w.state.clone()));
                    }
                }
                (at, w.apart) = (same, 0);
            }
        }
        self.walk(&mut w, &steps, at..steps.len(), &values, store, job, what)?;
        self.tidy();
        Some(w.state)
    }

    /// Goes on from the state before the first of these steps to the one after the last. None: canceled, or not worth it for a first look.
    #[allow(clippy::too_many_arguments)]
    fn walk(&mut self, w: &mut Walk, steps: &[Planned<'_>], range: std::ops::Range<usize>, values: &Values<'_>, store: &Store, job: &Job, what: For) -> Option<()> {
        let (good, first) = (what == For::Good, what == For::FirstLook);
        let mut n = range.start;
        while n < range.end {
            let Planned { step, fixed, key, full } = &steps[n];
            if n >= w.apart && (!good || *full > 0) {
                let end = if good { *full } else { range.end };
                let (run, quick) = (steps[n..end].iter().map(|s| s.step).collect::<Vec<_>>(), job.quickly());
                match survive(run.len(), || self.together(&w.state, &run, values, store, if good { job } else { &quick }, !good)) {
                    Ok((next, count)) => {
                        w.state = next;
                        w.loose |= !good;
                        n += count;
                        if good { self.states.insert(steps[n - 1].key, Kept { used: self.clock, state: w.state.clone(), apart: w.apart }); }
                        continue;
                    }
                    // broken off on the way: that does not mean that it can't be done
                    Err(_) if job.is_canceled() => return None,
                    Err(count) if first && count >= FEW => return None,
                    Err(count) => w.apart = n + count.max(1),
                }
            }
            w.one_by_one += usize::from(w.loose);
            if first && (w.one_by_one > FEW || job.is_canceled()) { return None }
            // (what rests on something that was made in one go is only looked at)
            let job = &if w.loose { job.quickly() } else { job.clone() };
            let mut next = w.state.clone();
            self.now.store(step.id, std::sync::atomic::Ordering::Relaxed);
            match fixed.clone().map_err(Stop::No).and_then(|s| survive(Stop::No(gone("This does not work with this part.")), || self.apply(&mut next, &s, values, store, job))) {
                Ok(()) => w.state = next,
                Err(Stop::Canceled) => return None,
                Err(stop) => {
                    let (text, most) = match stop { Stop::Fits(t, n) => (t, Some(n)), Stop::No(t) => (t, None), Stop::Canceled => return None };
                    // what it was about can still be shown
                    w.state.extras = next.extras;
                    w.state.of = next.of;
                    w.state.notes.push(Note { step: step.id, text, left_out: true, most });
                }
            }
            // the finger pulled further than there is room: what fits is shown, and not kept under the wrong number
            w.loose |= std::mem::take(&mut self.shortened);
            // whatever a canceled step left behind is no result
            if job.is_canceled() { return None }
            // (in a full block only the way of the kept result counts: who only looks goes together over other steps)
            if !w.loose && (good || *full == 0) {
                self.states.insert(*key, Kept { used: self.clock, state: w.state.clone(), apart: if good { w.apart } else { 0 } });
            }
            n += 1;
        }
        Some(())
    }

    /// `shown`: it is only looked at, so shapes may touch each other, though a face that they share can then have the name of the other one.
    /// Does the steps at the beginning of `steps` in one go, as long as their order makes no difference: all that is added, then all that is cut away, then the
    /// round edges and bevels. Gives the state after them and how many they were. An error, with the number of steps that have to be done one by one, when
    /// they are only a few or when anything about them is not plain: only step by step there is a word for everything.
    fn together(&mut self, state: &State, steps: &[&Arc<Step>], values: &Values<'_>, store: &Store, job: &Job, shown: bool) -> Result<(State, usize), usize> {
        struct Tool { step: usize, solid: Solid, cuts: bool, around: Box3 }
        // (a rounding that is being pulled has to know how large it can get)
        let What::Shape { how: How::Cuts | How::Adds, body, .. } = steps[0].what else { return Err(1) };
        let part = &state.body(body).ok_or(1usize)?.solid;
        let near = 8.0 * part.tolerance();
        let mut next = state.clone();
        let (mut tools, mut blends): (Vec<Tool>, Vec<usize>) = (Vec::new(), Vec::new());
        let mut reach = part.bounds();
        let mut run = 0;
        for (n, s) in steps.iter().enumerate() {
            match &s.what {
                What::Shape { how: how @ (How::Cuts | How::Adds), body: b, place, .. } if *b == body && place.on.is_none_or(|r| r.find(part).is_some()) => {
                    // placed as if it were the only one: they don't move each other
                    let mut alone = State { bodies: vec![Body { id: body, solid: part.clone() }], drawings: state.drawings.clone(), ..State::default() };
                    let Ok(fixed) = values.fixed(s) else { break };
                    self.reach = Some(reach);
                    let placed = self.place_shape(&mut alone, &fixed, values, store, job);
                    self.reach = None;
                    let (Ok(_), Some((frame, solid))) = (placed, alone.shapes.remove(&s.id)) else { break };
                    let (cuts, around) = (*how == How::Cuts, solid.bounds().grown(near));
                    // what is added where something was cut away before stays
                    if !cuts && tools.iter().any(|t| t.cuts && t.around.touches(&around)) { break }
                    // a face that two of them share belongs to one or the other, and who it is depends on their order
                    // (the one with more triangles of two solids decides, and that shall be the part)
                    if !shown && (tools.iter().any(|t| t.around.touches(&around)) || solid.triangles().len() >= part.triangles().len()) { break }
                    if !cuts { reach = reach.union(solid.bounds()) }
                    next.shapes.insert(s.id, (frame, solid.clone()));
                    next.planes.extend(alone.planes.remove(&s.id).map(|p| (s.id, p)));
                    next.of.insert(s.id, body);
                    next.made.insert(s.id, Arc::new(fixed));
                    tools.push(Tool { step: n, solid, cuts, around });
                }
                What::Blend { body: b, .. } if *b == body => blends.push(n),
                _ => break,
            }
            run = n + 1;
        }
        if run < 3 || tools.is_empty() {
            return Err(run);
        }
        let of = |cuts: bool| tools.iter().filter(|t| t.cuts == cuts).map(|t| t.solid.clone()).collect::<Vec<_>>();
        let changed = |o: solidkit::Result<Outcome>| o.ok().filter(|o| o.effect == Effect::Changed).map(|o| o.solid).ok_or(run);
        let (adds, cutters) = (of(false), of(true));
        let mut done = part.clone();
        if !adds.is_empty() { done = changed(combine::join_all(&adds, job).and_then(|all| combine::join(&done, &all.solid, &job.first_leads())))? }
        let before = done.clone();
        if !cutters.is_empty() { done = changed(combine::join_all(&cutters, job).and_then(|all| combine::cut(&done, &all.solid, &job.first_leads())))? }
        // one without a trace was swallowed by a larger one, or it missed; that needs a word, which only the way step by step finds
        let traces: std::collections::HashSet<u32> = done.faces().iter().map(|f| f.name.step).collect();
        let missed = |t: &Tool| !t.cuts || tools.iter().any(|o| o.cuts && o.step < t.step && o.around.touches(&t.around)) || combine::common(&before, &t.solid, job).map_or(true, |o| o.effect == Effect::Empty);
        if tools.iter().any(|t| !traces.contains(&steps[t.step].id) && missed(t)) {
            return Err(run);
        }
        // Edges that are apart don't know of each other: those of one kind are done together, whatever lies between them in the list.
        struct Group { how: Blend, inner: Option<bool>, edges: Vec<Vec<EdgeRef>>, places: Vec<(u32, Box3)> }
        let mut open: Vec<Group> = Vec::new();
        let flush = |open: &mut Vec<Group>, done: &mut Solid| -> Result<(), usize> {
            for g in open.drain(..) {
                let ids: Vec<EdgeId> = g.edges.iter().flatten().filter_map(|e| e.find(done)).collect();
                if ids.len() < g.edges.iter().map(Vec::len).sum() { return Err(run) }
                *done = edit::blend_apart(done, &ids, &g.how, Detail::NORMAL, &g.places, job).map_err(|_| run)?;
            }
            Ok(())
        };
        for &n in &blends {
            let Ok(Step { what: What::Blend { edges, bevel, size, other, .. }, id, .. }) = values.fixed(steps[n]) else { return Err(run) };
            let (size, other) = (values.length(&size).map_err(|_| run)?, values.length(&other).map_err(|_| run)?);
            if other > 0.0 && (other - size).abs() >= 1e-9 { return Err(run) }
            let how = if bevel { Blend::Bevel { distance: size } } else { Blend::Round { radius: size } };
            let find = |solid: &Solid| -> Result<(Vec<EdgeId>, Vec<EdgeId>, Box3), usize> {
                let ids: Vec<EdgeId> = edges.iter().filter_map(|e| e.find(solid)).collect();
                if ids.len() < edges.len() || ids.is_empty() { return Err(run) }
                let chain = edit::smooth_chain(solid, &ids);
                let around = chain.iter().flat_map(|e| &solid.edges()[*e as usize].corners).fold(Box3::EMPTY, |b, c| b.with(solid.positions()[*c as usize]));
                Ok((ids, chain, around.grown(size + near)))
            };
            let (mut ids, mut chain, mut around) = find(&done)?;
            // a later step would change this edge: what comes before that one can still be done in one go
            if let Some(t) = tools.iter().filter(|t| t.step > n && t.around.touches(&around)).map(|t| t.step).min() {
                return if t < 3 { Err(t) } else { self.together(state, &steps[..t], values, store, job, shown) };
            }
            if open.iter().flat_map(|g| &g.places).any(|p| p.1.touches(&around)) {
                flush(&mut open, &mut done)?;
                (ids, chain, around) = find(&done)?;
            }
            next.of.insert(id, body);
            next.extras.insert(id, Arc::new(edge_extra(&done, &ids, &chain)));
            let all = |inner: bool| chain.iter().all(|e| done.edges()[*e as usize].inner == inner);
            let inner = if all(false) { Some(false) } else if all(true) { Some(true) } else { None };
            match open.iter_mut().find(|g| g.how == how && g.inner == inner) {
                Some(g) => { g.edges.push(edges); g.places.push((id, around)) }
                None => open.push(Group { how, inner, edges: vec![edges], places: vec![(id, around)] }),
            }
        }
        flush(&mut open, &mut done)?;
        next.bodies.iter_mut().find(|b| b.id == body).ok_or(run)?.solid = done;
        Ok((next, run))
    }

    /// Lets go of what was not used for the longest time.
    fn tidy(&mut self) {
        fn keep<T>(map: &mut HashMap<u64, T>, used: impl Fn(&T) -> u64) {
            if map.len() > MOST_KEPT {
                let mut all: Vec<u64> = map.values().map(&used).collect();
                all.sort_unstable();
                let old = all[all.len() - MOST_KEPT / 2];
                map.retain(|_, v| used(v) >= old);
            }
        }
        keep(&mut self.states, |k| k.used);
        keep(&mut self.shapes, |k| k.0);
    }

    /// The plane something stands on, and whether its face is gone.
    fn plane_of(state: &State, on: Option<&FaceRef>, plane: Plane) -> (Plane, bool) {
        let found = on.map(|r| {
            state.bodies.iter().find_map(|b| {
                let f = &b.solid.faces()[r.find(&b.solid)? as usize];
                match f.surface {
                    Surface::Plane { normal, .. } => Some(Plane { at: p3(f.center), out: p3(normal) }),
                    _ => None,
                }
            })
        });
        match found {
            None => (plane, false),
            Some(p) => (p.unwrap_or(plane), p.is_none()),
        }
    }

    /// The solid of a shape that comes from a drawing, in the plane of the drawing, standing on it or sunk into it.
    fn from_drawing(d: &Drawing, drawn: &Drawn, shape: &Shape<'_>, cuts: bool, step: u32, job: &Job) -> Result<Solid, Stop> {
        shape.check()?;
        let which: Vec<usize> = if drawn.areas.is_empty() { area::filled(&d.areas) } else { area::find_all(&drawn.areas, &d.areas).into_iter().flatten().collect() };
        let mut areas: Vec<&Area> = Vec::new();
        for k in which { if !areas.iter().any(|a| std::ptr::eq(*a, &d.areas[k])) { areas.push(&d.areas[k]) } }
        if areas.is_empty() {
            return Err(gone(if d.areas.is_empty() { "Nothing in the drawing is closed yet." } else { "The outline it was made from is gone." }).into());
        }
        let region = area::together(&areas);
        const NOT: &str = "This outline can't become a solid.";
        if shape.kind == Kind::Raised {
            let h = shape.get("height");
            let s = engine(make::extrude(&region, &make::Extrude::straight(h), Detail::NORMAL, step, job), NOT)?;
            return if cuts { engine(s.moved(vec3(0.0, 0.0, -h)), NOT) } else { Ok(s) };
        }
        // turned: seen with the line upright and the outline to its right
        let Some(Line::Line { a, b }) = drawn.around.and_then(|l| d.sketch.shape(l)) else { return Err(gone("The line it turns around is gone.").into()) };
        let (a, b) = d.sketch.at(a).zip(d.sketch.at(b)).ok_or(gone("The line it turns around is gone."))?;
        let mut up = (b - a) * (1.0 / (b - a).length());
        if !up.x.is_finite() { return Err(gone("The line it turns around has no length.").into()) }
        let far = |up: solidkit::Vec2| {
            let right = vec2(up.y, -up.x);
            areas.iter().flat_map(|q| q.places()).map(|p| (p - a).dot(right)).fold((f64::MAX, f64::MIN), |m, v| (m.0.min(v), m.1.max(v)))
        };
        let (least, most) = far(up);
        if least < -1e-6 && most > 1e-6 { return Err(gone("The outline lies on both sides of the line it turns around. Take one half of it away.").into()) }
        if most <= 1e-6 { up = up * -1.0 }
        let right = vec2(up.y, -up.x);
        let to = |p: solidkit::Vec2| { let q = p - a; let x = q.dot(right); vec2(if x.abs() < 1e-6 { 0.0 } else { x }, q.dot(up)) };
        let mut turned = region;
        for p in &mut turned.paths { p.start = to(p.start); for s in &mut p.segments { s.to = to(s.to) } }
        let s = engine(make::revolve(&turned, shape.get("angle"), Detail::NORMAL, step, job), NOT)?;
        let (x, z) = (vec3(right.x, right.y, 0.0), vec3(up.x, up.y, 0.0));
        engine(s.transformed(&Transform::from_frame(&Frame { origin: vec3(a.x, a.y, 0.0), x, y: z.cross(x), z })), NOT)
    }

    /// Makes the shape of a step and puts it in its place. Gives the shape, the part it belongs to, and whether the face it
    /// stood on is gone.
    fn place_shape(&mut self, state: &mut State, step: &Step, values: &Values<'_>, store: &Store, job: &Job) -> Result<(Solid, Option<usize>, bool), Stop> {
        let What::Shape { kind, sizes, text, place, how, body, drawn } = &step.what else { return Err(gone(NO_BODY).into()) };
        let index = |state: &State, id: u32| state.bodies.iter().position(|b| b.id == id).ok_or(Stop::No(gone(NO_BODY)));
        let drawing = match drawn { Some(d) => Some(state.drawings.get(&d.draw).cloned().ok_or(gone("The drawing it was made from is gone."))?), None => None };
        let (plane, lost) = Self::plane_of(state, place.on.as_ref(), place.plane);
        let on = drawing.as_ref().map_or_else(|| plane.frame(), |d| d.frame);
        state.planes.insert(step.id, on);
        state.went.remove(&step.id);
        let (x, y, lift) = (values.length(&place.x)?, values.length(&place.y)?, values.length(&place.lift)?);
        if [x, y, lift].iter().any(|v| v.abs() > 10_000.0) {
            return Err(gone("This is too far away.").into());
        }
        let place_at = on.to_world(vec3(x, y, lift));
        let turn = vec3(values.get(&place.turn[0], formula::Kind::Angle)?, values.get(&place.turn[1], formula::Kind::Angle)?, values.get(&place.turn[2], formula::Kind::Angle)?);
        let to_world = turned(Vec3::ZERO, turn).then(&Transform::from_frame(&Frame { origin: place_at, ..on }));
        let cuts = *how == How::Cuts;
        let target = if *how == How::New { None } else { Some(index(state, *body)?) };
        // a hole without a depth comes out on the other side, wherever that is
        let through = target.map_or(100.0, |i| {
            let b = self.reach.unwrap_or_else(|| state.bodies[i].solid.bounds());
            let down = to_world.vector(Vec3::Z).unit();
            let far = |c: Vec3| (place_at - c).dot(down);
            let corner = vec3(if down.x > 0.0 { b.min.x } else { b.max.x }, if down.y > 0.0 { b.min.y } else { b.max.y }, if down.z > 0.0 { b.min.z } else { b.max.z });
            far(corner) + 1.0
        });
        let shape = Shape {
            kind: *kind,
            sizes: kind.sizes().iter().map(|s| Ok((s.key, match sizes.iter().find(|n| n.0 == s.key) { Some(n) => values.get(&n.1, match s.key { "angle" => formula::Kind::Angle, "teeth" => formula::Kind::Plain, _ => formula::Kind::Length })?, None => s.start }))).collect::<Result<_, Text>>()?,
            text,
        };
        let deep = if *kind == Kind::Hole { through } else { 0.0 };
        let from = drawing.as_ref().map(|d| (format!("{drawn:?}"), serde_json::to_string(&d.sketch).unwrap_or_default()));
        let key = hash((format!("{shape:?}"), cuts, deep.to_bits(), step.id, from));
        let plain = match self.shapes.get_mut(&key) {
            Some((used, s)) => { *used = self.clock; s.clone() }
            None => {
                let s = if let (Some(d), Some(drawn)) = (&drawing, drawn) { Self::from_drawing(d, drawn, &shape, cuts, step.id, job)? } else { shape.make(cuts || *kind == Kind::Hole, deep, Detail::NORMAL, step.id, store.font.as_ref(), job).map_err(|t| if job.is_canceled() { Stop::Canceled } else { Stop::No(t) })? };
                self.shapes.insert(key, (self.clock, s.clone()));
                s
            }
        };
        let tool = engine(plain.transformed(&to_world), "This shape can't be made.")?;
        state.shapes.insert(step.id, (Frame { origin: place_at, x: to_world.vector(Vec3::X), y: to_world.vector(Vec3::Y), z: to_world.vector(Vec3::Z) }, tool.clone()));
        Ok((tool, target, lost))
    }

    fn apply(&mut self, state: &mut State, step: &Step, values: &Values<'_>, store: &Store, job: &Job) -> Result<(), Stop> {
        let index = |state: &State, id: u32| state.bodies.iter().position(|b| b.id == id).ok_or(Stop::No(gone(NO_BODY)));
        match &step.what {
            What::Shape { how, .. } => {
                let (tool, target, lost) = self.place_shape(state, step, values, store, job)?;
                let owner = target.map_or(step.id, |i| state.bodies[i].id);
                state.of.insert(step.id, owner);
                state.made.insert(step.id, Arc::new(step.clone()));
                if let What::Shape { drawn: Some(d), .. } = &step.what { state.of.entry(d.draw).or_insert(owner); }
                let cuts = *how == How::Cuts;
                match target {
                    None => {
                        let frame = state.shapes.get(&step.id).map_or(Frame::WORLD, |s| s.0);
                        state.moved.insert(step.id, Transform::from_frame(&frame));
                        state.bodies.push(Body { id: step.id, solid: tool });
                    }
                    Some(i) => {
                        let solid = &state.bodies[i].solid;
                        let done = if cuts { combine::cut(solid, &tool, job) } else { combine::join(solid, &tool, job) };
                        let done = engine(done, "These shapes can't be combined at this place.")?;
                        match done.effect {
                            Effect::Changed => state.bodies[i].solid = done.solid,
                            Effect::Empty => return Err(gone("This would remove the whole part.").into()),
                            // the shape stays where it is, ready to be moved; it just has nothing to do there
                            Effect::Nothing => state.notes.push(Note { step: step.id, text: gone(if cuts { "It doesn't touch the part, so nothing is cut." } else { "It lies inside the part and adds nothing." }), left_out: false, most: None }),
                        }
                    }
                }
                if lost {
                    state.notes.push(Note { step: step.id, text: gone("The face it stood on is gone. It stays where it was."), left_out: false, most: None });
                }
            }
            What::Draw { on, plane, sketch } => {
                let (plane, lost) = Self::plane_of(state, on.as_ref(), *plane);
                if let Some(b) = on.and_then(|r| state.bodies.iter().find(|b| r.find(&b.solid).is_some())).map(|b| b.id) { state.of.insert(step.id, b); }
                if !sketch.is_sound() { return Err(gone("This drawing is damaged.").into()) }
                let mut s = sketch.clone();
                // all formulas are numbers here
                let sizes: HashMap<u32, f64> = s.rules.iter().filter_map(|r| match r.rule.value()? { Num::Value(v) => Some((r.id, *v)), Num::Formula { .. } => None }).collect();
                let done = solve::solve(&mut s, &|id| sizes.get(&id).copied(), &[]);
                let (free, twice, settled, fits) = match done { Ok(d) => (d.free, d.twice, d.settled, true), Err(_) => (0, Vec::new(), Vec::new(), false) };
                let areas = area::areas(&s);
                state.drawings.insert(step.id, Arc::new(Drawing { frame: plane.frame(), sketch: s, areas, free, twice, settled }));
                if !fits { state.notes.push(Note { step: step.id, text: gone("The sizes in this drawing don't go together. It is shown as it was."), left_out: false, most: None }) }
                if lost { state.notes.push(Note { step: step.id, text: gone("The face it was drawn on is gone. It stays where it was."), left_out: false, most: None }) }
            }
            What::Open { model, .. } => {
                let solid = store.models.get(model).map(|m| m.solid.clone()).ok_or(gone("The opened model is missing."))?;
                state.bodies.push(Body { id: step.id, solid });
            }
            What::Pull { body, face, by } => {
                let i = index(state, *body)?;
                let solid = &state.bodies[i].solid;
                let f = face.find(solid).ok_or(gone(NO_FACE))?;
                let by = values.length(by)?;
                if by.abs() > solid.tolerance() {
                    state.bodies[i].solid = engine(edit::pull(solid, f, by, step.id, job), "This face can't be moved that far.")?;
                }
            }
            What::Blend { body, edges, bevel, size, other } => {
                let i = index(state, *body)?;
                let solid = state.bodies[i].solid.clone();
                let ids: Vec<EdgeId> = edges.iter().filter_map(|e| e.find(&solid)).collect();
                let chain = edit::smooth_chain(&solid, &ids);
                let mut extra = edge_extra(&solid, &ids, &chain);
                state.of.insert(step.id, *body);
                state.extras.insert(step.id, Arc::new(extra.clone()));
                if ids.is_empty() {
                    return Err(gone("The edges it belongs to are gone.").into());
                }
                if ids.len() < edges.len() {
                    state.notes.push(Note { step: step.id, text: gone("One of its edges is gone."), left_out: false, most: None });
                }
                let (size, other) = (values.length(size)?, values.length(other)?);
                let how = if !bevel {
                    Blend::Round { radius: size }
                } else if other <= 0.0 || (other - size).abs() < 1e-9 {
                    Blend::Bevel { distance: size }
                } else {
                    let all = |f: FaceId| ids.iter().all(|e| solid.edges()[*e as usize].faces.contains(&f));
                    let face = edges[0].faces.iter().filter_map(|f| f.find(&solid)).find(|f| all(*f)).ok_or(gone("Two different sizes need edges that all belong to one face."))?;
                    Blend::BevelUneven { face, distance: size, other }
                };
                let mut done = edit::blend(&solid, &ids, &how, Detail::NORMAL, step.id, job);
                if let Err(e) = &done && let (true, ErrorKind::DoesNotFit, Some(n)) = (self.live, e.kind, e.place.number.filter(|n| *n > 0.0)) {
                    let k = n / size;
                    let how = match how { Blend::Round { .. } => Blend::Round { radius: n }, Blend::Bevel { .. } => Blend::Bevel { distance: n }, Blend::BevelUneven { face, distance, other } => Blend::BevelUneven { face, distance: distance * k, other: other * k } };
                    done = edit::blend(&solid, &ids, &how, Detail::NORMAL, step.id, job);
                    self.shortened = true;
                }
                state.bodies[i].solid = done.map_err(|e| {
                    if e.kind == ErrorKind::NotPossible { extra.lines = place_lines(&solid, &e.place).unwrap_or(extra.lines); state.extras.insert(step.id, Arc::new(extra)); }
                    let words = if *bevel {
                        "This edge can't get a bevel. It works where flat faces meet, and around holes and pins."
                    } else {
                        "This edge can't be rounded. It works where flat faces meet, and around holes and pins."
                    };
                    fits(e, size, "%1% is too much here. %2% is the most.", "There is no room for it at this edge.", words)
                })?;
            }
            What::Hollow { body, open, wall } => {
                let i = index(state, *body)?;
                let solid = state.bodies[i].solid.clone();
                let ids: Vec<FaceId> = open.iter().filter_map(|f| f.find(&solid)).collect();
                state.of.insert(step.id, *body);
                if ids.len() < open.len() {
                    if ids.is_empty() {
                        return Err(gone("The faces that stay open are gone.").into());
                    }
                    state.notes.push(Note { step: step.id, text: gone("One of the open faces is gone."), left_out: false, most: None });
                }
                let wall = values.length(wall)?;
                state.whole.insert(step.id, solid.clone());
                let done = edit::hollow(&solid, &ids, wall, step.id, job).map_err(|e| {
                    if let Some(lines) = place_lines(&solid, &e.place) { state.extras.insert(step.id, Arc::new(Extra { lines, ..Extra::default() })); }
                    let words = "This part can't be hollowed out: the walls can't follow the place that is marked.";
                    fits(e, wall, "Walls of %1% leave no room inside. %2% is the most.", "Such walls leave no room inside.", words)
                })?;
                if (done.volume() - solid.volume()).abs() < 1e-6 * solid.volume() {
                    return Err(gone("The part is too thin: such walls leave nothing to take out.").into());
                }
                // the inside can't be seen when it is closed; its edges can
                let inside = |e: &solidkit::Edge| e.faces.iter().all(|f| done.faces()[*f as usize].name.step == step.id) && !e.smooth;
                let lines = done.edges().iter().filter(|e| inside(e)).flat_map(|e| edge_line(&done, e)).take(20_000).collect();
                state.extras.insert(step.id, Arc::new(Extra { lines, ..Extra::default() }));
                state.bodies[i].solid = done;
            }
            What::Thread { body, face, diameter, pitch, gap, length, lower } => {
                let i = index(state, *body)?;
                state.of.insert(step.id, *body);
                let solid = state.bodies[i].solid.clone();
                let f = face.find(&solid).ok_or(gone("The pin or hole it belongs to is gone."))?;
                let round = thread::round(&solid, f).ok_or(gone("Threads go onto round pins and into round holes."))?;
                let spec = thread::Spec { d: values.length(diameter)?, pitch: values.length(pitch)?, gap: values.length(gap)? };
                spec.check()?;
                let most = spec.most_gap();
                if spec.gap > most { return Err(Stop::Fits(Text::new("A gap of %1% leaves too little of a thread this fine. %2% is the most.").with_length(spec.gap).with_length((most * 100.0).floor() / 100.0), (most * 100.0).floor() / 100.0)) }
                let (done, made) = round.cut(&solid, f, &spec, values.length(length)?, *lower, step.id, job).map_err(|t| if job.is_canceled() { Stop::Canceled } else { Stop::No(t) })?;
                state.bodies[i].solid = done;
                state.threads.insert(step.id, made);
            }
            What::Resize { body, face, diameter } => {
                let i = index(state, *body)?;
                let solid = &state.bodies[i].solid;
                let f = face.find(solid).ok_or(gone(NO_FACE))?;
                let d = values.length(diameter)?;
                if !(d >= 0.1) {
                    return Err(gone("The diameter is too small.").into());
                }
                state.bodies[i].solid = engine(edit::resize_round(solid, f, d / 2.0, Detail::NORMAL, job), "This diameter does not fit here.")?;
            }
            What::Shift { body, face, by } => {
                let i = index(state, *body)?;
                let solid = &state.bodies[i].solid;
                let f = face.find(solid).ok_or(gone(NO_FACE))?;
                let faces = edit::feature(solid, f);
                state.bodies[i].solid = engine(edit::move_faces(solid, &faces, &Transform::moved(values.vector(by)?), job), "It can't be moved there.")?;
            }
            What::Remove { body, face } => {
                let i = index(state, *body)?;
                let solid = &state.bodies[i].solid;
                let f = face.find(solid).ok_or(gone(NO_FACE))?;
                let faces = edit::feature(solid, f);
                state.bodies[i].solid = engine(edit::remove(solid, &faces, job), "The faces around it can't close the gap.")?;
            }
            What::Move { body, by, turn } => {
                let i = index(state, *body)?;
                let solid = &state.bodies[i].solid;
                let turn = vec3(values.get(&turn[0], formula::Kind::Angle)?, values.get(&turn[1], formula::Kind::Angle)?, values.get(&turn[2], formula::Kind::Angle)?);
                let t = turned(solid.bounds().center(), turn).then(&Transform::moved(values.vector(by)?));
                state.bodies[i].solid = engine(solid.transformed(&t), "It can't be moved there.")?;
                state.go_along(*body, &t);
            }
            What::Combine { body, with, op } => {
                let (i, k) = (index(state, *body)?, index(state, *with)?);
                if i == k {
                    return Err(gone("Choose two different parts.").into());
                }
                let (a, b) = (&state.bodies[i].solid, &state.bodies[k].solid);
                let done = match op {
                    Op::Join => combine::join(a, b, job),
                    Op::Cut => combine::cut(a, b, job),
                    Op::Common => combine::common(a, b, job),
                };
                let done = engine(done, "These parts can't be combined at this place.")?;
                // joining a part that lies inside changes nothing in the shape, and still makes one part of two
                let solid = if *op == Op::Join { done.solid } else { changed(done, "The parts don't touch, so nothing changes.", if *op == Op::Cut { "This would remove the whole part." } else { "The parts don't overlap." })? };
                state.bodies[i].solid = solid;
                state.bodies.remove(k);
                for o in state.of.values_mut() { if o == with { *o = *body } }
            }
            What::Scale { body, by } => {
                let i = index(state, *body)?;
                let solid = &state.bodies[i].solid;
                let k = values.get(by, formula::Kind::Plain)?;
                let b = solid.bounds();
                let size = b.size().largest() * k;
                if !(k > 0.0 && size > 0.05 && size < 5000.0) {
                    return Err(gone("The part would get a size that makes no sense.").into());
                }
                let foot = vec3(b.center().x, b.center().y, b.min.z);
                let t = Transform::moved(foot * -1.0).then(&Transform::scaled(vec3(k, k, k))).then(&Transform::moved(foot));
                state.bodies[i].solid = engine(solid.transformed(&t), "It can't be scaled like this.")?;
                state.go_along(*body, &t);
            }
            What::Flatten { body, height } => {
                let i = index(state, *body)?;
                let done = engine(edit::flatten_bottom(&state.bodies[i].solid, values.length(height)?, step.id, job), "The bottom can't be cut there.")?;
                state.bodies[i].solid = changed(done, "There is nothing to cut at this height.", "This would remove the whole part.")?;
            }
            What::Repeat { of, many } => state.repeat(step, *of, many, job).map_err(|t| if job.is_canceled() { Stop::Canceled } else { Stop::No(t) })?,
            What::Mirror { body, face, keep } => state.mirror(step, *body, face, *keep, job).map_err(|t| if job.is_canceled() { Stop::Canceled } else { Stop::No(t) })?,
            What::Delete { body } => {
                let i = index(state, *body)?;
                state.bodies.remove(i);
            }
        }
        Ok(())
    }
}
