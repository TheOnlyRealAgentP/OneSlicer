//! The same once more: a shape in a row, in a grid, around a middle or mirrored, and a whole part mirrored at one of its faces.
//! The copies are made from the first one each time, with the thread that was cut into it, so they follow whatever changes there.

use crate::design::{Body, FaceRef, How, Num, State, Step, What};
use crate::shapes::said;
use crate::text::Text;
use serde::{Deserialize, Serialize};
use solidkit::combine::{self, Effect};
use solidkit::make::Detail;
use solidkit::{ErrorKind, Frame, Job, Patch, Result, Solid, Surface, Transform, Vec3, edit, open, vec2, vec3};

/// Where the others stand, seen in the plane of the first one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Many {
    /// `turn`: which way the row goes, in degrees from the right. With more than one of `rows` it is a grid.
    Row { count: Num, step: Num, turn: Num, rows: Num, apart: Num },
    /// Around the middle of the face it stands on, or around a place of its own. 360 degrees: evenly all around.
    Round { count: Num, angle: Num, #[serde(default, skip_serializing_if = "Option::is_none")] around: Option<[Num; 2]> },
    /// Once more on the other side of the middle of the face, or of a line at this place: left and right, or `across` front and back.
    Mirror { across: bool, #[serde(default, skip_serializing_if = "Option::is_none")] at: Option<Num> },
}
/// What becomes of a part that is mirrored.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Keep {
    /// both halves are one part
    Both,
    /// the mirrored one is a part of its own
    Apart,
    /// only the mirrored one stays
    Only,
}

/// More than this is a mistake in typing.
pub const MOST: usize = 500;

/// Everything as plain numbers, the way `Values::fixed` leaves it.
fn n(v: &Num) -> f64 {
    match v { Num::Value(v) => *v, Num::Formula { .. } => f64::NAN }
}
fn times(v: &Num) -> std::result::Result<usize, Text> {
    let v = n(v);
    if (1.0 - 1e-6..=200.0 + 1e-6).contains(&v) { Ok(v.round() as usize) } else { Err(Text::new("Between 1 and 200 of them are possible.")) }
}

impl Many {
    /// How to get from the first one to each of the others, in the coordinates of the plane. `middle`: that of the face.
    pub fn places(&self, first: (f64, f64), middle: Option<(f64, f64)>) -> std::result::Result<Vec<Transform>, Text> {
        let by = |x: f64, y: f64| Transform::moved(vec3(x, y, 0.0));
        let out: Vec<Transform> = match self {
            Many::Row { count, step, turn, rows, apart } => {
                let (count, rows, step, apart, a) = (times(count)?, times(rows)?, n(step), n(apart), n(turn).to_radians());
                if count * rows > MOST { return Err(Text::new("These would be more than %1%.").with(MOST)) }
                if count > 1 && step.abs() < 0.01 || rows > 1 && apart.abs() < 0.01 { return Err(Text::new("They need some distance from each other.")) }
                let (u, v) = (vec2(a.cos(), a.sin()), vec2(-a.sin(), a.cos()));
                (0..rows).flat_map(|j| (0..count).map(move |i| (i, j))).skip(1).map(|(i, j)| { let p = u * (i as f64 * step) + v * (j as f64 * apart); by(p.x, p.y) }).collect()
            }
            Many::Round { count, angle, around } => {
                let (count, angle) = (times(count)?, n(angle));
                let c = around.as_ref().map(|a| (n(&a[0]), n(&a[1]))).or(middle).unwrap_or((0.0, 0.0));
                if (c.0 - first.0).hypot(c.1 - first.1) < 0.05 { return Err(Text::new("It stands in the middle already. Move it away from there, or give another middle.")) }
                if !(1.0..=360.0).contains(&angle.abs()) { return Err(Text::new("The angle has to be between 1 and 360 degrees.")) }
                let each = if angle.abs() > 359.99 { angle / count as f64 } else { angle / (count.max(2) - 1) as f64 };
                (1..count).map(|k| Transform::turned(vec3(c.0, c.1, 0.0), Vec3::Z, each * k as f64)).collect()
            }
            Many::Mirror { across, at } => {
                let m = middle.unwrap_or((0.0, 0.0));
                let at = at.as_ref().map_or(if *across { m.1 } else { m.0 }, n);
                let normal = if *across { Vec3::Y } else { Vec3::X };
                vec![Transform::mirrored(normal * at, normal)]
            }
        };
        if out.iter().any(|t| !t.is_finite() || t.shift.length() > 20_000.0) { return Err(Text::new("This is too far away.")) }
        Ok(out)
    }
}

