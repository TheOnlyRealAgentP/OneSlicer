//! What can be done with a drawing beyond drawing lines: rounding a corner, a copy beside an outline, a mirrored copy, and
//! which rules and sizes fit to what is picked.

use crate::sketch::{Beside, Rule, Shape, Sketch};
use solidkit::{Vec2, vec2};
use std::collections::HashMap;

/// Something that was picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Point(u32),
    Curve(u32),
}

fn unit(v: Vec2) -> Vec2 {
    v * (1.0 / v.length().max(1e-300))
}
fn left(v: Vec2) -> Vec2 {
    vec2(-v.y, v.x)
}

impl Sketch {
    fn ends(&self, curve: u32) -> Option<(u32, u32)> {
        match self.shape(curve)? { Shape::Line { a, b } => Some((a, b)), Shape::Arc { from, to, .. } => Some((from, to)), Shape::Circle { .. } => None }
    }
    fn center(&self, curve: u32) -> Option<u32> {
        match self.shape(curve)? { Shape::Circle { center, .. } | Shape::Arc { center, .. } => Some(center), Shape::Line { .. } => None }
    }
    fn is_line(&self, curve: u32) -> bool {
        matches!(self.shape(curve), Some(Shape::Line { .. }))
    }
    /// The two lines that meet in a corner and nothing else does.
    pub fn corner(&self, p: u32) -> Option<(u32, u32)> {
        let mut at = self.curves.iter().filter(|c| c.points().contains(&p));
        let (a, b) = (at.next()?, at.next()?);
        (at.next().is_none() && self.is_line(a.id) && self.is_line(b.id)).then_some((a.id, b.id))
    }
    /// The largest radius a corner has room for: the arc may take all of the shorter line.
    pub fn room_at(&self, p: u32) -> Option<f64> {
        let (a, b) = self.corner(p)?;
        let at = self.at(p)?;
        let far = |l: u32| { let (x, y) = self.ends(l)?; self.at(if x == p { y } else { x }) };
        let (u, v) = (far(a)? - at, far(b)? - at);
        let half = (unit(u).dot(unit(v)).clamp(-1.0, 1.0)).acos() / 2.0;
        let r = half.tan() * u.length().min(v.length());
        (half > 0.01 && half < 1.56).then_some(r)
    }
    /// Rounds a corner. The corner itself stays as a place where both lines would meet, because sizes hold on to it: a
    /// rectangle 40 wide is 40 wide with round corners too. Gives the arc.
    pub fn round_corner(&mut self, p: u32, radius: f64) -> Option<u32> {
        let (l, m) = self.corner(p)?;
        if !(radius > 0.0) || radius >= self.room_at(p)? * (1.0 - 1e-6) { return None }
        let at = self.at(p)?;
        let other = |s: &Sketch, l: u32| s.ends(l).map(|(x, y)| if x == p { y } else { x });
        let (e, f) = (other(self, l)?, other(self, m)?);
        let (u, v) = (unit(self.at(e)? - at), unit(self.at(f)? - at));
        let half = (u.dot(v).clamp(-1.0, 1.0)).acos() / 2.0;
        let along = radius / half.tan();
        let (a, b) = (at + u * along, at + v * along);
        let c = at + unit(u + v) * (radius / half.sin());
        let (a, b, c) = (self.point(a.x, a.y), self.point(b.x, b.y), self.point(c.x, c.y));
        // a length was that from corner to corner
        for r in &mut self.rules {
            if let Rule::Length { line, value } = &r.rule && (*line == l || *line == m) {
                r.rule = Rule::Distance { p, q: if *line == l { e } else { f }, value: value.clone() };
            }
        }
        for (line, new) in [(l, a), (m, b)] {
            if let Some(Shape::Line { a, b }) = self.curves.iter_mut().find(|k| k.id == line).map(|k| &mut k.shape) { if *a == p { *a = new } else { *b = new } }
        }
        // counter-clockwise around the middle
        let turn = |q: u32| { let d = self.at(q).unwrap_or(at) - self.at(c).unwrap_or(at); d };
        let (x, y) = (turn(a), turn(b));
        let arc = self.curve(if x.x * y.y - x.y * y.x > 0.0 { Shape::Arc { center: c, from: a, to: b } } else { Shape::Arc { center: c, from: b, to: a } });
        for line in [l, m] { self.say(Rule::Touching { a: line, b: arc }); }
        for curve in [l, m] { self.say(Rule::On { p, curve }); }
        self.say(Rule::Radius { curve: arc, value: radius.into() });
        Some(arc)
    }

