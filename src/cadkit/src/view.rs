//! What the 3D view draws: the parts with their edges, what is selected, and the outline of shapes that cut.

use crate::compare::Compared;
use crate::design::State;
use crate::session::Selection;
use solidkit::{Draw, FaceId, Job, Picture, Solid, Vec3};
use std::sync::Arc;

/// One part, ready for the graphics chip.
#[derive(Debug, Default)]
pub struct Layer {
    pub body: u32,
    pub picture: Arc<Picture>,
    /// few triangles with the same corners, for while the view is turned; none when all can be drawn
    pub light: Arc<Vec<[u32; 3]>>,
    /// triangles of what is selected, drawn over the part in another color
    pub marked: Vec<[u32; 3]>,
    /// pairs of points
    pub lines: Arc<Vec<[f32; 3]>>,
    /// tells whether corners, triangles or lines changed
    pub geometry: u64,
    pub tint: Tint,
    /// a color of its own, for things with several
    pub color: Option<[u8; 3]>,
    /// how bright each corner is with light behind it, 0 to 1; empty: it is seen in the light of the room
    pub glow: Vec<f32>,
}
/// The color of a layer: the part, or in a comparison what was added or taken away.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum Tint {
    #[default]
    Part = 0,
    Added = 1,
    Removed = 2,
}

#[derive(Debug, Default)]
pub struct Scene {
    pub layers: Vec<Layer>,
    /// edges of the selected shape when it cuts and so has no surface of its own; drawn dashed, pairs of points
    pub ghost: Vec<[f32; 3]>,
}

pub(crate) fn pairs(p: &Picture) -> Vec<[f32; 3]> {
    let mut out = Vec::new();
    for s in p.strips.iter().filter(|s| !s.smooth) {
        let line = &p.lines[s.first as usize..(s.first + s.count) as usize];
        out.extend(line.windows(2).flatten());
    }
    out
}

/// Cuts lines into dashes, going on evenly from piece to piece of a curve.
fn dashed(lines: &[[f32; 3]], dash: f32) -> Vec<[f32; 3]> {
    let mut out = Vec::new();
    let (mut at, mut last) = (0.0f32, None);
    for l in lines.as_chunks::<2>().0 {
        let [a, b] = *l;
        if last != Some(a) { at = 0.0 }
        last = Some(b);
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        let point = |s: f32| [a[0] + d[0] * s / len, a[1] + d[1] * s / len, a[2] + d[2] * s / len];
        let mut s = 0.0;
        while s < len && out.len() < 200_000 {
            let phase = at % (2.0 * dash);
            let on = phase < dash;
            let step = (if on { dash - phase } else { 2.0 * dash - phase }).max(dash * 1e-3).min(len - s);
            if on { out.extend([point(s), point(s + step)]) }
            s += step.max(len * 1e-6);
            at += step;
        }
    }
    out
}

fn picture(s: &Solid) -> Arc<Picture> {
    Arc::new(s.picture(&Draw { detail: None, crease: 30.0 }, &Job::new()).unwrap_or_default())
}

impl Scene {
    /// What is as it came, what was added, and what was taken away.
    pub fn compared(c: &Compared) -> Scene {
        let mut scene = Scene::default();
        for (solids, tint) in [(&c.kept, Tint::Part), (&c.added, Tint::Added), (&c.removed, Tint::Removed)] {
            for s in solids {
                let p = picture(s);
                let lines = Arc::new(pairs(&p));
                scene.layers.push(Layer { body: 0, light: Arc::new(crate::light::light(&p)), picture: p, marked: Vec::new(), lines, geometry: s.fingerprint().wrapping_add(tint as u64), tint, color: None, glow: Vec::new() });
            }
        }
        scene
    }
    /// Pictures of parts that did not change are taken from `old`.
    pub fn of(state: &State, selection: &Selection, old: &Scene) -> Scene {
        let mut scene = Scene::default();
        for b in &state.bodies {
            let id = b.solid.fingerprint();
            let (picture, lines, light) = match old.layers.iter().position(|l| l.geometry == id) {
                Some(i) => (old.layers[i].picture.clone(), old.layers[i].lines.clone(), old.layers[i].light.clone()),
                None => {
                    let p = picture(&b.solid);
                    let l = Arc::new(pairs(&p));
                    let few = Arc::new(crate::light::light(&p));
                    (p, l, few)
                }
            };
            let faces: Vec<FaceId> = match selection {
                Selection::None => Vec::new(),
                Selection::Shape(step) => (0..b.solid.faces().len() as u32).filter(|f| b.solid.faces()[*f as usize].name.step == *step).collect(),
                Selection::Face { body, face } if *body == b.id => face.find(&b.solid).into_iter().collect(),
                Selection::Feature { body, face } if *body == b.id => face.find(&b.solid).map(|f| solidkit::edit::feature(&b.solid, f)).unwrap_or_default(),
                Selection::Body(body) if *body == b.id => (0..b.solid.faces().len() as u32).collect(),
                _ => Vec::new(),
            };
            let marked = if faces.is_empty() { Vec::new() } else { picture.triangles.iter().zip(&picture.face_of_triangle).filter(|(_, f)| faces.contains(f)).map(|(t, _)| *t).collect() };
            scene.layers.push(Layer { body: b.id, picture, light, marked, lines, geometry: id, tint: Tint::Part, color: None, glow: Vec::new() });
        }
        // edges that are picked and could not be changed, or the inside of a hollow
        if let Selection::Shape(step) = selection && let Some(x) = state.extra(*step) && (state.note(*step).is_some_and(|n| n.left_out) || x.out == Vec3::ZERO) {
            let size = state.bodies.iter().map(|b| b.solid.bounds().size().largest()).fold(1.0, f64::max);
            scene.ghost = dashed(&x.lines, (size / 60.0).clamp(0.2, 3.0) as f32);
        }
        if let Selection::Shape(step) = selection && let Some((_, tool)) = state.shape(*step) && state.body(*step).is_none() {
            let edges = pairs(&picture(&tool));
            // the edges of a whole line of letters would hide the letters
            if tool.faces().len() < 13 { scene.ghost = dashed(&edges, (tool.bounds().size().largest() / 24.0).clamp(0.2, 4.0) as f32) }
        }
        scene
    }
}
