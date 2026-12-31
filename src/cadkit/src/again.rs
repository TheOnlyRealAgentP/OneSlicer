//! Repeating and mirroring in the hands of the user: what is meant, how many fit, and which numbers there are.

use super::*;
use crate::many::{Keep, Many};

impl Inner {
    /// The shape that is meant for more of the same: the selected one, or copies of one, or the one a selected thread belongs to.
    pub(super) fn first_of(&self, id: u32) -> Option<u32> {
        match &self.design.step(id)?.what {
            What::Shape { .. } | What::Repeat { .. } => Some(id),
            What::Thread { face, .. } => self.first_of(face.step),
            _ => None,
        }
    }
    fn root_of(&self, id: u32) -> u32 {
        match self.design.step(id).map(|s| &s.what) { Some(What::Repeat { of, .. }) => self.root_of(*of), _ => id }
    }
    /// The place of the first one in its plane, how large it is there, and from where to where its face reaches.
    #[allow(clippy::type_complexity)]
    fn room_of(&self, id: u32) -> Option<((f64, f64), (f64, f64), Option<((f64, f64), (f64, f64))>)> {
        let root = self.root_of(id);
        let (at, (_, solid)) = (self.spot_of(root)?, self.state.shape(root)?);
        let (l, h) = span(&solid, &self.plane_of(root)?);
        Some((at, (h.x - l.x, h.y - l.y), self.edges_of(root)))
    }

    /// Three in a row towards the free side, so that the last one is as far from the edge as the first; two where three are too many.
    fn in_a_row(&self, id: u32) -> Many {
        let ((x, _), (w, _), edges) = self.room_of(id).unwrap_or(((0.0, 0.0), (10.0, 10.0), None));
        let (count, step, turn) = match edges {
            Some(((l, _), (h, _))) if (l + h - 2.0 * x).abs() > 1.4 * w => { let all = l + h - 2.0 * x; let n = if all.abs() > 2.6 * w { 3.0 } else { 2.0 }; (n, all.abs() / (n - 1.0), if all < 0.0 { 180.0 } else { 0.0 }) }
            _ => (3.0, (1.5 * w).ceil(), 0.0),
        };
        Many::Row { count: count.into(), step: snap(step, 0.01).into(), turn: turn.into(), rows: 1.0.into(), apart: 0.0.into() }
    }
    fn grid(&self, id: u32, row: Many) -> Many {
        let Many::Row { count, step, turn, .. } = row else { return row };
        let ((_, y), (_, d), edges) = self.room_of(id).unwrap_or(((0.0, 0.0), (10.0, 10.0), None));
        let up = matches!(turn, Num::Value(t) if t.abs() < 90.0);
        let apart = match edges { Some(((_, l), (_, h))) if (l + h - 2.0 * y).abs() > 1.2 * d => l + h - 2.0 * y, _ => (1.5 * d).ceil() };
        Many::Row { count, step, turn, rows: 2.0.into(), apart: snap(if up { apart } else { -apart }, 0.01).into() }
    }
    fn around(&self, id: u32) -> Many {
        let ((x, y), (w, _), edges) = self.room_of(id).unwrap_or(((0.0, 0.0), (10.0, 10.0), None));
        let middle = edges.map(|((l, b), (h, t))| ((l + h) / 2.0, (b + t) / 2.0));
        let around = match middle { Some(m) if (m.0 - x).hypot(m.1 - y) > 0.5 * w => None, None if x.hypot(y) > 0.5 * w => Some((0.0, 0.0)), _ => Some((snap(x + 2.0 * w, 0.5), y)) };
        // as many as have their middle on the face
        let count = match (edges, middle, around) {
            (Some(((l, b), (h, t))), Some(m), None) => [6, 5, 4, 3].into_iter().find(|n| (0..*n).all(|k| {
                let (s, c) = (std::f64::consts::TAU * f64::from(k) / f64::from(*n)).sin_cos();
                let (px, py) = (m.0 + (x - m.0) * c - (y - m.1) * s, m.1 + (x - m.0) * s + (y - m.1) * c);
                px > l + 0.4 * w && px < h - 0.4 * w && py > b + 0.4 * w && py < t - 0.4 * w
            })).unwrap_or(2),
            _ => 6,
        };
        Many::Round { count: f64::from(count).into(), angle: 360.0.into(), around: around.map(|a| [a.0.into(), a.1.into()]) }
    }

