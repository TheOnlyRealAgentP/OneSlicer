//! Outlines in the plane, and how they become clean loops.
//!
//! Anything is allowed: loops in any order and direction, crossing and overlapping loops (letters of many fonts do that),
//! doubled lines, loops that touch. What counts is the area that the rule calls inside. Lines that touch or cross are split
//! there, points closer than the tolerance are drawn together, and then only the border of the area is kept. Loops that
//! touch in a point stay separate loops with a corner of their own there, so a solid made from them is manifold.

use super::Detail;
use crate::cdt::{Cdt, Flaw, Side};
use crate::curve::Curve2;
use crate::error::{Error, Result};
use crate::geom::{Vec2, Vec3, vec2, vec3};
use crate::job::Job;
use crate::par::Groups;
use std::collections::HashMap;

/// A closed outline: a start point and segments one after the other. The last one should end at the start; a gap of up to
/// 1/10,000 of the size of the outline is closed, a larger one is an error.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Path2 {
    pub start: Vec2,
    pub segments: Vec<Segment>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment {
    pub to: Vec2,
    pub kind: SegmentKind,
    /// Names the face that this segment makes. Without it: 2 + running number over all segments of the region.
    pub id: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SegmentKind {
    Line,
    /// Tangent of a quarter of the arc's angle, positive for a left turn; 1 is half a circle.
    Arc {
        bulge: f64,
    },
    Quad {
        c: Vec2,
    },
    Cubic {
        c1: Vec2,
        c2: Vec2,
    },
}

/// What is inside when loops overlap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FillRule {
    /// Inside, outside, inside ... at every line. Directions do not matter.
    #[default]
    EvenOdd,
    /// Everything that is wound around more often in one direction than in the other. For letters.
    NonZero,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Region {
    pub paths: Vec<Path2>,
    pub rule: FillRule,
}

impl Path2 {
    pub fn new(start: Vec2) -> Path2 {
        Path2 { start, segments: Vec::new() }
    }
    pub fn to(mut self, to: Vec2, kind: SegmentKind) -> Path2 {
        self.segments.push(Segment { to, kind, id: None });
        self
    }
    pub fn line(self, to: Vec2) -> Path2 {
        self.to(to, SegmentKind::Line)
    }
    pub fn arc(self, to: Vec2, bulge: f64) -> Path2 {
        self.to(to, SegmentKind::Arc { bulge })
    }
    /// Gives the last segment its name.
    pub fn id(mut self, id: u32) -> Path2 {
        if let Some(s) = self.segments.last_mut() {
            s.id = Some(id);
        }
        self
    }
    pub fn polygon(points: &[Vec2]) -> Path2 {
        let Some(&first) = points.first() else { return Path2::default() };
        points[1..].iter().chain([&first]).fold(Path2::new(first), |p, &q| p.line(q))
    }
    pub fn rectangle(min: Vec2, max: Vec2) -> Path2 {
        Path2::polygon(&[min, vec2(max.x, min.y), max, vec2(min.x, max.y)])
    }
    /// Two half circles; both get the same id, so they make one face.
    pub fn circle(center: Vec2, radius: f64) -> Path2 {
        let (a, b) = (center + vec2(radius, 0.0), center - vec2(radius, 0.0));
        Path2::new(a).arc(b, 1.0).arc(a, 1.0)
    }
}

impl Region {
    pub fn new(paths: Vec<Path2>) -> Region {
        Region { paths, rule: FillRule::EvenOdd }
    }
}

/// One straight piece of a clean loop. It starts at its corner and ends at the corner of `next`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Piece {
    pub at: Vec2,
    /// Position in `Clean::curves`.
    pub curve: u32,
    pub next: u32,
    pub prev: u32,
}

/// Clean loops, the inside to the left of every piece. Corner i is the start of piece i.
#[derive(Clone, Debug, Default)]
pub(crate) struct Clean {
    pub pieces: Vec<Piece>,
    /// Triangles that fill the area, counter-clockwise.
    pub tris: Vec<[u32; 3]>,
    /// The exact curves, turned so that they run along the loops, and their names.
    pub curves: Vec<(Curve2, u32)>,
}

#[derive(Clone, Copy)]
struct Line {
    from: u32,
    to: u32,
    /// Position in the list of all segments.
    curve: u32,
}