    /// The outline a curve belongs to: on from both ends as long as exactly one other curve goes on, in order, with the way
    /// each one is passed (true: as it is stored). The last value: it comes back to its beginning.
    pub fn chain(&self, curve: u32) -> (Vec<(u32, bool)>, bool) {
        let Some((start, end)) = self.ends(curve) else { return (vec![(curve, true)], true) };
        let next = |p: u32, not: u32| {
            let mut at = self.curves.iter().filter(|c| c.id != not && !c.help && self.ends(c.id).is_some_and(|(a, b)| a == p || b == p));
            let c = at.next()?;
            if at.next().is_some() { return None }
            let (a, b) = self.ends(c.id)?;
            Some((c.id, a == p, if a == p { b } else { a }))
        };
        let mut all = vec![(curve, true)];
        let (mut p, mut last) = (end, curve);
        while let Some((c, forward, q)) = next(p, last) {
            if c == curve { return (all, true) }
            all.push((c, forward));
            (p, last) = (q, c);
            if all.len() > self.curves.len() { break }
        }
        let (mut p, mut last) = (start, curve);
        while let Some((c, forward, q)) = next(p, last) {
            if all.iter().any(|x| x.0 == c) { break }
            all.insert(0, (c, !forward));
            (p, last) = (q, c);
        }
        (all, false)
    }
    /// Which way a curve goes at one of its ends when it is passed like this.
    fn way(&self, curve: u32, forward: bool, at_start: bool) -> Option<Vec2> {
        let d = match self.shape(curve)? {
            Shape::Line { a, b } => self.at(b)? - self.at(a)?,
            Shape::Arc { center, from, to } => left(self.at(if forward == at_start { from } else { to })? - self.at(center)?),
            Shape::Circle { .. } => return None,
        };
        Some(unit(d) * if forward { 1.0 } else { -1.0 })
    }
    /// A copy of the whole outline at this distance, to its left when that is positive. Its distance is one size. Gives the
    /// new curves, or nothing when there is no room for it.
    pub fn beside(&mut self, curve: u32, distance: f64) -> Option<(Vec<u32>, u32)> {
        let (chain, closed) = self.chain(curve);
        let sign = if distance > 0.0 { 1i8 } else { -1 };
        let mut new: HashMap<u32, u32> = HashMap::new();
        if !chain.iter().any(|c| self.ends(c.0).is_none()) {
            for (k, (c, forward)) in chain.iter().enumerate() {
                let (a, b) = self.ends(*c)?;
                let (first, last) = if *forward { (a, b) } else { (b, a) };
                let before = if k > 0 { Some(chain[k - 1]) } else if closed { chain.last().copied() } else { None };
                let into = before.and_then(|(b, f)| self.way(b, f, false));
                let on = self.way(*c, *forward, true)?;
                let (m, n) = (left(into.unwrap_or(on)), left(on));
                let p = self.at(first)? + (m + n) * (distance / (1.0 + m.dot(n)).max(0.05));
                let id = self.point(p.x, p.y);
                new.insert(first, id);
                if k + 1 == chain.len() && !closed {
                    let p = self.at(last)? + left(self.way(*c, *forward, false)?) * distance;
                    let id = self.point(p.x, p.y);
                    new.insert(last, id);
                }
            }
        }
        let (mut made, mut pairs) = (Vec::new(), Vec::new());
        for (c, forward) in &chain {
            let way = if *forward { sign } else { -sign };
            let (shape, side) = match self.shape(*c)? {
                Shape::Line { a, b } => (Shape::Line { a: new[&a], b: new[&b] }, way),
                // around its middle a curve goes to the left: what lies there is smaller
                Shape::Arc { center, from, to } => (Shape::Arc { center, from: new[&from], to: new[&to] }, -way),
                Shape::Circle { center, radius } => (Shape::Circle { center, radius: radius - f64::from(sign) * distance.abs() }, -sign),
            };
            if side < 0 && self.radius(*c).is_some_and(|r| r <= distance.abs() + 0.05) { return None }
            let id = self.curve(shape);
            made.push(id);
            pairs.push(Beside { of: *c, copy: id, side });
        }
        let rule = self.say(Rule::Offset { pairs, value: distance.abs().into() });
        Some((made, rule))
    }

