//! Rounding, bevel and hollowing in the hands of the user: which edges and faces are meant, pulling, typing, and what is
//! offered when a size is too large.

use super::*;

/// What the next touch does to an edge or a face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Dress {
    Round,
    Bevel,
    Hollow,
    Thread,
    Repeat,
    Mirror,
}
impl Dress {
    pub fn named(name: &str) -> Option<Dress> {
        Some(match name { "round" => Dress::Round, "bevel" => Dress::Bevel, "hollow" => Dress::Hollow, "thread" => Dress::Thread, "repeat" => Dress::Repeat, "mirror" => Dress::Mirror, _ => return None })
    }
    pub fn name(self) -> &'static str {
        match self { Dress::Round => "round", Dress::Bevel => "bevel", Dress::Hollow => "hollow", Dress::Thread => "thread", Dress::Repeat => "repeat", Dress::Mirror => "mirror" }
    }
    pub fn hint(self) -> Text {
        Text::new(match self {
            Dress::Round | Dress::Bevel => "Touch an edge, or a face for all the edges around it.",
            Dress::Hollow => "Touch a face that stays open.",
            Dress::Thread => "Touch a round pin or a hole.",
            Dress::Repeat => "Touch the hole or shape you want more of.",
            Dress::Mirror => "Touch the flat face the part is mirrored at, or a hole or shape on it.",
        })
    }
}

/// Something the user can do about what is said.
#[derive(Clone, Debug, Serialize)]
pub struct Offer {
    pub text: Option<Text>,
    pub label: Text,
    /// for `act`
    pub act: &'static str,
}

/// The first size of a rounding, and of a wall.
const FIRST: f64 = 2.0;
/// Smaller than this it is not worth an offer.
const LEAST: f64 = 0.05;

impl Inner {
    /// The selected step if it is one of these.
    pub(super) fn dressed(&self) -> Option<(u32, &What)> {
        let Selection::Shape(id) = self.selection else { return None };
        let w = &self.design.step(id)?.what;
        matches!(w, What::Blend { .. } | What::Hollow { .. } | What::Thread { .. } | What::Repeat { .. } | What::Mirror { .. }).then_some((id, w))
    }

    /// The edge under the finger that can be changed: not one hidden behind a face, and none that is smooth already.
    fn edge_at(&self, t: &Touch, reach: f64) -> Option<(u32, EdgeId)> {
        let direct = self.hit(t);
        let ray = Ray { spread: t.ray().spread * reach, ..t.ray() };
        self.state.bodies.iter().filter_map(|b| {
            let near = self.look(&b.solid, ray).edge?;
            let e = &b.solid.edges()[near.what as usize];
            let hidden = direct.is_some_and(|(body, face, _, far)| far < near.distance - 2.0 * REACH * t.mm && !(body == b.id && e.faces.contains(&face)));
            (!e.smooth && !hidden).then_some((b.id, near.what as EdgeId, near.distance))
        }).min_by(|a, b| a.2.total_cmp(&b.2)).map(|e| (e.0, e.1))
    }

    /// The tool that waits for a touch.
    pub(super) fn dress(&mut self, tool: Dress, t: &Touch) {
        if tool == Dress::Hollow {
            let Some((body, face, ..)) = self.hit(t) else {
                self.message = Some(Text::new("Touch a face of the part."));
                return;
            };
            let touched = self.state.body(body).map(|b| b.solid.faces()[face as usize].name.step);
            // the inside of a cavity, or a part that was hollowed just now: that step goes on
            let inside = touched.filter(|s| matches!(self.design.step(*s).map(|s| &s.what), Some(What::Hollow { .. })));
            if let Some(id) = inside.or_else(|| self.newest_hollow().filter(|id| self.owner(*id) == Some(body))) {
                self.armed = None;
                self.selection = Selection::Shape(id);
                self.dress_more(t);
                return;
            }
            let open = self.state.body(body).and_then(|b| FaceRef::of(&b.solid, face)).into_iter().collect();
            return self.add_dress(What::Hollow { body, open, wall: FIRST.into() });
        }
        if tool == Dress::Thread { return self.cut_thread(t) }
        if matches!(tool, Dress::Repeat | Dress::Mirror) { return self.again_at(tool == Dress::Mirror, t) }
        let found = self.edge_at(t, 1.0).map(|(b, e)| (b, vec![e])).or_else(|| {
            // a face: all edges around it and around its holes
            let (body, face, ..) = self.hit(t)?;
            let s = &self.state.body(body)?.solid;
            let all: Vec<EdgeId> = s.faces()[face as usize].loops.iter().flatten().map(|e| e.0).filter(|e| !s.edges()[*e as usize].smooth).collect();
            (!all.is_empty()).then_some((body, all))
        });
        let Some((body, edges)) = found else {
            self.message = Some(Text::new("Touch an edge of the part."));
            return;
        };
        let Some(b) = self.state.body(body) else { return };
        let edges: Vec<EdgeRef> = edges.iter().filter_map(|e| EdgeRef::of(&b.solid, *e)).collect();
        self.add_dress(What::Blend { body, edges, bevel: tool == Dress::Bevel, size: FIRST.into(), other: 0.0.into() });
    }
    /// The last step, if it hollows a part out.
    pub(super) fn newest_hollow(&self) -> Option<u32> {
        self.design.steps.last().filter(|s| matches!(s.what, What::Hollow { .. })).map(|s| s.id)
    }
    pub(super) fn add_dress(&mut self, what: What) {
        let mut id = 0;
        self.changing(|d| id = d.add(what));
        self.armed = None;
        self.selection = Selection::Shape(id);
        // the first size is the tool's own idea: where it is too large, the largest that fits takes its place
        self.limit = Some(id);
    }
    /// A cavity without an opening.
    pub(super) fn hollow_closed(&mut self) {
        match self.state.bodies.as_slice() {
            [b] => { let body = b.id; self.add_dress(What::Hollow { body, open: Vec::new(), wall: FIRST.into() }) }
            _ => self.message = Some(Text::new("There are several parts. Touch a face of the one that gets hollow, then the same face again to close it.")),
        }
    }