/// The border of the area as sides (from, to, line, does the line run the same way); `next[i]` follows side i around the inside.
struct Border {
    sides: Vec<(u32, u32, u32, bool)>,
    next: Vec<u32>,
    tris: Vec<[u32; 3]>,
}

fn border(cdt: &mut Cdt, inside: impl Fn(i32) -> bool, starts: impl Fn(u32) -> u32) -> Border {
    const NONE: u32 = u32::MAX;
    let tris = cdt.triangles();
    let mut number = vec![[NONE; 3]; tris.len()];
    let mut across: HashMap<(u32, u32), (u32, u8)> = HashMap::new();
    let mut sides = Vec::new();
    let mut at = Vec::new();
    for (t, x) in tris.iter().enumerate() {
        if !inside(x.wind) {
            continue;
        }
        for i in 0..3 {
            let (a, b) = (x.corners[i], x.corners[(i + 1) % 3]);
            if let Side::Line(net, line) = x.sides[i] {
                if inside(x.wind - net) {
                    across.insert((a, b), (t as u32, i as u8));
                } else {
                    number[t][i] = sides.len() as u32;
                    sides.push((a, b, line, starts(line) == a));
                    at.push((t as u32, i));
                }
            }
        }
    }
    // Around each corner through the inside: from a side that starts there to the one that ends there. All triangles on the
    // way belong to that corner of the loop.
    let mut next = vec![NONE; sides.len()];
    let mut corner = vec![[NONE; 3]; tris.len()];
    for s in 0..sides.len() {
        let (mut t, mut i) = at[s];
        for _ in 0..3 * tris.len() {
            corner[t as usize][i] = s as u32;
            let p = (i + 2) % 3;
            if number[t as usize][p] != NONE {
                next[number[t as usize][p] as usize] = s as u32;
                break;
            }
            let x = &tris[t as usize];
            (t, i) = match x.sides[p] {
                Side::Inner(u, k) => (u, k as usize),
                Side::Line(..) => match across.get(&(x.corners[i], x.corners[p])) {
                    Some(&(u, k)) => (u, k as usize),
                    None => break,
                },
            };
        }
    }
    let tris = (0..tris.len()).filter(|&t| inside(tris[t].wind)).map(|t| corner[t]).collect();
    Border { sides, next, tris }
}

/// Splits and joins until the lines only meet at their ends.
fn untangle(points: &mut Vec<Vec2>, lines: &mut Vec<Line>, tol: f64, cdt: &mut Cdt, job: &Job) -> Result<()> {
    let mut group = Groups::new(points.len());
    let mut flaws = Vec::new();
    let most = 64 * (lines.len() + 64);
    for _ in 0..60 {
        job.check()?;
        // Only points in use, only lines with a length.
        for l in lines.iter_mut() {
            (l.from, l.to) = (group.find(l.from), group.find(l.to));
        }
        lines.retain(|l| l.from != l.to);
        let mut used: Vec<u32> = lines.iter().flat_map(|l| [l.from, l.to]).collect();
        used.sort_unstable();
        used.dedup();
        let find = |v: u32| used.binary_search(&v).unwrap_or(0) as u32;
        let flat: Vec<Vec2> = used.iter().map(|&v| points[v as usize]).collect();
        let ends: Vec<(u32, u32)> = lines.iter().map(|l| (find(l.from), find(l.to))).collect();
        if cdt.run(&flat, &ends, tol, &mut flaws) {
            *points = flat;
            for (l, e) in lines.iter_mut().zip(ends) {
                (l.from, l.to) = e;
            }
            return Ok(());
        }
        let mut cut: Vec<(u32, u32)> = Vec::new();
        for f in &flaws {
            match *f {
                Flaw::Same(a, b) => {
                    // The lowest place wins, whatever the order of the input.
                    let (a, b) = (group.find(used[a as usize]), group.find(used[b as usize]));
                    let (p, q) = (points[a as usize], points[b as usize]);
                    let low = if (q.x, q.y) < (p.x, p.y) { q } else { p };
                    group.join(a, b);
                    points[group.find(a) as usize] = low;
                }
                Flaw::On { line, point } => cut.push((line, used[point as usize])),
                // Loops are closed when they come here, and splitting keeps them so.
                Flaw::Open(_) => return Err(Error::internal("an outline came open")),
                Flaw::Cross(i, j) => {
                    let e = |k: u32| (points[lines[k as usize].from as usize], points[lines[k as usize].to as usize]);
                    let ((a, b), (c, d)) = (e(i), e(j));
                    let (x, y) = ((d - c).cross(a - c), (d - c).cross(b - c));
                    let t = if x != y { (x / (x - y)).clamp(0.0, 1.0) } else { 0.5 };
                    points.push(a.lerp(b, t));
                    group.grow(points.len());
                    cut.extend([(i, points.len() as u32 - 1), (j, points.len() as u32 - 1)]);
                }
            }
        }
        // Several cuts on one line: in order along it.
        let place = |&(l, p): &(u32, u32)| {
            let (a, b) = (points[lines[l as usize].from as usize], points[lines[l as usize].to as usize]);
            (points[p as usize] - a).dot(b - a) / (b - a).length2()
        };
        let mut cuts: Vec<(u32, f64, u32)> =
            cut.iter().map(|c| (c.0, place(c), c.1)).filter(|c| c.1 > 0.0 && c.1 < 1.0).collect();
        cuts.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
        for c in cuts.chunk_by(|a, b| a.0 == b.0) {
            let l = lines[c[0].0 as usize];
            lines[c[0].0 as usize].to = c[0].2;
            for (k, x) in c.iter().enumerate() {
                lines.push(Line { from: x.2, to: c.get(k + 1).map_or(l.to, |n| n.2), curve: l.curve });
            }
        }
        if lines.len() > most {
            break;
        }
    }
    Err(Error::internal("the outline does not settle"))
}