    /// Mirrored copies of curves on the other side of a line. What lies on the line is shared.
    pub fn mirrored(&mut self, curves: &[u32], line: u32) -> Option<Vec<u32>> {
        let Shape::Line { a, b } = self.shape(line)? else { return None };
        let (o, d) = (self.at(a)?, unit(self.at(b)? - self.at(a)?));
        let flip = |p: Vec2| { let v = p - o; o + d * (2.0 * v.dot(d)) - v };
        let mut new: HashMap<u32, u32> = HashMap::new();
        let mut made = Vec::new();
        for c in curves.iter().filter(|c| **c != line) {
            let shape = self.shape(*c)?;
            let points = self.curves.iter().find(|x| x.id == *c)?.points();
            for p in points {
                if new.contains_key(&p) { continue }
                let at = self.at(p)?;
                let q = flip(at);
                let id = if (q - at).length() < 1e-6 { p } else { let q = self.point(q.x, q.y); self.say(Rule::Mirrored { p, q, line }); q };
                new.insert(p, id);
            }
            let id = self.curve(match shape {
                Shape::Line { a, b } => Shape::Line { a: new[&a], b: new[&b] },
                Shape::Circle { center, radius } => Shape::Circle { center: new[&center], radius },
                Shape::Arc { center, from, to } => Shape::Arc { center: new[&center], from: new[&to], to: new[&from] },
            });
            if let Shape::Circle { .. } = shape { self.say(Rule::Equal { a: *c, b: id }); }
            made.push(id);
        }
        // a line on the mirror line would lie on itself
        let twice: Vec<u32> = made.iter().copied().filter(|m| self.ends(*m).is_some_and(|e| curves.iter().any(|c| self.ends(*c).is_some_and(|f| f == e || (f.1, f.0) == e) && self.is_line(*c)))).collect();
        self.remove(&twice);
        made.retain(|m| !twice.contains(m));
        (!made.is_empty()).then_some(made)
    }

