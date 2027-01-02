//! The part shown cut open, to look inside. Only the picture changes: what lies in front of a plane is not drawn and can't be touched.

use super::*;

/// The arrow at the plane.
pub(super) const HANDLE: &str = "section";

/// Everything on the side `out` points to, farther than `at` along it, is left out.
#[derive(Clone, Copy, Debug)]
pub(super) struct Section {
    way: &'static str,
    out: Vec3,
    at: f64,
}

/// What the screens show of it.
#[derive(Clone, Debug, Serialize)]
pub struct ShownSection {
    /// "front", "side", "top", or "face": along a face that was touched, or the open drawing
    pub way: &'static str,
    /// how much is cut away and how large the part is in that direction, in millimeters, and the first one as it is read
    pub deep: f64,
    pub whole: f64,
    pub value: String,
}

impl Session {
    /// "front", "side", "top" or "face": cut open from there, in the middle first. "flip": the other half. "on": as it was last. "off".
    /// `eye`: where one looks from. The half on that side is left out, else one would only see the back of the other one.
    pub fn section(&self, way: &str, eye: Option<[f64; 3]>) {
        self.edit(|i| i.cut_open(way, eye.map(v3)));
    }
    /// This much is cut away: millimeters, drawn to the middle of round things and to whole steps.
    pub fn section_to(&self, deep: f64) {
        self.edit(|i| {
            let Some((low, high)) = i.section.and_then(|s| i.reach_along(s.out)) else { return };
            i.move_section(deep, 0.01 * (high - low), if i.inches() { 0.254 } else { 0.1 });
        });
    }
    /// A typed length.
    pub fn section_typed(&self, typed: &str) -> Result<(), Text> {
        self.edit(|i| {
            let f = Formula::parse(typed).map_err(|p| p.text)?;
            let (deep, _) = i.typed(&f, typed, formula::Kind::Length, &i.design.values())?;
            i.move_section(deep, 0.0, 0.0);
            Ok(())
        })
    }
    /// The plane for the picture: a point p is not seen when x p.x + y p.y + z p.z > w.
    pub fn section_plane(&self) -> Option<[f64; 4]> {
        let (out, at) = self.0.lock().section_now()?;
        Some([out.x, out.y, out.z, at])
    }
}

impl Inner {
    fn reach_along(&self, out: Vec3) -> Option<(f64, f64)> {
        let all = self.state.bodies.iter().fold(solidkit::Box3::EMPTY, |a, b| a.union(b.solid.bounds()));
        if self.state.bodies.is_empty() { return None }
        let (c, h) = (all.center().dot(out), all.size() * 0.5);
        let r = h.x * out.x.abs() + h.y * out.y.abs() + h.z * out.z.abs();
        Some((c - r, c + r))
    }
    /// The plane as it is now; a part that became smaller takes it along.
    pub(super) fn section_now(&self) -> Option<(Vec3, f64)> {
        let s = self.section.filter(|_| !self.compare)?;
        let (low, high) = self.reach_along(s.out)?;
        Some((s.out, s.at.clamp(low, high)))
    }
    /// How much is cut away.
    pub(super) fn section_deep(&self) -> Option<f64> {
        let (out, at) = self.section_now()?;
        Some(self.reach_along(out)?.1 - at)
    }

    fn cut_open(&mut self, way: &str, eye: Option<Vec3>) {
        let center = self.state.bodies.iter().fold(solidkit::Box3::EMPTY, |a, b| a.union(b.solid.bounds())).center();
        let along = |way, out: Vec3| Section { way, out: if eye.is_some_and(|e| (e - center).dot(out) < 0.0) { -out } else { out }, at: f64::NAN };
        let new = match way {
            "off" => {
                self.section_before = self.section.take().or(self.section_before);
                return;
            }
            "on" => self.section_before.unwrap_or(along("front", -Vec3::Y)),
            "flip" => match self.section {
                Some(s) => { let (out, at) = self.section_now().unwrap_or((s.out, s.at)); Section { out: -out, at: -at, ..s } }
                None => return,
            },
            "side" => along("side", Vec3::X),
            "top" => along("top", Vec3::Z),
            "face" => match self.face_to_cut_along() {
                Some((out, at)) => Section { way: "face", out, at },
                None => {
                    self.message = Some(Text::new("Touch a flat face first."));
                    return;
                }
            },
            _ => along("front", -Vec3::Y),
        };
        // in the middle of the part that is selected or the largest one, or through the hole that is next to it
        let chosen = match self.selection { Selection::None => None, s => self.body_of(&s) };
        let Some(one) = chosen.and_then(|b| self.state.body(b)).or_else(|| self.state.bodies.iter().max_by(|a, b| a.solid.volume().total_cmp(&b.solid.volume()))) else { return };
        let b = one.solid.bounds();
        let wide = b.size().dot(new.out.abs());
        let at = if new.at.is_nan() { self.drawn_to(new.out, b.center().dot(new.out), 0.1 * wide) } else { new.at };
        self.section = Some(Section { at, ..new });
    }
    /// The open drawing with what stands in front of it cut away, or the middle of the part along the selected flat face.
    fn face_to_cut_along(&self) -> Option<(Vec3, f64)> {
        if let Some(f) = self.open_paper() { return Some((f.z, f.z.dot(f.origin) + 1e-3)) }
        let Selection::Face { body, face } = self.selection else { return None };
        let solid = &self.state.body(body)?.solid;
        let Surface::Plane { normal, .. } = solid.faces()[face.find(solid)? as usize].surface else { return None };
        Some((normal.unit(), f64::NAN))
    }

