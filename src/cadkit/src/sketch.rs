//! A drawing in a plane: points, lines, circles and arcs, the rules between them, and their sizes.
//!
//! Curves share their end points, so what is joined stays joined. Everything has a number that stays, because rules, later
//! steps and the faces of a part made from the drawing hold on to it.

use crate::area::{self, Piece};
use crate::design::Num;
use serde::{Deserialize, Serialize};
use solidkit::{Vec2, vec2};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub id: u32,
    pub at: [f64; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    Line { a: u32, b: u32 },
    Circle { center: u32, radius: f64 },
    /// counter-clockwise from one point to the other
    Arc { center: u32, from: u32, to: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Curve {
    pub id: u32,
    pub shape: Shape,
    /// only there to hold on to: it encloses nothing
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub help: bool,
}

impl Curve {
    pub fn points(&self) -> Vec<u32> {
        match self.shape { Shape::Line { a, b } => vec![a, b], Shape::Circle { center, .. } => vec![center], Shape::Arc { center, from, to } => vec![center, from, to] }
    }
}

/// What has to hold. The numbers are points (p, q) and curves (a, b, line).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    Level { line: u32 },
    Upright { line: u32 },
    Parallel { a: u32, b: u32 },
    Square { a: u32, b: u32 },
    /// a line and a round thing, or two round things, run into each other
    Touching { a: u32, b: u32 },
    /// two lines of the same length, or the same radius
    Equal { a: u32, b: u32 },
    On { p: u32, curve: u32 },
    Middle { p: u32, line: u32 },
    Mirrored { p: u32, q: u32, line: u32 },
    Fixed { p: u32, at: [f64; 2] },
    // sizes
    Length { line: u32, value: Num },
    Distance { p: u32, q: u32, value: Num },
    /// to the right, and up
    Across { p: u32, q: u32, value: Num },
    Up { p: u32, q: u32, value: Num },
    FromLine { p: u32, line: u32, value: Num },
    Radius { curve: u32, value: Num },
    Diameter { curve: u32, value: Num },
    /// in degrees, from the direction of one line to that of the other
    Angle { a: u32, b: u32, value: Num },
    /// curves that run beside others at one distance
    Offset { pairs: Vec<Beside>, value: Num },
}
/// `side`: 1 or -1. A copy of a line lies to the left of it (1) or to the right; a round copy is larger (1) or smaller.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Beside {
    pub of: u32,
    pub copy: u32,
    pub side: i8,
}
impl Rule {
    pub fn value(&self) -> Option<&Num> {
        match self {
            Rule::Length { value, .. } | Rule::Distance { value, .. } | Rule::Across { value, .. } | Rule::Up { value, .. } | Rule::FromLine { value, .. } | Rule::Radius { value, .. } | Rule::Diameter { value, .. } | Rule::Angle { value, .. } | Rule::Offset { value, .. } => Some(value),
            _ => None,
        }
    }
    pub fn value_mut(&mut self) -> Option<&mut Num> {
        match self {
            Rule::Length { value, .. } | Rule::Distance { value, .. } | Rule::Across { value, .. } | Rule::Up { value, .. } | Rule::FromLine { value, .. } | Rule::Radius { value, .. } | Rule::Diameter { value, .. } | Rule::Angle { value, .. } | Rule::Offset { value, .. } => Some(value),
            _ => None,
        }
    }
    pub fn points_mut(&mut self) -> Vec<&mut u32> {
        match self {
            Rule::On { p, .. } | Rule::Middle { p, .. } | Rule::FromLine { p, .. } | Rule::Fixed { p, .. } => vec![p],
            Rule::Mirrored { p, q, .. } | Rule::Distance { p, q, .. } | Rule::Across { p, q, .. } | Rule::Up { p, q, .. } => vec![p, q],
            _ => vec![],
        }
    }
    pub fn curves_mut(&mut self) -> Vec<&mut u32> {
        match self {
            Rule::Level { line } | Rule::Upright { line } | Rule::Length { line, .. } | Rule::Middle { line, .. } | Rule::FromLine { line, .. } | Rule::Mirrored { line, .. } => vec![line],
            Rule::Parallel { a, b } | Rule::Square { a, b } | Rule::Touching { a, b } | Rule::Equal { a, b } | Rule::Angle { a, b, .. } => vec![a, b],
            Rule::On { curve, .. } | Rule::Radius { curve, .. } | Rule::Diameter { curve, .. } => vec![curve],
            Rule::Offset { pairs, .. } => pairs.iter_mut().flat_map(|p| [&mut p.of, &mut p.copy]).collect(),
            Rule::Fixed { .. } | Rule::Distance { .. } | Rule::Across { .. } | Rule::Up { .. } => vec![],
        }
    }
    /// The points and curves it speaks about.
    pub fn about(&self) -> (Vec<u32>, Vec<u32>) {
        match self {
            Rule::Level { line } | Rule::Upright { line } | Rule::Length { line, .. } => (vec![], vec![*line]),
            Rule::Parallel { a, b } | Rule::Square { a, b } | Rule::Touching { a, b } | Rule::Equal { a, b } | Rule::Angle { a, b, .. } => (vec![], vec![*a, *b]),
            Rule::On { p, curve } => (vec![*p], vec![*curve]),
            Rule::Middle { p, line } | Rule::FromLine { p, line, .. } => (vec![*p], vec![*line]),
            Rule::Mirrored { p, q, line } => (vec![*p, *q], vec![*line]),
            Rule::Fixed { p, .. } => (vec![*p], vec![]),
            Rule::Distance { p, q, .. } | Rule::Across { p, q, .. } | Rule::Up { p, q, .. } => (vec![*p, *q], vec![]),
            Rule::Radius { curve, .. } | Rule::Diameter { curve, .. } => (vec![], vec![*curve]),
            Rule::Offset { pairs, .. } => (vec![], pairs.iter().flat_map(|p| [p.of, p.copy]).collect()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Said {
    pub id: u32,
    pub rule: Rule,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sketch {
    pub points: Vec<Point>,
    pub curves: Vec<Curve>,
    pub rules: Vec<Said>,
    /// numbers are never used twice
    pub next: u32,
}
impl Default for Sketch {
    fn default() -> Self {
        Sketch { points: Vec::new(), curves: Vec::new(), rules: Vec::new(), next: 1 }
    }
}

impl Sketch {
    fn number(&mut self) -> u32 {
        self.next += 1;
        self.next - 1
    }
    pub fn point(&mut self, x: f64, y: f64) -> u32 {
        let id = self.number();
        self.points.push(Point { id, at: [x, y] });
        id
    }
    pub fn curve(&mut self, shape: Shape) -> u32 {
        let id = self.number();
        self.curves.push(Curve { id, shape, help: false });
        id
    }
    pub fn line(&mut self, a: u32, b: u32) -> u32 {
        self.curve(Shape::Line { a, b })
    }
    pub fn circle(&mut self, center: u32, radius: f64) -> u32 {
        self.curve(Shape::Circle { center, radius })
    }
    pub fn say(&mut self, rule: Rule) -> u32 {
        let id = self.number();
        self.rules.push(Said { id, rule });
        id
    }
    /// Four lines that stay level and upright. Its corners, counter-clockwise from the lower left one, and its sides.
    pub fn rectangle(&mut self, (x0, y0): (f64, f64), (x1, y1): (f64, f64)) -> ([u32; 4], [u32; 4]) {
        let p = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| self.point(x, y));
        let l = [0, 1, 2, 3].map(|k| self.line(p[k], p[(k + 1) % 4]));
        for (k, line) in l.into_iter().enumerate() { self.say(if k % 2 == 0 { Rule::Level { line } } else { Rule::Upright { line } }); }
        (p, l)
    }

    pub fn at(&self, point: u32) -> Option<Vec2> {
        // numbers only go up, so they are in order; a damaged file may have them in another one
        let k = self.points.binary_search_by_key(&point, |p| p.id).ok().or_else(|| self.points.iter().position(|p| p.id == point))?;
        Some(vec2(self.points[k].at[0], self.points[k].at[1]))
    }
    pub fn shape(&self, curve: u32) -> Option<Shape> {
        let k = self.curves.binary_search_by_key(&curve, |c| c.id).ok().or_else(|| self.curves.iter().position(|c| c.id == curve))?;
        Some(self.curves[k].shape)
    }
    pub fn radius(&self, curve: u32) -> Option<f64> {
        match self.shape(curve)? {
            Shape::Circle { radius, .. } => Some(radius),
            Shape::Arc { center, from, .. } => Some((self.at(from)? - self.at(center)?).length()),
            Shape::Line { .. } => None,
        }
    }
    /// Two points become one; the first one stays.
    pub fn merge(&mut self, keep: u32, gone: u32) {
        if keep == gone { return }
        let to = |id: &mut u32| if *id == gone { *id = keep };
        for c in &mut self.curves {
            match &mut c.shape { Shape::Line { a, b } => { to(a); to(b) } Shape::Circle { center, .. } => to(center), Shape::Arc { center, from, to: end } => { to(center); to(from); to(end) } }
        }
        for r in &mut self.rules { r.rule.points_mut().into_iter().for_each(to) }
        self.points.retain(|p| p.id != gone);
        // a line from a point to itself, and rules between a point and itself, say nothing
        let empty: Vec<u32> = self.curves.iter().filter(|c| match c.shape { Shape::Line { a, b } => a == b, Shape::Arc { center, from, to } => center == from || center == to, Shape::Circle { .. } => false }).map(|c| c.id).collect();
        self.rules.retain(|r| { let (p, _) = r.rule.about(); p.len() < 2 || p[0] != p[1] });
        if !empty.is_empty() { self.remove(&empty) }
    }
    /// The middle of a line or arc; the right end of a circle.
    pub fn middle(&self, curve: u32) -> Option<Vec2> {
        Some(self.piece(curve)?.at(if matches!(self.shape(curve)?, Shape::Circle { .. }) { 0.0 } else { 0.5 }))
    }
    fn piece(&self, curve: u32) -> Option<Piece> {
        area::whole(self, curve, self.shape(curve)?)
    }
    /// The place on a line, as long as it may be, that is nearest to p.
    pub fn foot(&self, line: u32, p: Vec2) -> Option<Vec2> {
        let Shape::Line { a, b } = self.shape(line)? else { return None };
        let (a, b) = (self.at(a)?, self.at(b)?);
        let d = b - a;
        Some(a + d * ((p - a).dot(d) / d.dot(d))).filter(|q| q.x.is_finite())
    }
    /// The place on a curve that is nearest to p.
    pub fn nearest(&self, curve: u32, p: Vec2) -> Option<Vec2> {
        let q = self.piece(curve)?;
        if q.sweep == 0.0 {
            let d = q.to - q.from;
            let t = (p - q.from).dot(d) / d.dot(d);
            return t.is_finite().then(|| q.from + d * t.clamp(0.0, 1.0));
        }
        let r = p - q.center;
        let on = q.center + r * ((q.from - q.center).length() / r.length());
        if on.x.is_finite() && area::part(&q, on).is_some() { return Some(on) }
        Some(if (p - q.from).length() < (p - q.to).length() { q.from } else { q.to })
    }
    /// Where a line from `from` in this direction meets a curve, nearest to p.
    pub fn nearest_along(&self, curve: u32, from: Vec2, way: Vec2, p: Vec2) -> Option<Vec2> {
        let far = way * 1e5;
        let line = Piece { curve: 0, from: from - far, to: from + far, center: from, sweep: 0.0 };
        area::meet(&line, &self.piece(curve)?).into_iter().min_by(|a, b| (*a - p).length().total_cmp(&(*b - p).length()))
    }
    /// The one curve that ends at this point, and the direction in which it would go on.
    pub fn leaves(&self, point: u32) -> Option<(u32, Vec2)> {
        let mut ends = self.curves.iter().filter(|c| match c.shape { Shape::Line { a, b } => a == point || b == point, Shape::Arc { from, to, .. } => from == point || to == point, Shape::Circle { .. } => false });
        let c = ends.next()?;
        if ends.next().is_some() { return None }
        let q = self.piece(c.id)?;
        let first = match c.shape { Shape::Line { a, .. } => a == point, Shape::Arc { from, .. } => from == point, Shape::Circle { .. } => return None };
        let d = if first { q.leaves() * -1.0 } else { q.back().leaves() * -1.0 };
        let l = d.length();
        (l > 0.0).then(|| (c.id, d * (1.0 / l)))
    }
    /// Its points in a row, close enough together to look round.
    pub fn line_of(&self, curve: u32) -> Vec<Vec2> {
        self.piece(curve).map(|q| q.line()).unwrap_or_default()
    }

    /// Takes away the piece of a curve that is under the finger: up to the next curve on both sides, or all of it.
    pub fn trim(&mut self, curve: u32, at: Vec2) {
        let (Some(shape), Some(q)) = (self.shape(curve), self.piece(curve)) else { return };
        let Some(t) = self.nearest(curve, at).and_then(|p| area::part(&q, p)) else { return };
        let mut cuts: Vec<(f64, u32)> = self.curves.iter().filter(|c| c.id != curve && !c.help).filter_map(|c| Some((c.id, self.piece(c.id)?))).flat_map(|(id, o)| area::meet(&q, &o).into_iter().filter_map(|p| area::part(&q, p)).map(move |t| (t, id)).collect::<Vec<_>>()).collect();
        cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
        cuts.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-7);
        let whole = matches!(shape, Shape::Circle { .. });
        if !whole { cuts.retain(|c| c.0 > 1e-7 && c.0 < 1.0 - 1e-7) }
        let before = cuts.iter().rev().find(|c| c.0 <= t).copied().or_else(|| cuts.last().copied().filter(|_| whole));
        let after = cuts.iter().find(|c| c.0 > t).copied().or_else(|| cuts.first().copied().filter(|_| whole));
        let round = |r: &Rule| matches!(r, Rule::Radius { .. } | Rule::Diameter { .. } | Rule::Touching { .. } | Rule::Equal { .. });
        let help = self.curves.iter().any(|c| c.id == curve && c.help);
        // the new end stays on the curve that cut it
        let end = |s: &mut Sketch, (t, other): (f64, u32)| { let p = q.at(t); let id = s.point(p.x, p.y); (id, other) };
        match (shape, before, after) {
            (Shape::Circle { center, .. }, Some(b), Some(a)) if (b.0 - a.0).abs() > 1e-7 => {
                // what is left goes on from where the piece ended
                let (from, to) = (end(self, a), end(self, b));
                let left = self.curve(Shape::Arc { center, from: from.0, to: to.0 });
                for r in &mut self.rules { if round(&r.rule) || matches!(r.rule, Rule::On { .. }) { r.rule.curves_mut().into_iter().for_each(|c| if *c == curve { *c = left }) } }
                for (p, other) in [from, to] { self.say(Rule::On { p, curve: other }); }
            }
            (Shape::Line { a: p, b: r }, b, a) if b.is_some() || a.is_some() => {
                let (b, a) = (b.map(|b| end(self, b)), a.map(|a| end(self, a)));
                self.shorter(curve, b, a, |s, x, y| s.curve(Shape::Line { a: x, b: y }), p, r, help);
            }
            (Shape::Arc { center, from, to }, b, a) if b.is_some() || a.is_some() => {
                let (b, a) = (b.map(|b| end(self, b)), a.map(|a| end(self, a)));
                self.shorter(curve, b, a, |s, x, y| s.curve(Shape::Arc { center, from: x, to: y }), from, to, help);
            }
            _ => {}
        }
        self.remove(&[curve]);
    }
    /// Two curves in place of one, or one: from its start to the cut before the finger, from the cut behind it to its end.
    #[allow(clippy::too_many_arguments)]
    fn shorter(&mut self, old: u32, before: Option<(u32, u32)>, after: Option<(u32, u32)>, make: impl Fn(&mut Sketch, u32, u32) -> u32, start: u32, stop: u32, help: bool) {
        let mut made = Vec::new();
        for (x, y, cut) in [before.map(|b| (start, b.0, b)), after.map(|a| (a.0, stop, a))].into_iter().flatten() {
            let c = make(self, x, y);
            if let Some(c) = self.curves.last_mut() { c.help = help }
            self.say(Rule::On { p: cut.0, curve: cut.1 });
            made.push(c);
        }
        // the direction and the radius are as they were, the length is not
        let rules: Vec<Rule> = self.rules.iter().map(|r| r.rule.clone()).filter(|r| r.about().1.contains(&old) && !matches!(r, Rule::Length { .. } | Rule::Middle { .. } | Rule::Equal { .. })).collect();
        for r in rules {
            for (k, c) in made.iter().enumerate() {
                // a size only once; the direction for both
                if k > 0 && (r.value().is_some() || matches!(r, Rule::On { .. } | Rule::Mirrored { .. } | Rule::Touching { .. })) { continue }
                let mut r = r.clone();
                r.curves_mut().into_iter().for_each(|x| if *x == old { *x = *c });
                self.say(r);
            }
        }
    }
    /// Takes curves away, and with them the points and rules nobody needs any more.
    pub fn remove(&mut self, curves: &[u32]) {
        self.curves.retain(|c| !curves.contains(&c.id));
        let used = |id: u32| self.curves.iter().any(|c| match c.shape { Shape::Line { a, b } => a == id || b == id, Shape::Circle { center, .. } => center == id, Shape::Arc { center, from, to } => [center, from, to].contains(&id) });
        // a corner that was rounded is on no curve any more, but sizes hold on to it
        let corner = |id: u32| self.rules.iter().filter(|r| matches!(r.rule, Rule::On { p, curve } if p == id && self.curves.iter().any(|c| c.id == curve))).count() > 1;
        let points: Vec<Point> = self.points.iter().filter(|p| used(p.id) || corner(p.id)).copied().collect();
        self.points = points;
        let there = |r: &Rule| { let (p, c) = r.about(); p.iter().all(|p| self.points.iter().any(|x| x.id == *p)) && c.iter().all(|c| self.curves.iter().any(|x| x.id == *c)) };
        let rules: Vec<Said> = self.rules.iter().filter(|r| there(&r.rule)).cloned().collect();
        self.rules = rules;
    }
    /// Everything in it refers to something that is there, and all numbers make sense: for drawings from files.
    pub fn is_sound(&self) -> bool {
        let mut ids: Vec<u32> = self.points.iter().map(|p| p.id).chain(self.curves.iter().map(|c| c.id)).chain(self.rules.iter().map(|r| r.id)).collect();
        ids.sort_unstable();
        let points: std::collections::HashSet<u32> = self.points.iter().map(|p| p.id).collect();
        let shapes: std::collections::HashMap<u32, Shape> = self.curves.iter().map(|c| (c.id, c.shape)).collect();
        let p = |id: u32| points.contains(&id);
        let line = |id: u32| matches!(shapes.get(&id), Some(Shape::Line { .. }));
        let round = |id: u32| matches!(shapes.get(&id), Some(Shape::Circle { .. } | Shape::Arc { .. }));
        let fine = |v: f64| v.is_finite() && v.abs() < 1e6;
        ids.windows(2).all(|w| w[0] != w[1])
            && ids.last().is_none_or(|l| *l < self.next)
            && self.points.iter().all(|p| p.at.iter().all(|v| fine(*v)))
            && self.curves.iter().all(|c| match c.shape {
                Shape::Line { a, b } => a != b && p(a) && p(b),
                Shape::Circle { center, radius } => p(center) && fine(radius) && radius > 0.0,
                Shape::Arc { center, from, to } => p(center) && p(from) && p(to) && center != from && center != to,
            })
            && self.rules.iter().all(|r| {
                let (points, curves) = r.rule.about();
                let kinds = match r.rule {
                    Rule::Touching { a, b } => a != b && !(line(a) && line(b)),
                    Rule::Equal { a, b } => a != b && (line(a) && line(b) || round(a) && round(b)),
                    Rule::Parallel { a, b } | Rule::Square { a, b } | Rule::Angle { a, b, .. } => a != b && line(a) && line(b),
                    Rule::Level { line: l } | Rule::Upright { line: l } | Rule::Length { line: l, .. } | Rule::Middle { line: l, .. } | Rule::FromLine { line: l, .. } | Rule::Mirrored { line: l, .. } => line(l),
                    Rule::Radius { curve, .. } | Rule::Diameter { curve, .. } => round(curve),
                    Rule::Offset { ref pairs, .. } => !pairs.is_empty() && pairs.iter().all(|p| p.of != p.copy && p.side.abs() == 1 && (line(p.of) && line(p.copy) || round(p.of) && round(p.copy))),
                    _ => true,
                };
                kinds && points.iter().all(|x| p(*x)) && curves.iter().all(|c| shapes.contains_key(c))
            })
    }
}