    /// A touch while such a step is selected: more edges or open faces, or one less. False: it means something else.
    pub(super) fn dress_more(&mut self, t: &Touch) -> bool {
        let Some((id, what)) = self.dressed() else { return false };
        match what.clone() {
            What::Blend { body, edges, .. } => {
                let made = |s: &Solid, f: FaceId| s.faces()[f as usize].name.step == id;
                if let Some((b, e)) = self.edge_at(t, 0.6)
                    && let Some(s) = self.state.body(b).filter(|x| x.id == body || self.owner(id) == Some(x.id)).map(|b| b.solid.clone())
                    && !s.edges()[e as usize].faces.iter().any(|f| made(&s, *f))
                    && let Some(new) = EdgeRef::of(&s, e)
                {
                    self.changing(|d| { d.change(id, |w| if let What::Blend { edges, .. } = w { edges.push(new) }); });
                    return true;
                }
                let Some((b, f, ..)) = self.hit(t) else { return false };
                let Some(s) = self.state.body(b).map(|b| b.solid.clone()) else { return false };
                if !made(&s, f) {
                    return false;
                }
                // a rounded edge again: it is taken back
                let role = s.faces()[f as usize].name.role;
                let along = |e: &EdgeRef| { let [a, b] = e.faces.map(|f| solidkit::Origin { step: f.step, role: f.role }); solidkit::edit::role_along(a, b) == role };
                if edges.len() > 1 && edges.iter().any(along) {
                    self.changing(|d| { d.change(id, |w| if let What::Blend { edges, .. } = w { edges.retain(|e| !along(e)) }); });
                }
                true
            }
            What::Hollow { open, .. } => {
                let Some((b, f, ..)) = self.hit(t).filter(|h| self.owner(id) == Some(h.0)) else { return false };
                let Some(new) = self.state.body(b).and_then(|b| FaceRef::of(&b.solid, f)) else { return false };
                if new.step != id {
                    let same = |o: &FaceRef| (o.step, o.role, o.piece) == (new.step, new.role, new.piece);
                    let there = open.iter().any(same);
                    self.changing(|d| { d.change(id, |w| if let What::Hollow { open, .. } = w { if there { open.retain(|o| !same(o)) } else { open.push(new) } }); });
                }
                true
            }
            _ => false,
        }
    }

    /// The size of the step that can be pulled.
    pub(super) fn dress_size(&mut self, step: u32, to: f64) {
        if matches!(self.design.step(step).map(|s| &s.what), Some(What::Repeat { .. })) { return self.set_many(step, "size", to.into()) }
        self.changing(|d| { d.change(step, |w| set_dress(w, "size", to.into())); });
    }
    /// After a drag or for a first size: what fits takes the place of what was too large. True: compute again.
    pub(super) fn keep_to_the_limit(&mut self) -> bool {
        let Some(step) = self.limit.take() else { return false };
        let Some(n) = self.state.note(step).and_then(|n| n.most).filter(|n| *n >= LEAST) else { return false };
        Arc::make_mut(&mut self.design).change(step, |w| set_dress(w, "size", n.into()));
        self.want();
        true
    }

