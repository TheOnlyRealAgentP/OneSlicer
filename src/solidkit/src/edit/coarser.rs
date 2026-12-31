//! Fewer triangles on the inside of a wall, which must not get thinner by it.
//!
//! Two neighboring corners are drawn into one that lies on the air side of all triangles around them. So every step adds small
//! tetrahedra to the wall and never takes one away. From a place in the old wall one still sees no more air than before, so the
//! new surface cannot lead through there, as long as it does not run through itself. So that is looked at each time half of the
//! triangles are gone; where it has happened, the last steps are taken back and that place stays as it is.
//!
//! After P. Sander, X. Gu, S. Gortler, H. Hoppe, J. Snyder, "Silhouette clipping", 2000 (progressive hulls).

use crate::body::prev;
use crate::error::Result;
use crate::geom::{Box3, Vec3};
use crate::job::{Job, Stage};
use crate::mend::Mend;
use rayon::prelude::*;

/// Height over length: new triangles are not more slender than this, unless old ones were.
const SLENDER: f64 = 0.03;
/// No corner gets more neighbors than this.
const NEIGHBORS: usize = 12;

/// How much thicker the wall may get by it, on average around a corner.
pub(super) struct Limit {
    pub all: f64,
    /// Where the inside follows a dent or an edge.
    pub dents: f64,
}

#[derive(Clone, Copy)]
struct Step {
    /// The side whose start goes.
    side: u32,
    to: Vec3,
    added: f32,
}

/// A closed surface around air, seen from outside of it, on its way to fewer triangles.
#[derive(Clone)]
struct Coarser {
    m: Mend,
    /// Corners that are gone stay in the list.
    pos: Vec<Vec3>,
    /// How much thicker the wall is already.
    added: Vec<f32>,
    plan: Vec<Plan>,
    /// The pass in which something last changed at a corner.
    round: Vec<u8>,
    /// Corners that are left and may go.
    list: Vec<u32>,
    pass: u8,
    left: usize,
    done: bool,
}

/// Is a place that lies this deep in the air still in it, and not beyond?
pub(super) type Free<'a> = dyn Fn(Vec3, f64) -> bool + Sync + 'a;

/// What is known about a corner.
#[derive(Clone, Copy)]
enum Plan {
    /// Something around it has changed.
    New,
    /// There is no way.
    None,
    /// It stays.
    Stays,
    /// The way, and by how much thicker walls it is allowed.
    Some(Step, f32),
}

/// In the first passes the limit rises; there most of the triangles go.
const RISING: u8 = 8;
const PASSES: u8 = 60;
/// So often a place that runs through itself is tried again, with more and more around it left as it is.
const TRIES: i32 = 8;

/// Takes triangles out as long as it is worth it. `look` makes the result from corners (some unused) and triangles, and finds
/// the triangles that run through others. `near`: so far around those all stays at first.
#[allow(clippy::too_many_arguments)]
pub(super) fn coarser<T>(
    pos: Vec<Vec3>,
    tri: Vec<[u32; 3]>,
    twin: Vec<u32>,
    limit: &Limit,
    free: &Free,
    near: f64,
    look: impl Fn(&[Vec3], &[[u32; 3]]) -> Result<(T, Vec<u32>)>,
    job: &Job,
) -> Result<T> {
    let mut good = Coarser::new(pos, tri, twin);
    let (mut now, mut tries, mut passes) = (good.clone(), 0, 0);
    loop {
        let before = now.left;
        while !now.done && now.left * 2 > before {
            // How many passes it takes is not known, about 30.
            passes += 1;
            job.stage(Stage::Making, 0.95 - 0.45 * 0.93f32.powi(passes));
            now.next(limit, free, job)?;
        }
        job.check()?;
        let tri = now.triangles();
        let (made, bad) = look(&now.pos, &tri)?;
        if bad.is_empty() && now.done {
            return Ok(made);
        }
        drop(made);
        if bad.is_empty() {
            (good, tries) = (now.clone(), 0);
            continue;
        }
        if tries == TRIES {
            return Ok(look(&good.pos, &good.triangles())?.0);
        }
        let reach = near * 2f64.powi(tries);
        let around: Vec<Box3> =
            bad.iter().map(|&t| Box3::of(tri[t as usize].map(|v| now.pos[v as usize])).grown(reach)).collect();
        now = good.clone();
        now.stay(&around);
        good = now.clone();
        tries += 1;
    }
}