    /// A touch while one of the two tools is taken.
    pub(super) fn again_at(&mut self, mirror: bool, t: &Touch) {
        let hit = self.hit(t).or_else(|| self.beside(t)).and_then(|(body, face, ..)| { let s = &self.state.body(body)?.solid; let f = &s.faces()[face as usize]; Some((body, FaceRef::of(s, face)?, f.name.step, matches!(f.surface, Surface::Plane { .. }))) });
        let Some((body, face, step, flat)) = hit else { self.message = Some(Text::new("Touch a face of the part.")); return };
        let first = self.first_of(step);
        // the shape the part began with is the part itself
        let whole = first.is_none_or(|f| f == body);
        match (mirror, first) {
            (true, _) if flat && whole => self.add_dress(What::Mirror { body, face, keep: Keep::Both }),
            (true, Some(id)) if !whole => self.mirror_shape(id),
            (true, _) => self.message = Some(Text::new("A part is mirrored at a flat face. Touch one, or a hole or shape on the part.")),
            (false, Some(id)) => { let many = self.in_a_row(id); self.add_dress(What::Repeat { of: id, many }) }
            (false, None) => self.message = Some(Text::new("Only what was made here can be repeated: a hole, or a shape. This belongs to the opened model.")),
        }
    }
    fn mirror_shape(&mut self, id: u32) {
        // in the middle from left to right already: then from front to back
        let across = self.room_of(id).and_then(|((x, _), (w, _), e)| e.map(|((l, _), (h, _))| ((l + h) / 2.0 - x).abs() < 0.3 * w)).unwrap_or(false);
        self.add_dress(What::Repeat { of: id, many: Many::Mirror { across, at: None } });
    }

    pub(super) fn again_act(&mut self, what: &str) -> bool {
        let Selection::Shape(id) = self.selection else { return false };
        let Some(step) = self.design.step(id).map(|s| s.what.clone()) else { return false };
        match (what, step) {
            ("repeat", _) => { let Some(of) = self.first_of(id) else { return true }; let many = self.in_a_row(of); self.add_dress(What::Repeat { of, many }) }
            ("mirror", _) => { let Some(of) = self.first_of(id) else { return true }; self.mirror_shape(of) }
            ("many:row" | "many:grid" | "many:round" | "many:mirror", What::Repeat { of, many }) => {
                let row = if let Many::Row { count, step, turn, .. } = &many { Many::Row { count: count.clone(), step: step.clone(), turn: turn.clone(), rows: 1.0.into(), apart: 0.0.into() } } else { self.in_a_row(of) };
                let new = match what { "many:row" => row, "many:grid" if matches!(&many, Many::Row { rows, .. } if *rows != Num::Value(1.0)) => many, "many:grid" => self.grid(of, row), "many:round" => self.around(of), _ => Many::Mirror { across: false, at: None } };
                self.changing(|d| { d.change(id, |w| if let What::Repeat { many, .. } = w { *many = new }); });
            }
            ("across", What::Repeat { many: Many::Mirror { across, .. }, .. }) => self.changing(|d| { d.change(id, |w| if let What::Repeat { many, .. } = w { *many = Many::Mirror { across: !across, at: None } }); }),
            ("keep:both" | "keep:apart" | "keep:only", What::Mirror { .. }) => {
                let k = match what { "keep:both" => Keep::Both, "keep:apart" => Keep::Apart, _ => Keep::Only };
                self.changing(|d| { d.change(id, |w| if let What::Mirror { keep, .. } = w { *keep = k }); });
            }
            _ => return false,
        }
        true
    }