/// The same solid with its faces named after another step.
fn renamed(s: &Solid, step: u32, job: &Job) -> Result<Solid> {
    let one = s.patches().iter().all(|p| p.origin.step == s.patches()[0].origin.step);
    let role = |p: &Patch| if one { p.origin.role } else { p.origin.step.wrapping_mul(0x9e37_79b1).wrapping_add(p.origin.role) | 0x100 };
    let patches: Vec<Patch> = s.patches().iter().map(|p| Patch::new(step, role(p), p.surface.clone())).collect();
    open::with_surfaces(s.positions(), s.triangles(), s.patch_of_triangle(), &patches, job)
}

fn gone() -> Text {
    Text::new("What it repeats is gone.")
}
const NOT: &str = "They can't be combined with the part at these places.";

impl State {
    /// The middle of the flat face a shape stands on, in the coordinates of its plane.
    pub fn middle_of(&self, on: Option<FaceRef>, plane: &Frame) -> Option<(f64, f64)> {
        let (s, f) = self.bodies.iter().find_map(|b| Some((&b.solid, on?.find(&b.solid)?)))?;
        let (mut l, mut h) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
        for (e, _) in s.faces()[f as usize].loops.iter().flatten() {
            for c in &s.edges()[*e as usize].corners { let p = plane.to_local(s.positions()[*c as usize]); l = (l.0.min(p.x), l.1.min(p.y)); h = (h.0.max(p.x), h.1.max(p.y)) }
        }
        (l.0 < h.0).then_some(((l.0 + h.0) / 2.0, (l.1 + h.1) / 2.0))
    }