impl Region {
    /// Exact curves of all segments with their names, in the order given.
    fn curves(&self) -> Result<Vec<(Curve2, u32, Vec2, Vec2)>> {
        let mut out = Vec::new();
        let mut n = 2;
        for p in &self.paths {
            let far = |v: Vec2| !(v.is_finite() && v.x.abs() <= crate::FARTHEST && v.y.abs() <= crate::FARTHEST);
            let mut at = p.start;
            let (mut lo, mut hi) = (at, at);
            for s in &p.segments {
                let ok = match s.kind {
                    SegmentKind::Line => true,
                    SegmentKind::Arc { bulge } => bulge.is_finite() && bulge.abs() < 1e6,
                    SegmentKind::Quad { c } => !far(c),
                    SegmentKind::Cubic { c1, c2 } => !far(c1) && !far(c2),
                };
                if !ok || far(s.to) || far(at) {
                    return Err(Error::bad("a number in the outline makes no sense"));
                }
                (lo, hi) = (vec2(lo.x.min(s.to.x), lo.y.min(s.to.y)), vec2(hi.x.max(s.to.x), hi.y.max(s.to.y)));
                let c = match s.kind {
                    SegmentKind::Line => Curve2::Line { a: at, b: s.to },
                    SegmentKind::Arc { bulge } => Curve2::arc(at, s.to, bulge),
                    SegmentKind::Quad { c } => Curve2::Quad { a: at, c, b: s.to },
                    SegmentKind::Cubic { c1, c2 } => Curve2::Cubic { a: at, c1, c2, b: s.to },
                };
                out.push((c, s.id.unwrap_or(n), at, s.to));
                n += 1;
                at = s.to;
            }
            let gap = (at - p.start).length();
            if gap > 0.0 {
                if gap > 1e-4 * (hi - lo).length() {
                    return Err(Error::bad(format!("the outline is open by {gap} mm")).at(vec3(at.x, at.y, 0.0)).number(gap));
                }
                out.push((Curve2::Line { a: at, b: p.start }, n, at, p.start));
            }
        }
        Ok(out)
    }