    /// The rules and sizes that fit to what is picked: a name for `rule_for`, and what people read.
    pub fn offers(&self, picks: &[Pick]) -> Vec<(&'static str, &'static str)> {
        let points: Vec<u32> = picks.iter().filter_map(|p| if let Pick::Point(p) = p { Some(*p) } else { None }).collect();
        let curves: Vec<u32> = picks.iter().filter_map(|p| if let Pick::Curve(c) = p { Some(*c) } else { None }).collect();
        let (lines, rounds): (Vec<u32>, Vec<u32>) = curves.iter().partition(|c| self.is_line(**c));
        let mut all = match (points.len(), lines.len(), rounds.len()) {
            (0, 1, 0) => vec![("level", "Level"), ("upright", "Upright"), ("fixed", "Keep in place")],
            (0, 2, 0) => vec![("parallel", "Parallel"), ("square", "At a right angle"), ("equal", "Equally long"), ("angle", "Angle"), ("apart", "Distance")],
            (0, 1, 1) => vec![("touching", "Touching"), ("apart", "Distance")],
            (0, 0, 2) => vec![("equal", "Equally large"), ("touching", "Touching"), ("center", "Same middle"), ("apart", "Distance")],
            (0, 0, 1) => vec![("fixed", "Keep in place")],
            (1, 0, 0) => vec![("fixed", "Keep in place")],
            (2, 0, 0) => vec![("distance", "Distance"), ("across", "Distance across"), ("up", "Distance up"), ("join", "Join")],
            (1, 1, 0) => vec![("on", "On the line"), ("middle", "In its middle"), ("apart", "Distance")],
            (1, 0, 1) => vec![("on", "On the circle"), ("apart", "Distance")],
            (2, 1, 0) => vec![("mirrored", "Mirrored")],
            _ => vec![],
        };
        if curves.len() > 1 && points.is_empty() && matches!(picks.last(), Some(Pick::Curve(c)) if self.is_line(*c)) { all.push(("mirror", "Mirror at the last line")) }
        all
    }
    /// The rule behind such a name. A size begins with what it is now.
    pub fn rule_for(&self, name: &str, picks: &[Pick]) -> Vec<Rule> {
        let points: Vec<u32> = picks.iter().filter_map(|p| if let Pick::Point(p) = p { Some(*p) } else { None }).collect();
        let curves: Vec<u32> = picks.iter().filter_map(|p| if let Pick::Curve(c) = p { Some(*c) } else { None }).collect();
        let round = |v: f64| -> crate::design::Num { ((v * 1e4).round() / 1e4).into() };
        let at = |p: u32| self.at(p).unwrap_or(vec2(0.0, 0.0));
        let far = |p: u32, l: u32| self.foot(l, at(p)).map_or(0.0, |f| (f - at(p)).length());
        let fixed = |p: u32| Rule::Fixed { p, at: [at(p).x, at(p).y] };
        match (name, &points[..], &curves[..]) {
            ("level", _, [line]) => vec![Rule::Level { line: *line }],
            ("upright", _, [line]) => vec![Rule::Upright { line: *line }],
            ("fixed", [p], []) => vec![fixed(*p)],
            ("fixed", [], [c]) => match self.ends(*c) { Some((a, b)) if self.is_line(*c) => vec![fixed(a), fixed(b)], _ => self.center(*c).map(fixed).into_iter().collect() },
            ("parallel", _, [a, b]) => vec![Rule::Parallel { a: *a, b: *b }],
            ("square", _, [a, b]) => vec![Rule::Square { a: *a, b: *b }],
            ("equal", _, [a, b]) => vec![Rule::Equal { a: *a, b: *b }],
            ("touching", _, [a, b]) => vec![Rule::Touching { a: *a, b: *b }],
            ("angle", _, [a, b]) => {
                let (Some((p, q)), Some((r, s))) = (self.ends(*a), self.ends(*b)) else { return vec![] };
                let (u, v) = (at(q) - at(p), at(s) - at(r));
                let turn = (u.x * v.y - u.y * v.x).atan2(u.dot(v)).to_degrees();
                vec![if turn >= 0.0 { Rule::Angle { a: *a, b: *b, value: round(turn) } } else { Rule::Angle { a: *b, b: *a, value: round(-turn) } }]
            }
            ("on", [p], [curve]) => vec![Rule::On { p: *p, curve: *curve }],
            ("middle", [p], [line]) => vec![Rule::Middle { p: *p, line: *line }],
            ("mirrored", [p, q], [line]) => vec![Rule::Mirrored { p: *p, q: *q, line: *line }],
            ("distance", [p, q], _) => vec![Rule::Distance { p: *p, q: *q, value: round((at(*q) - at(*p)).length()) }],
            ("across", [p, q], _) => { let d = at(*q).x - at(*p).x; let (p, q) = if d < 0.0 { (*q, *p) } else { (*p, *q) }; vec![Rule::Across { p, q, value: round(d.abs()) }] }
            ("up", [p, q], _) => { let d = at(*q).y - at(*p).y; let (p, q) = if d < 0.0 { (*q, *p) } else { (*p, *q) }; vec![Rule::Up { p, q, value: round(d.abs()) }] }
            // from a line: straight across; between round things: from middle to middle
            ("apart", ps, cs) => {
                let mut lines = cs.iter().copied().filter(|c| self.is_line(*c));
                let line = lines.next();
                let second = lines.next();
                let mut ends: Vec<u32> = ps.iter().copied().chain(cs.iter().filter_map(|c| self.center(*c))).collect();
                match (line, second) {
                    // parallel at once, or the distance would hold at one end only
                    (Some(l), Some(m)) => self.ends(m).map(|(p, _)| vec![Rule::Parallel { a: l, b: m }, Rule::FromLine { p, line: l, value: round(far(p, l)) }]).unwrap_or_default(),
                    (Some(l), None) => ends.pop().map(|p| vec![Rule::FromLine { p, line: l, value: round(far(p, l)) }]).unwrap_or_default(),
                    _ => match ends[..] { [p, q] => vec![Rule::Distance { p, q, value: round((at(q) - at(p)).length()) }], _ => vec![] },
                }
            }
            _ => vec![],
        }
    }
    /// What a rule is called in the list of rules.
    pub fn name_of(rule: &Rule) -> &'static str {
        match rule {
            Rule::Level { .. } => "Level", Rule::Upright { .. } => "Upright", Rule::Parallel { .. } => "Parallel", Rule::Square { .. } => "At a right angle", Rule::Touching { .. } => "Touching",
            Rule::Equal { .. } => "Equal", Rule::On { .. } => "On the line", Rule::Middle { .. } => "In the middle", Rule::Mirrored { .. } => "Mirrored", Rule::Fixed { .. } => "Kept in place",
            Rule::Length { .. } => "Length", Rule::Distance { .. } | Rule::Across { .. } | Rule::Up { .. } | Rule::FromLine { .. } => "Distance", Rule::Radius { .. } => "Radius", Rule::Diameter { .. } => "Diameter",
            Rule::Angle { .. } => "Angle", Rule::Offset { .. } => "Beside",
        }
    }
}