    /// Makes the copies of `of`, which is a shape or copies themselves.
    pub(crate) fn repeat(&mut self, step: &Step, of: u32, many: &Many, job: &Job) -> std::result::Result<(), Text> {
        let (root, inner) = self.sets.get(&of).cloned().unwrap_or((of, vec![Transform::IDENTITY]));
        let first = self.made.get(&root).cloned().ok_or_else(gone)?;
        let What::Shape { how, place, .. } = &first.what else { return Err(gone()) };
        let plane = self.plane(root).ok_or_else(gone)?;
        let (frame, tool) = self.shape(root).ok_or_else(gone)?;
        let at = plane.to_local(frame.origin);
        // (a copy of copies goes from the first one, too)
        let outer = many.places((at.x, at.y), self.middle_of(place.on, &plane))?;
        let new: Vec<Transform> = outer.iter().flat_map(|t| inner.iter().map(move |s| s.then(t))).collect();
        if new.len() + inner.len() > MOST { return Err(Text::new("These would be more than %1%.").with(MOST)) }
        self.sets.insert(step.id, (root, inner.iter().chain(&new).copied().collect()));
        let owner = self.of.get(&root).copied().ok_or_else(gone)?;
        self.of.insert(step.id, if *how == How::New { step.id } else { owner });
        if new.is_empty() { return Ok(()) }
        let err = |e: solidkit::Error| said(&e, NOT);
        // the thread that was cut into the first one is cut into all of them
        let threads: Vec<_> = self.threads.iter().filter(|t| t.1.on == root).map(|(k, m)| (*k, m.clone())).collect();
        let mut tool = renamed(&tool, step.id, job).map_err(err)?;
        let mut cutters = Vec::new();
        for (id, m) in &threads {
            if let Some((was, is)) = m.resized {
                let f = tool.faces().iter().position(|f| matches!(f.surface, Surface::Cylinder { radius, .. } if (radius - was).abs() < 1e-6)).ok_or_else(|| Text::new(NOT))?;
                tool = edit::resize_round(&tool, f as u32, is, Detail::NORMAL, job).map_err(err)?;
            }
            let c = renamed(&m.tool, step.id, job).map_err(err)?;
            cutters.push(match self.went.get(id) { Some(t) => c.transformed(t).map_err(err)?, None => c });
        }
        let to = Transform::from_frame(&plane);
        let from = to.inverse().ok_or_else(gone)?;
        let world: Vec<Transform> = new.iter().map(|t| from.then(t).then(&to)).collect();
        let copies = |s: &Solid| world.iter().map(|t| s.transformed(t)).collect::<Result<Vec<Solid>>>();
        let shapes = copies(&tool).map_err(err)?;
        let f = &world[0];
        self.shapes.insert(step.id, (Frame { origin: f.point(frame.origin), x: f.vector(frame.x), y: f.vector(frame.y), z: f.vector(frame.z) }, shapes[0].clone()));
        self.planes.insert(step.id, plane);
        self.went.remove(&step.id);
        if *how == How::New {
            let mut pieces = shapes;
            for c in &cutters { for (p, k) in pieces.iter_mut().zip(copies(c).map_err(err)?) { *p = combine::cut(p, &k, job).map_err(err)?.solid } }
            let solid = combine::join_all(&pieces, job).map_err(err)?.solid;
            self.moved.insert(step.id, Transform::IDENTITY);
            self.bodies.push(Body { id: step.id, solid });
            return Ok(());
        }
        let i = self.bodies.iter().position(|b| b.id == owner).ok_or_else(gone)?;
        let part = self.bodies[i].solid.clone();
        // the ones that meet nothing are counted: a typing error is easier to see then
        let lost = if shapes.len() <= 60 { shapes.iter().filter(|s| combine::common(&part, s, job).is_ok_and(|o| o.effect == Effect::Empty)
            // (standing on it is enough for something that is added)
            && (*how == How::Cuts || part.distance_to(s).is_none_or(|g| g.distance > 1e-6))).count() } else { 0 };
        if job.is_canceled() { return Err(Text::new("Canceled.")) }
        let done = if *how == How::Cuts {
            let mut all = shapes;
            for c in &cutters { all.extend(copies(c).map_err(err)?) }
            combine::cut_all(&part, &all, job).map_err(err)?
        } else {
            let mut all = vec![part];
            let mut pieces = shapes;
            for c in &cutters { for (p, k) in pieces.iter_mut().zip(copies(c).map_err(err)?) { *p = combine::cut(p, &k, job).map_err(err)?.solid } }
            all.extend(pieces);
            combine::join_all(&all, job).map_err(err)?
        };
        if done.solid.is_empty() { return Err(Text::new("This would remove the whole part.")) }
        self.bodies[i].solid = done.solid;
        if lost > 0 {
            let text = match (*how == How::Cuts, lost) {
                (true, 1) => Text::new("One of them doesn't touch the part."),
                (true, _) => Text::new("%1% of them don't touch the part.").with(lost),
                (false, 1) => Text::new("One of them stands beside the part."),
                (false, _) => Text::new("%1% of them stand beside the part.").with(lost),
            };
            self.notes.push(crate::design::Note { step: step.id, text, left_out: false, most: None });
        }
        Ok(())
    }

    /// The part mirrored at one of its flat faces.
    pub(crate) fn mirror(&mut self, step: &Step, body: u32, face: &FaceRef, keep: Keep, job: &Job) -> std::result::Result<(), Text> {
        let i = self.bodies.iter().position(|b| b.id == body).ok_or_else(|| Text::new("The part it belongs to is gone."))?;
        let s = self.bodies[i].solid.clone();
        let f = face.find(&s).ok_or_else(|| Text::new("The face it was mirrored at is gone."))?;
        let Surface::Plane { origin, normal } = s.faces()[f as usize].surface else { return Err(Text::new("A part is mirrored at a flat face. Touch one.")) };
        let t = Transform::mirrored(origin, normal);
        let err = |e: solidkit::Error| if e.kind == ErrorKind::Canceled { Text::new("Canceled.") } else { said(&e, "This part can't be mirrored here.") };
        self.of.insert(step.id, body);
        let other = renamed(&s, step.id, job).and_then(|o| o.transformed(&t)).map_err(err)?;
        match keep {
            Keep::Both => self.bodies[i].solid = combine::join(&s, &other, job).map_err(err)?.solid,
            Keep::Apart => {
                self.of.insert(step.id, step.id);
                self.moved.insert(step.id, Transform::IDENTITY);
                self.bodies.push(Body { id: step.id, solid: other });
            }
            Keep::Only => { self.bodies[i].solid = other; self.go_along(body, &t) }
        }
        Ok(())
    }
}