    /// Clean loops for this fineness. `reach`: how far the solid will reach at least; its tolerance depends on that.
    pub(crate) fn clean(&self, detail: Detail, reach: f64, job: &Job) -> Result<Clean> {
        detail.check()?;
        let curves = self.curves()?;
        let mut points: Vec<Vec2> = Vec::new();
        let mut lines: Vec<Line> = Vec::new();
        for (i, (c, _, a, b)) in curves.iter().enumerate() {
            let steps = match *c {
                Curve2::Arc { radius, sweep, .. } => {
                    // As many as a full circle would get for this share, so that circles from arcs and cylinders agree.
                    let n = (detail.around(radius) as f64 * sweep.abs() / std::f64::consts::TAU - 1e-9).ceil().max(1.0) as usize;
                    (0..=n).map(|k| k as f64 / n as f64).collect()
                }
                _ => c.steps(detail.height, detail.angle, 4096),
            };
            job.triangles(points.len() + steps.len())?;
            points.push(*a);
            for w in steps.windows(2) {
                points.push(if w[1] == 1.0 { *b } else { c.at(w[1]) });
                let k = points.len() as u32;
                lines.push(Line { from: k - 2, to: k - 1, curve: i as u32 });
            }
            job.check()?;
        }
        let reach = points.iter().fold(reach, |r, p| r.max(p.x.abs()).max(p.y.abs()));
        let tol = reach * crate::GRAIN;
        let mut cdt = Cdt::new();
        let nothing = || Error::bad("the outline has no area");
        if lines.is_empty() {
            return Err(nothing());
        }
        untangle(&mut points, &mut lines, tol, &mut cdt, job)?;
        let rule = self.rule;
        let b = border(&mut cdt, |w| if rule == FillRule::EvenOdd { w % 2 != 0 } else { w != 0 }, |l| lines[l as usize].from);
        if b.sides.is_empty() || b.next.contains(&u32::MAX) {
            return Err(nothing());
        }
        // Points left in the middle of a straight segment, where something was cut away.
        let mut uses = vec![0u8; points.len()];
        for s in &b.sides {
            uses[s.0 as usize] = uses[s.0 as usize].saturating_add(1);
        }
        let mut gone = vec![false; b.sides.len()];
        let mut done = vec![false; b.sides.len()];
        let mut chains: Vec<(u32, u32, u32, bool)> = Vec::with_capacity(b.sides.len());
        let same = |s: usize, n: usize| {
            let (x, y) = (b.sides[s], b.sides[n]);
            let (cx, cy) = (lines[x.2 as usize].curve, lines[y.2 as usize].curve);
            cx == cy && x.3 == y.3 && uses[y.0 as usize] == 1 && matches!(curves[cx as usize].0, Curve2::Line { .. })
        };
        for (s, &n) in b.next.iter().enumerate() {
            gone[n as usize] = same(s, n as usize);
        }
        for s in 0..b.sides.len() {
            if gone[s] || done[s] {
                continue;
            }
            let mut e = s;
            while !done[e] {
                done[e] = true;
                let x = b.sides[e];
                let mut to = x.1;
                let mut n = b.next[e] as usize;
                while gone[n] && n != e {
                    to = b.sides[n].1;
                    n = b.next[n] as usize;
                }
                chains.push((x.0, to, x.2, x.3));
                e = n;
            }
        }
        // Once more with the clean lines alone: gives the triangles, and a corner for every loop where loops touch.
        let ends: Vec<Line> =
            chains.iter().map(|c| Line { from: c.0, to: c.1, curve: lines[c.2 as usize].curve * 2 + !c.3 as u32 }).collect();
        let mut ends = ends;
        untangle(&mut points, &mut ends, tol, &mut cdt, job)?;
        let b = border(&mut cdt, |w| w > 0, |l| ends[l as usize].from);
        if b.sides.is_empty() || b.next.contains(&u32::MAX) || b.tris.iter().flatten().any(|&c| c == u32::MAX) {
            return Err(nothing());
        }
        // Curves in the order of the input, turned so that they run along the loops.
        let key = |s: &(u32, u32, u32, bool)| ends[s.2 as usize].curve ^ !s.3 as u32;
        let mut keys: Vec<u32> = b.sides.iter().map(key).collect();
        keys.sort_unstable();
        keys.dedup();
        let turned = |k: u32| {
            let c = &curves[k as usize / 2];
            (if k % 2 == 1 { c.0.reversed() } else { c.0 }, c.1)
        };
        let used: Vec<(Curve2, u32)> = keys.iter().map(|&k| turned(k)).collect();
        let mut pieces: Vec<Piece> = b
            .sides
            .iter()
            .zip(&b.next)
            .map(|(s, &next)| Piece {
                at: points[s.0 as usize],
                curve: keys.binary_search(&key(s)).unwrap_or(0) as u32,
                next,
                prev: 0,
            })
            .collect();
        for i in 0..pieces.len() {
            let n = pieces[i].next as usize;
            pieces[n].prev = i as u32;
        }
        let mut c = Clean { pieces, tris: b.tris, curves: used };
        // Where outlines cross, the corner was found on the straight pieces. Its real place is where the curves meet.
        // Corners that would have to go far (curves that nearly run along each other) stay; if it does not work out, more stay.
        let mut meets = c.meets();
        // Loops that touch keep touching.
        let mut first: HashMap<(u64, u64), Vec2> = HashMap::new();
        for (q, p) in meets.iter_mut().zip(&c.pieces) {
            let f = *first.entry((p.at.x.to_bits(), p.at.y.to_bits())).or_insert(*q);
            *q = if (f - *q).length() < tol { f } else { p.at };
        }
        let mut exact: Vec<Vec2> =
            meets.iter().zip(&c.pieces).map(|(&q, p)| if (q - p.at).length() < 4.0 * detail.height { q } else { p.at }).collect();
        // Corners that get in each other's way there stay where they were.
        for _ in 0..12 {
            if !exact.iter().zip(&c.pieces).any(|(q, p)| (*q - p.at).length() > 0.01 * tol) {
                break;
            }
            // No piece may turn around.
            let turned: Vec<u32> = (0..c.pieces.len() as u32)
                .filter(|&i| {
                    let n = c.pieces[i as usize].next as usize;
                    (exact[n] - exact[i as usize]).dot(c.pieces[n].at - c.pieces[i as usize].at) <= 0.0
                })
                .flat_map(|i| [i, c.pieces[i as usize].next])
                .collect();
            let tried = if turned.is_empty() { c.try_fill(&exact, tol) } else { Err(turned) };
            match tried {
                Ok(tris) => {
                    c.pieces.iter_mut().zip(exact).for_each(|(p, q)| p.at = q);
                    c.tris = tris;
                    break;
                }
                Err(bad) => bad.iter().for_each(|&i| {
                    // All corners at that place, or touching loops would come apart.
                    let at = c.pieces[i as usize].at;
                    exact.iter_mut().zip(&c.pieces).filter(|(_, p)| p.at == at).for_each(|(q, p)| *q = p.at);
                }),
            }
        }
        Ok(c)
    }