impl Coarser {
    fn new(pos: Vec<Vec3>, tri: Vec<[u32; 3]>, twin: Vec<u32>) -> Coarser {
        let (n, left) = (pos.len(), tri.len());
        let m = Mend::new(tri, twin, n);
        let list = (0..n as u32).filter(|&v| m.start[v as usize] != u32::MAX).collect();
        Coarser { m, pos, added: vec![0.0; n], plan: vec![Plan::New; n], round: vec![0; n], list, pass: 0, left, done: false }
    }

    /// The triangles that are left.
    fn triangles(&self) -> Vec<[u32; 3]> {
        self.m.tri.iter().zip(&self.m.dead).filter(|x| !*x.1).map(|x| *x.0).collect()
    }

    /// From now on corners in these boxes stay.
    fn stay(&mut self, around: &[Box3]) {
        for &v in &self.list {
            if around.iter().any(|b| b.contains(self.pos[v as usize])) {
                self.plan[v as usize] = Plan::Stays;
            }
        }
        self.list.retain(|&v| !matches!(self.plan[v as usize], Plan::Stays));
        for &u in &self.list {
            if let Plan::Some(s, _) = self.plan[u as usize]
                && matches!(self.plan[self.m.to(s.side) as usize], Plan::Stays)
            {
                self.plan[u as usize] = Plan::New;
            }
        }
    }

    /// One pass over all corners.
    fn next(&mut self, limit: &Limit, free: &Free, job: &Job) -> Result<()> {
        self.pass += 1;
        let pass = self.pass;
        let w = self;
        // What costs least goes first.
        let part = (pass as f32 / RISING as f32).min(1.0);
        // Only what has changed is planned again.
        let new: Vec<u32> = w.list.iter().copied().filter(|&u| matches!(w.plan[u as usize], Plan::New)).collect();
        let made: Vec<Vec<Plan>> = new
            .par_chunks(512)
            .map(|c| {
                job.check()?;
                Ok(c.iter().map(|&u| w.step(u, limit, free)).collect())
            })
            .collect::<Result<_>>()?;
        for (&u, p) in new.iter().zip(made.into_iter().flatten()) {
            w.plan[u as usize] = p;
        }
        let mut gone = 0;
        for i in 0..w.list.len() {
            if i % 2048 == 0 {
                job.check()?;
            }
            let u = w.list[i];
            let Plan::Some(s, need) = w.plan[u as usize] else { continue };
            if need > part || w.round[u as usize] == pass {
                continue;
            }
            let v = w.m.to(s.side);
            // The steps were all planned at the same time: what was near one of them must still be as it was.
            let same = |c: u32| w.m.fan(c).iter().all(|&h| w.round[w.m.to(h) as usize] != pass);
            if !same(u) || !same(v) || !w.m.can_collapse(s.side) {
                continue;
            }
            w.m.collapse(s.side);
            w.pos[v as usize] = s.to;
            w.added[v as usize] = s.added;
            (w.round[u as usize], w.round[v as usize]) = (pass, pass);
            // Around these corners something is new. Others only lose their plan if it leads to one of them.
            for h in w.m.fan(v) {
                let x = w.m.to(h);
                for c in [v, x] {
                    if !matches!(w.plan[c as usize], Plan::Stays) {
                        w.plan[c as usize] = Plan::New;
                    }
                }
                for g in w.m.fan(x) {
                    let y = w.m.to(g) as usize;
                    if let Plan::Some(s, _) = &w.plan[y]
                        && w.m.to(s.side) == x
                    {
                        w.plan[y] = Plan::New;
                    }
                }
            }
            gone += 1;
        }
        let before = w.list.len();
        w.left -= 2 * gone;
        w.list.retain(|&u| w.m.start[u as usize] != u32::MAX);
        w.done = pass == PASSES || part == 1.0 && gone * 40 <= before;
        Ok(())
    }