    pub(super) fn dress_act(&mut self, what: &str) -> bool {
        let Some((id, w)) = self.dressed().map(|(id, w)| (id, w.clone())) else { return false };
        match (what, w) {
            ("fit", _) => if let Some(n) = self.state.note(id).and_then(|n| n.most) { self.dress_size(id, n) },
            ("to_round" | "to_bevel", What::Blend { .. }) => self.changing(|d| { d.change(id, |w| if let What::Blend { bevel, .. } = w { *bevel = what == "to_bevel" }); }),
            ("drain", What::Hollow { .. }) => self.drain(id),
            _ => return false,
        }
        true
    }
    /// A hole through the floor of a closed cavity, in its middle.
    fn drain(&mut self, step: u32) {
        let Some(body) = self.owner(step) else { return };
        let Some(s) = self.state.body(body).map(|b| b.solid.clone()) else { return };
        let floor = s.faces().iter().enumerate().filter(|(_, f)| f.name.step != step).filter_map(|(i, f)| match f.surface { Surface::Plane { normal, .. } if normal.z < -0.999 => Some((i as FaceId, f.center, normal)), _ => None }).min_by(|a, b| a.1.z.total_cmp(&b.1.z));
        let Some((face, center, normal)) = floor else {
            self.message = Some(Text::new("There is no flat floor for a hole. Put one with the tool \"Hole\" where it suits."));
            return;
        };
        let plane = Plane { at: p3(center), out: p3(normal) };
        let frame = plane.frame();
        let ((l, b), (h, t)) = outline(&s, face, &frame).unwrap_or(((0.0, 0.0), (0.0, 0.0)));
        let wall = self.numbers().iter().find(|n| n.0 == "wall").map_or(FIRST, |n| n.1);
        let place = Place { on: FaceRef::of(&s, face), plane, ..Place::at(snap((l + h) / 2.0, 1e-3), snap((b + t) / 2.0, 1e-3)) };
        let mut id = 0;
        self.changing(|d| {
            let sizes = Kind::Hole.sizes().iter().map(|s| (s.key.to_string(), Num::Value(match s.key { "diameter" => 4.0, "deep" => wall + 1.0, _ => s.start }))).collect();
            id = d.add(What::Shape { kind: Kind::Hole, sizes, text: String::new(), place, how: How::Cuts, body, drawn: None });
        });
        self.selection = Selection::Shape(id);
    }

    /// What can be done about the selected step, or what should be known about it.
    pub(super) fn offer(&self) -> Option<Offer> {
        if self.armed == Some(Armed::Dress(Dress::Hollow)) && self.state.bodies.len() == 1 {
            return Some(Offer { text: None, label: Text::new("Leave it closed"), act: "closed" });
        }
        if self.lying().is_some() {
            return Some(Offer { text: Some(Text::new("It lies on its side.")), label: Text::new("Stand it up"), act: "stand" });
        }
        let (id, w) = self.dressed()?;
        if let Some(n) = self.state.note(id).and_then(|n| n.most).filter(|n| *n >= LEAST) {
            return Some(Offer { text: None, label: Text::new("Use %1%").with_length(n), act: "fit" });
        }
        let after = self.design.steps.iter().skip_while(|s| s.id != id).skip(1);
        let drained = after.clone().any(|s| matches!(&s.what, What::Shape { how: How::Cuts, .. }));
        match w {
            What::Hollow { open, .. } if open.is_empty() && !drained && self.state.note(id).is_none() => Some(Offer {
                text: Some(Text::new("Closed all around: supports or powder inside can't get out.")),
                label: Text::new("Add a drain hole"),
                act: "drain",
            }),
            _ => None,
        }
    }

    /// Pulling the selected face would leave a step at a rounding beside it: tried on the part itself.
    pub(super) fn leaves_a_step(&self) -> bool {
        let Selection::Face { body, face } = self.selection else { return false };
        let key = (self.computed, self.selection);
        if let Some((k, known)) = *self.stepped.borrow() && k == key {
            return known;
        }
        let round = |s: &Solid, f: FaceId| -> Vec<(u32, u32)> {
            let near = s.edges().iter().filter(|e| e.smooth && e.faces.contains(&f)).flat_map(|e| e.faces).filter(|n| *n != f && !matches!(s.faces()[*n as usize].surface, Surface::Plane { .. }));
            let mut all: Vec<_> = near.map(|n| { let n = s.faces()[n as usize].name; (n.step, n.role) }).collect();
            all.sort_unstable();
            all.dedup();
            all
        };
        let tried = self.state.body(body).and_then(|b| {
            let f = face.find(&b.solid)?;
            let before = round(&b.solid, f);
            if before.is_empty() {
                return Some(false);
            }
            let by = (b.solid.bounds().size().largest() * 0.01).max(0.1);
            let after = edit::pull(&b.solid, f, by, 0, &Job::with_limits(limits(2))).ok()?;
            Some(face.find(&after).is_none_or(|g| { let now = round(&after, g); before.iter().any(|n| !now.contains(n)) }))
        }).unwrap_or(false);
        *self.stepped.borrow_mut() = Some((key, tried));
        tried
    }
}

pub(super) fn set_dress(w: &mut What, key: &str, to: Num) {
    match (w, key) {
        (What::Blend { size, .. }, "size") => *size = to,
        (What::Blend { other, .. }, "other") => *other = to,
        (What::Hollow { wall, .. }, "wall" | "size") => *wall = to,
        (What::Thread { diameter, .. }, "diameter") => *diameter = to,
        (What::Thread { pitch, .. }, "pitch") => *pitch = to,
        (What::Thread { gap, .. }, "gap" | "size") => *gap = to,
        (What::Thread { length, .. }, "length") => *length = to,
        _ => {}
    }
}