    /// The area between exact outlines for a fineness, and whether it can be made at all. Mostly for previews and tests.
    pub fn area(&self, detail: Detail, job: &Job) -> Result<f64> {
        Ok(self.clean(detail, 0.0, job)?.area())
    }
}

impl Clean {
    /// For every corner the place where the curves on both sides of it really meet.
    fn meets(&self) -> Vec<Vec2> {
        self.pieces
            .iter()
            .map(|p| {
                let k = self.pieces[p.prev as usize].curve;
                let (x, y) = (&self.curves[k as usize].0, &self.curves[p.curve as usize].0);
                if k == p.curve { x.at(x.closest(p.at)) } else { meet(x, y, 0.0, p.at) }
            })
            .collect()
    }
    /// Cuts straight pieces so that none is longer than `most`.
    pub fn divide(&mut self, most: f64, tol: f64) {
        let before = self.clone();
        for i in 0..before.pieces.len() {
            let p = before.pieces[i];
            let to = before.pieces[p.next as usize].at;
            let n = ((to - p.at).length() / most).ceil().clamp(1.0, 256.0) as usize;
            if !matches!(self.curves[p.curve as usize].0, Curve2::Line { .. }) {
                continue;
            }
            for k in (1..n).rev() {
                // Between corner i and what follows it now.
                let new = self.pieces.len() as u32;
                let next = self.pieces[i].next;
                self.pieces.push(Piece { at: p.at.lerp(to, k as f64 / n as f64), curve: p.curve, next, prev: i as u32 });
                self.pieces[i].next = new;
                self.pieces[next as usize].prev = new;
            }
        }
        let at: Vec<Vec2> = self.pieces.iter().map(|p| p.at).collect();
        match self.fill(&at, tol) {
            Some(t) => self.tris = t,
            None => *self = before,
        }
    }
    pub fn area(&self) -> f64 {
        self.pieces.iter().map(|p| p.at.cross(self.pieces[p.next as usize].at) * 0.5).sum()
    }
    /// Fills loops with the same connections but other places. `None` if they cross or turn over.
    pub fn fill(&self, at: &[Vec2], tol: f64) -> Option<Vec<[u32; 3]>> {
        self.try_fill(at, tol).ok()
    }
    /// Like `fill`; the error names the corners that are in the way.
    fn try_fill(&self, at: &[Vec2], tol: f64) -> std::result::Result<Vec<[u32; 3]>, Vec<u32>> {
        // Corners that lie on top of each other are one point for the triangulation.
        let mut order: Vec<u32> = (0..at.len() as u32).collect();
        order.sort_by(|&a, &b| {
            (at[a as usize].x, at[a as usize].y)
                .partial_cmp(&(at[b as usize].x, at[b as usize].y))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let mut points: Vec<Vec2> = Vec::new();
        let mut of = vec![0; at.len()];
        for c in order {
            if points.last() != Some(&at[c as usize]) {
                points.push(at[c as usize]);
            }
            of[c as usize] = points.len() as u32 - 1;
        }
        let lines: Vec<(u32, u32)> = self.pieces.iter().enumerate().map(|(i, p)| (of[i], of[p.next as usize])).collect();
        let mut cdt = Cdt::new();
        let mut flaws = Vec::new();
        if !cdt.run(&points, &lines, tol, &mut flaws) {
            let ends = |l: u32| [l, self.pieces[l as usize].next];
            let mut bad = vec![false; points.len()];
            for f in &flaws {
                let (a, b) = match *f {
                    Flaw::Same(a, b) => ([a, a], [b, b]),
                    Flaw::On { line, point } => (ends(line).map(|c| of[c as usize]), [point, point]),
                    Flaw::Cross(i, j) => (ends(i).map(|c| of[c as usize]), ends(j).map(|c| of[c as usize])),
                    Flaw::Open(p) => ([p, p], [p, p]),
                };
                a.iter().chain(&b).for_each(|&p| bad[p as usize] = true);
            }
            return Err((0..at.len() as u32).filter(|&c| bad[of[c as usize] as usize]).collect());
        }
        let b = border(&mut cdt, |w| w > 0, |l| lines[l as usize].0);
        let good = b.sides.len() == lines.len() && b.sides.iter().all(|s| s.3) && b.tris.iter().flatten().all(|&c| c != u32::MAX);
        // Where loops touch, the inside must still lie between the same sides.
        let swapped: Vec<u32> = (0..b.sides.len())
            .filter(|&s| b.next[s] == u32::MAX || b.sides[b.next[s] as usize].2 != self.pieces[b.sides[s].2 as usize].next)
            .flat_map(|s| [b.sides[s].2, self.pieces[b.sides[s].2 as usize].next])
            .collect();
        if good && !swapped.is_empty() {
            return Err(swapped);
        }
        if good {
            Ok(b.tris.iter().map(|t| t.map(|s| b.sides[s as usize].2)).collect())
        } else {
            Err((0..at.len() as u32).collect())
        }
    }
}

/// Where a curve runs when it is moved to its left by `by`: distance of p to the left of that, and the direction of left.
pub(crate) fn left_of(c: &Curve2, by: f64, p: Vec2) -> (f64, Vec2) {
    match *c {
        Curve2::Line { a, b } => {
            let n = (b - a).unit().left();
            ((p - a).dot(n) - by, n)
        }
        Curve2::Arc { center, radius, sweep, .. } => {
            let d = center - p;
            let l = d.length();
            let s = sweep.signum();
            (s * (radius - l) - by, d * (s / l.max(1e-300)))
        }
        _ => {
            let t = c.closest(p);
            let n = c.speed(t).unit().left();
            ((p - c.at(t)).dot(n) - by, n)
        }
    }
}

/// Where two curves, both moved to their left by `by`, meet near p.
pub(crate) fn meet(x: &Curve2, y: &Curve2, by: f64, p: Vec2) -> Vec2 {
    let mut q = p;
    // For lines the first step is exact.
    for _ in 0..8 {
        let ((f, n), (g, m)) = (left_of(x, by, q), left_of(y, by, q));
        let d = n.cross(m);
        if d.abs() < 1e-6 {
            break;
        }
        let s = vec2(g * n.y - f * m.y, f * m.x - g * n.x) * (1.0 / d);
        q += s;
        if s.length() < 1e-15 * (1.0 + q.length()) {
            break;
        }
    }
    q
}

pub(crate) fn lift(p: Vec2, z: f64) -> Vec3 {
    vec3(p.x, p.y, z)
}