    fn step(&self, u: u32, limit: &Limit, free: &Free) -> Plan {
        let at = |v: u32| self.pos[v as usize];
        // Triangles around a corner without those at `skip`: the two other corners, and the normal times twice the area.
        let around = |c: u32, skip: u32, list: &mut Ring| -> usize {
            let start = self.m.start[c as usize];
            let (mut h, mut all) = (start, 0);
            let mut p = self.m.to(h);
            loop {
                let back = prev(h);
                let q = self.m.from(back);
                all += 1;
                if p != skip && q != skip {
                    if list.n == MOST {
                        return usize::MAX;
                    }
                    list.all[list.n] = (p, q, (at(p) - at(c)).cross(at(q) - at(c)));
                    list.n += 1;
                }
                h = self.m.twin[back as usize];
                p = q;
                if h == start || all > MOST {
                    return all;
                }
            }
        };
        let mut ring = Ring { all: [(0, 0, Vec3::ZERO); MOST], n: 0 };
        let count = around(u, u32::MAX, &mut ring);
        if count > MOST {
            return Plan::None;
        }
        let mine = ring.n;
        let sum = ring.all[..mine].iter().fold(Vec3::ZERO, |s, x| s + x.2);
        // Is this the bottom of a dent, or an inner edge? The ring lies higher, and not only a little.
        let way = sum.unit();
        let (mut high, mut wide) = (0.0, 0.0);
        for x in &ring.all[..mine] {
            let d = at(x.0) - at(u);
            high -= d.dot(way);
            wide += d.length();
        }
        let steep = (high / wide.max(1e-300) / 0.25).clamp(0.0, 1.0);
        let most = limit.all + (limit.dents - limit.all) * steep;
        let mut best: Option<(f64, Step)> = None;
        let start = self.m.start[u as usize];
        let mut h = start;
        loop {
            let side = h;
            h = self.m.twin[prev(h) as usize];
            let v = self.m.to(side);
            if matches!(self.plan[v as usize], Plan::Stays) {
                if h == start {
                    break;
                }
                continue;
            }
            ring.n = mine;
            let other = around(v, u, &mut ring);
            if other != usize::MAX && count + other <= NEIGHBORS + 4 {
                self.through(u, v, side, &ring.all[..ring.n], mine, most, free, &mut best);
            }
            if h == start {
                break;
            }
        }
        best.map_or(Plan::None, |b| Plan::Some(b.1, b.1.added / most as f32))
    }

    #[allow(clippy::too_many_arguments)]
    fn through(
        &self,
        u: u32,
        v: u32,
        side: u32,
        all: &[(u32, u32, Vec3)],
        mine: usize,
        most: f64,
        free: &Free,
        best: &mut Option<(f64, Step)>,
    ) {
        let at = |v: u32| self.pos[v as usize];
        // The triangles at the side are in the first part.
        let out = all.iter().fold(Vec3::ZERO, |s, x| s + x.2).unit();
        let area: f64 = all.iter().map(|x| x.2.length()).sum();
        if out == Vec3::ZERO || !all.iter().all(|x| x.2.dot(out) > 0.4 * x.2.length()) {
            return;
        }
        let long2 = |a: Vec3, b: Vec3, c: Vec3| (b - a).length2().max((c - a).length2()).max((b - c).length2());
        let worst = all.iter().enumerate().map(|(i, x)| {
            let c = if i < mine { u } else { v };
            x.2.length2() / long2(at(c), at(x.0), at(x.1)).powi(2).max(1e-300)
        });
        let stout = worst.fold(SLENDER * SLENDER, f64::min);
        let already = self.added[u as usize].max(self.added[v as usize]) as f64;
        for base in [at(v), at(u).lerp(at(v), 0.5), at(u)] {
            // Just so far into the air that it lies beyond all planes.
            let deep = all.iter().map(|x| x.2.dot(base - at(x.0)) / x.2.dot(out)).fold(f64::NEG_INFINITY, f64::max);
            let to = base - out * (deep + 1e-9 * area.sqrt());
            // Three times the volume over twice the area.
            let more = all.iter().map(|x| x.2.dot(at(x.0) - to)).sum::<f64>() / area / 3.0;
            if already + more > most || best.as_ref().is_some_and(|b| more >= b.0) {
                continue;
            }
            // The new triangles: not turned over, and not too slender, or at least not more so than the worst one was.
            let good = all.iter().filter(|x| x.0 != v && x.1 != v).all(|x| {
                let (p, q) = (at(x.0), at(x.1));
                let c = (p - to).cross(q - to);
                c.length2() > stout * long2(to, p, q).powi(2) && c.dot(x.2) > 0.5 * (c.length2() * x.2.length2()).sqrt()
            });
            if good && free(to, deep) {
                *best = Some((more, Step { side, to, added: (already + more) as f32 }));
            }
        }
    }
}

/// Triangles around two corners.
struct Ring {
    all: [(u32, u32, Vec3); MOST],
    n: usize,
}
const MOST: usize = 2 * NEIGHBORS;