    /// Which way of repeating is selected, and what becomes of a mirrored part.
    pub(super) fn again_kind(&self) -> Option<&'static str> {
        let (_, w) = self.dressed()?;
        Some(match w {
            What::Repeat { many: Many::Row { .. }, .. } => if self.numbers().iter().any(|n| n.0 == "rows" && n.1 > 1.5) { "grid" } else { "row" },
            What::Repeat { many: Many::Round { .. }, .. } => "round",
            What::Repeat { many: Many::Mirror { across: false, .. }, .. } => "mirror",
            What::Repeat { many: Many::Mirror { across: true, .. }, .. } => "across",
            What::Mirror { keep: Keep::Both, .. } => "both",
            What::Mirror { keep: Keep::Apart, .. } => "apart",
            What::Mirror { keep: Keep::Only, .. } => "only",
            _ => return None,
        })
    }
    /// Its numbers, by key, with the kind of each.
    pub(super) fn many_numbers(many: &Many) -> Vec<(&'static str, Option<&Num>)> {
        match many {
            Many::Row { count, step, turn, rows, apart } => {
                let mut v = vec![("count", Some(count)), ("size", Some(step)), ("turn", Some(turn))];
                if *rows != Num::Value(1.0) { v.extend([("rows", Some(rows)), ("apart", Some(apart))]) }
                v
            }
            Many::Round { count, angle, around } => {
                let mut v = vec![("count", Some(count)), ("angle", Some(angle))];
                // the middle of the face, until somebody gives another one
                let c = around.as_ref();
                v.extend([("cx", c.map(|c| &c[0])), ("cy", c.map(|c| &c[1]))]);
                v
            }
            Many::Mirror { at, .. } => vec![("at", at.as_ref())],
        }
    }
    /// Where the middle or the line is when nobody has given a place for it.
    pub(super) fn own_middle(&self, step: u32, key: &str) -> f64 {
        let across = matches!(self.design.step(step).map(|s| &s.what), Some(What::Repeat { many: Many::Mirror { across: true, .. }, .. }));
        let m = self.room_of(step).and_then(|r| r.2).map_or((0.0, 0.0), |((l, b), (h, t))| ((l + h) / 2.0, (b + t) / 2.0));
        if key == "cy" || across { m.1 } else { m.0 }
    }
    pub(super) fn set_many(&mut self, step: u32, key: &str, to: Num) {
        let other = (self.own_middle(step, "cx"), self.own_middle(step, "cy"));
        self.changing(|d| { d.change(step, |w| if let What::Repeat { many, .. } = w { match (many, key) {
            (Many::Row { count, .. } | Many::Round { count, .. }, "count") => *count = to,
            (Many::Row { step, .. }, "size") => *step = to,
            (Many::Row { turn, .. }, "turn") => *turn = to,
            (Many::Row { rows, .. }, "rows") => *rows = to,
            (Many::Row { apart, .. }, "apart") => *apart = to,
            (Many::Round { angle, .. }, "angle") => *angle = to,
            (Many::Round { around, .. }, "cx" | "cy") => { let c = around.get_or_insert([other.0.into(), other.1.into()]); c[usize::from(key == "cy")] = to }
            (Many::Mirror { at, .. }, "at") => *at = Some(to),
            _ => {}
        } }); });
    }
    /// The arrow of a row: at the second one, away from the first.
    pub(super) fn row_arrow(&self, id: u32) -> Option<(Vec3, Vec3, Vec3)> {
        let What::Repeat { of, many: Many::Row { .. } } = &self.design.step(id)?.what else { return None };
        let n = self.numbers();
        let g = |k: &str| n.iter().find(|n| n.0 == k).map_or(0.0, |n| n.1);
        let root = self.root_of(*of);
        let (plane, (f, s)) = (self.plane_of(root)?, self.state.shape(root)?);
        let a = g("turn").to_radians();
        let dir = plane.x * a.cos() + plane.y * a.sin();
        // on top of what stands there, or on the face a hole is in
        let up = (span(&s, &plane).1.z - plane.to_local(f.origin).z).max(0.0);
        let first = f.origin + plane.z * up;
        Some((first, first + dir * g("size"), dir * g("size").signum()))
    }
}