    pub(super) fn move_section(&mut self, deep: f64, pull: f64, g: f64) {
        let Some(s) = self.section else { return };
        let Some((low, high)) = self.reach_along(s.out) else { return };
        let deep = if g > 0.0 { snap(deep, g) } else { deep };
        self.section = Some(Section { at: self.drawn_to(s.out, high - deep, pull).clamp(low, high), ..s });
    }
    /// A plane close to the axis of a round face, or to the middle of a ball, goes right through it: only there a hole shows how wide it is.
    fn drawn_to(&self, out: Vec3, at: f64, pull: f64) -> f64 {
        let mut best = (pull, at);
        for f in self.state.bodies.iter().flat_map(|b| b.solid.faces()) {
            let (center, axis) = match f.surface {
                Surface::Cylinder { origin, axis, .. } | Surface::Cone { apex: origin, axis, .. } => (origin, Some(axis)),
                Surface::Sphere { center, .. } => (center, None),
                Surface::Torus { center, .. } => (center, None),
                _ => continue,
            };
            if axis.is_some_and(|a| a.unit().dot(out).abs() > 1e-6) { continue }
            let (c, off) = (center.dot(out), (center.dot(out) - at).abs());
            if off < best.0 { best = (off, c) }
        }
        best.1
    }

    /// Between which distances along the ray something can be seen.
    fn open_between(&self, ray: Ray) -> (f64, f64) {
        let Some((out, at)) = self.section_now() else { return (0.0, f64::INFINITY) };
        let (above, down) = (ray.from.dot(out) - at, ray.dir.unit().dot(out));
        match (above > 0.0, down) {
            (true, d) if d < -1e-9 => (above / -d, f64::INFINITY),
            (true, _) => (f64::INFINITY, f64::INFINITY),
            (false, d) if d > 1e-9 => (0.0, -above / d),
            (false, _) => (0.0, f64::INFINITY),
        }
    }
    /// What a ray hits of what can be seen.
    pub(super) fn look(&self, s: &Solid, ray: Ray) -> solidkit::Pick {
        let (near, far) = self.open_between(ray);
        if near.is_finite() { s.pick_between(ray, near, far) } else { solidkit::Pick::default() }
    }
    /// The part whose cut is under the finger.
    pub(super) fn cut_at(&self, t: &Touch) -> Option<u32> {
        self.section?;
        let ray = Ray { spread: 0.0, ..t.ray() };
        self.state.bodies.iter().find(|b| self.look(&b.solid, ray).inside).map(|b| b.id)
    }

    pub(super) fn section_arrows(&self) -> Vec<Handle> {
        let Some((out, at)) = self.section_now() else { return Vec::new() };
        let c = self.state.bodies.iter().fold(solidkit::Box3::EMPTY, |a, b| a.union(b.solid.bounds())).center();
        let p = c + out * (at - c.dot(out));
        [out, -out].map(|dir| Handle { id: HANDLE.into(), at: p3(p), dir: p3(dir) }).into()
    }
    pub(super) fn shown_section(&self) -> Option<ShownSection> {
        let (out, at) = self.section_now()?;
        let (low, high) = self.reach_along(out)?;
        Some(ShownSection { way: self.section?.way, deep: high - at, whole: high - low, value: self.said(high - at) })
    }
}
