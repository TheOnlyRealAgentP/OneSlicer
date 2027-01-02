//! A closed surface that runs through itself becomes a solid: shell by shell, first each for itself, then all together. Joining
//! solids is quicker and surer than sorting out all crossings at once.

use super::arrange::{self, partners, separate};
use super::repair::Soup;
use super::{CRUMB, Repair, Report};
use crate::body::{Body, Patch, Raw};
use crate::bvh::Bvh;
use crate::combine::meet::through;
use crate::combine::{Op, combined, crumbs, joined};
use crate::{Box3, Error, ErrorKind, Job, Result, Solid, Vec3};

pub(super) struct Mender<'a> {
    pub patches: &'a [Patch],
    pub grain: f64,
    /// Of the whole model.
    pub size: f64,
    pub job: &'a Job,
}

/// Errors after which another attempt makes no sense.
pub(super) fn stop(e: &Error) -> bool {
    matches!(e.kind, ErrorKind::Canceled | ErrorKind::TimeUp | ErrorKind::TooLarge)
}

fn no(why: &str) -> Error {
    Error::new(ErrorKind::NotPossible, why)
}

/// A surface with a tree for questions about what is inside.
struct Inside {
    tree: Bvh,
    bounds: Box3,
    soup: Soup,
}

impl Inside {
    fn new(soup: Soup) -> Inside {
        Inside { tree: Bvh::new(&soup.pos, &soup.tri), bounds: Box3::of(soup.pos.iter().copied()), soup }
    }
    /// How often the surface goes around this point.
    fn winding(&self, p: Vec3) -> i32 {
        if !self.bounds.contains(p) {
            return 0;
        }
        let far = self.bounds.size().largest() + 1.0;
        let q = p + Vec3 { x: far, y: far * 0.0123, z: far * 0.0217 };
        let mut w = 0;
        self.along(p, q, |c| w += through(p, q, &c, 1));
        w
    }
    /// The triangles near a line, visited in short pieces, as the box around a slanted line is large.
    fn along(&self, p: Vec3, q: Vec3, mut f: impl FnMut([Vec3; 3])) {
        self.tree.near_box(&Box3::of([p, q]), |t| f(self.soup.tri[t as usize].map(|v| self.soup.pos[v as usize])));
    }
    /// Some points inside: halfway from a triangle to what is behind it, and close to its corners, as a few large triangles can
    /// have all their middles in one half of the shell. The first of each four is a middle.
    fn points(&self) -> Vec<Vec3> {
        let n = self.soup.tri.len();
        let far = self.bounds.size().length() + 1.0;
        let mut out = Vec::new();
        for t in (0..n).step_by(n.div_ceil(60)) {
            let [a, b, c] = self.soup.tri[t].map(|v| self.soup.pos[v as usize]);
            let (p, inward) = ((a + b + c) / 3.0, -(b - a).cross(c - a).unit());
            if inward == Vec3::ZERO {
                continue;
            }
            let mut first = f64::INFINITY;
            self.along(p, p + inward * far, |c| {
                let m = (c[1] - c[0]).cross(c[2] - c[0]);
                let d = (c[0] - p).dot(m) / inward.dot(m);
                if d > 1e-6 * far && d < first && through(p, p + inward * far, &c, 1) != 0 {
                    first = d;
                }
            });
            if first < far {
                let m = p + inward * (0.5 * first);
                out.push(m);
                out.extend([a, b, c].map(|v| v.lerp(m, 0.02)));
            }
        }
        out
    }
}

impl Mender<'_> {
    pub fn whole(&self, s: &Soup) -> Result<Body> {
        let (pos, tri, patch) = (s.pos.clone(), s.tri.clone(), s.patch.clone());
        let twin = partners(&pos, &tri)?;
        let mut raw = Raw { twin, pos, tri, patch, patches: self.patches.to_vec(), grain: self.grain, proven: 0, fresh: None };
        separate(&mut raw)?;
        Body::checked(raw)
    }

    /// Is the surface that of a solid already?
    fn simple(&self, s: &Soup) -> Result<Option<Body>> {
        match self.whole(s) {
            Ok(b) if arrange::is_simple(&b, self.job)? => Ok(Some(b)),
            Err(e) if stop(&e) => Err(e),
            _ => Ok(None),
        }
    }

    /// Cuts triangles that run through each other; with other tolerances if it does not work at first.
    fn skin(&self, s: &Soup, report: &mut Report) -> Result<Body> {
        let mut last = no("the crossings cannot be resolved");
        // The best answer that is not quite clean: how large the places are in which it is not.
        let mut best: Option<(f64, Body, usize, Vec<Box3>)> = None;
        for (by, back) in [(1.0, false), (4.0, false), (0.25, false), (32.0, false), (1.0, true)] {
            let tol = self.grain * by;
            match self.attempt(s, tol, back) {
                Ok((b, n, touched, mut left)) => {
                    left.extend(b.running_into(&touched).iter().map(|&t| Box3::of(b.corners(t))));
                    let left = places(left, 8.0 * tol);
                    let size = left.iter().map(|b| b.size().length() + self.grain).sum();
                    if best.as_ref().is_none_or(|x| size < x.0) {
                        best = Some((size, b, n, left));
                    }
                    if size == 0.0 {
                        break;
                    }
                }
                Err(e) if stop(&e) => return Err(e),
                Err(e) => last = no(&e.detail),
            }
        }
        let Some((_, b, n, left)) = best else { return Err(last) };
        report.add(Repair::CrossingsResolved, n.max(1));
        report.unresolved.extend(left);
        Ok(b)
    }

    /// The skin without flakes, the number of crossings, the triangles to look at again, and where the answer is in doubt.
    fn attempt(&self, s: &Soup, tol: f64, back: bool) -> Result<(Body, usize, Vec<u32>, Vec<Box3>)> {
        crate::watch::lap("");
        let a = arrange::skin(&s.pos, &s.tri, &s.patch, self.patches, tol, self.grain.max(tol), back, self.job)?;
        let b = Body::checked(a.raw)?;
        crate::watch::lap("skin: body");
        let Some(crumb) = crumbs(&b, CRUMB) else { return Ok((b, a.crossings, a.touched, a.doubt)) };
        let (raw, list) = b.some_shells(|v| !crumb[v as usize]);
        if list.is_empty() {
            return Err(no(arrange::NOTHING));
        }
        let touched = a.touched.iter().filter_map(|t| list.binary_search(t).ok()).map(|i| i as u32).collect();
        Ok((Body::checked(raw)?, a.crossings, touched, a.doubt))
    }

    /// The solids that these closed surfaces enclose. Those that run the other way are cavities. `crossed`: it is known that they run through themselves.
    fn solids(&self, list: Vec<Soup>, depth: u32, crossed: bool, report: &mut Report) -> Result<Vec<Solid>> {
        let (mut shells, mut holes) = (Vec::new(), Vec::new());
        for mut p in list {
            let volume = p.volume();
            if volume < 0.0 {
                p.turn();
                holes.push((-volume, p));
            } else {
                crate::watch::lap("solids: pieces");
                shells.push((volume, if crossed { None } else { self.simple(&p)? }, p));
                crate::watch::lap("solids: simple");
            }
        }
        shells.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut hollow = self.homes(&mut shells, holes)?;
        let mut out = Vec::with_capacity(shells.len());
        for ((volume, simple, mut p), holes) in shells.into_iter().zip(hollow.drain(..)) {
            self.job.check()?;
            let Some(b) = simple else {
                // Its cavities are sorted out with it: it can go around them more than once.
                for mut h in holes {
                    h.turn();
                    p.add(&h);
                }
                p.weld(&mut Report::default());
                match self.skin(&p, report) {
                    // Two shells that lie nearly on each other were one piece until now.
                    Ok(b) if depth < 3 && b.misplaced_shells().1 > 0 => {
                        let mut s = Soup { pos: b.pos.clone(), tri: b.tri.clone(), patch: b.patch.clone() };
                        s.weld(&mut Report::default());
                        out.extend(self.solids(s.pieces(), depth + 1, false, report)?);
                    }
                    Ok(b) => out.push(Solid::from_raw(b.raw())?),
                    Err(e) if stop(&e) => return Err(e),
                    // A crumpled bit that encloses nothing is no loss.
                    Err(e) if volume < 2e-5 * self.size * self.size * self.grain.max(1e-9) || e.detail == arrange::NOTHING => {}
                    Err(e) => return Err(e),
                }
                continue;
            };
            let mut s = Solid::from_raw(b.raw())?;
            if !holes.is_empty() {
                let mut all = Vec::new();
                for h in holes {
                    all.extend(if depth < 3 { self.solids(vec![h], depth + 1, false, report)? } else { Vec::new() });
                }
                s = combined(&s, &joined(&all, false, self.job)?.solid, Op::Cut, false, self.job)?.solid;
            }
            out.push(s);
        }
        Ok(out)
    }

    /// The cavities of each shell. A cavity belongs to the smallest shell around it. If a shell is there several times, so are
    /// its cavities; then each one gets its own, or the others would fill it again.
    fn homes(&self, shells: &mut [(f64, Option<Body>, Soup)], holes: Vec<(f64, Soup)>) -> Result<Vec<Vec<Soup>>> {
        let mut out: Vec<Vec<Inside>> = shells.iter().map(|_| Vec::new()).collect();
        if holes.is_empty() {
            return Ok(shells.iter().map(|_| Vec::new()).collect());
        }
        let around: Vec<Inside> = shells.iter_mut().map(|s| Inside::new(std::mem::replace(&mut s.2, Soup::default()))).collect();
        for (_, h) in holes {
            self.job.check()?;
            let h = Inside::new(h);
            let some = h.points();
            // Another shell can reach into the cavity: how much of it is outside counts first, then the size.
            let mut homes: Vec<(usize, usize)> = (0..around.len())
                .rev()
                .filter(|&k| around[k].bounds.touches(&h.bounds))
                .map(|k| (some.iter().filter(|p| around[k].winding(**p) < 1).count(), k))
                .filter(|x| x.0 < some.len())
                .collect();
            homes.sort_by_key(|x| x.0);
            let free = |k: usize| {
                let left = |p: Vec3| around[k].winding(p) - out[k].iter().map(|o: &Inside| o.winding(p)).sum::<i32>();
                // Only the middles: a copy moved by a little leaves the corners free.
                8 * some.iter().step_by(4).filter(|p| left(**p) > 0).count() > some.len()
            };
            let home = homes.iter().map(|x| x.1).find(|&k| free(k)).or(homes.first().map(|x| x.1));
            if let Some(k) = home {
                out[k].push(h);
            }
        }
        for (s, a) in shells.iter_mut().zip(around) {
            s.2 = a.soup;
        }
        Ok(out.into_iter().map(|h| h.into_iter().map(|h| h.soup).collect()).collect())
    }

    /// The whole way for a surface that is closed. `crossed`: as a whole it runs through itself.
    pub fn solid(&self, s: &Soup, crossed: bool, report: &mut Report) -> Result<Raw> {
        let list = s.pieces();
        let n = list.len();
        let before = report.count(Repair::CrossingsResolved);
        let all = joined(&self.solids(list, 0, crossed && n == 1, report)?, false, self.job)?.solid;
        if all.is_empty() {
            return Err(no(arrange::NOTHING));
        }
        if report.count(Repair::CrossingsResolved) == before {
            report.add(Repair::CrossingsResolved, 1);
        }
        let b = all.body();
        if n > 1 {
            // Shells that share a wall, but not to the last digit, can leave folds without thickness. Those are sorted out here.
            let runs = |b: &Body| b.running_into(&(0..b.tri.len() as u32).collect::<Vec<_>>()).len();
            let folds = runs(b);
            if folds > 0 {
                let mut s = Soup { pos: b.pos.clone(), tri: b.tri.clone(), patch: b.patch.clone() };
                let mut second = Report::default();
                s.weld(&mut second);
                match (Mender { patches: &b.patches, ..*self }).skin(&s, &mut second) {
                    Ok(b) if runs(&b) < folds => {
                        report.unresolved.append(&mut second.unresolved);
                        return Ok(b.raw());
                    }
                    Err(e) if stop(&e) => return Err(e),
                    _ => {}
                }
            }
        }
        Ok(b.raw())
    }
}

/// A solid whose surface lies on itself somewhere, as after a cut along a wall that is nearly the same: without the film, if
/// that can be had.
pub(crate) fn without_film(s: &Solid, job: &Job) -> Result<Option<Solid>> {
    let b = s.body();
    let m = Mender { patches: &b.patches, grain: b.tol(), size: b.bounds.0.size().length(), job };
    let mut soup = Soup { pos: b.pos.clone(), tri: b.tri.clone(), patch: b.patch.clone() };
    soup.weld(&mut Report::default());
    match m.skin(&soup, &mut Report::default()) {
        Ok(new) => {
            let clean =
                new.running_into(&(0..new.tri.len() as u32).collect::<Vec<_>>()).is_empty() && new.misplaced_shells().1 == 0;
            if clean { Solid::from_raw(new.raw()).map(Some) } else { Ok(None) }
        }
        Err(e) if stop(&e) => Err(e),
        Err(_) => Ok(None),
    }
}

/// What a closed surface goes around forward (once or more), and what it goes around backward, as two solids. Either can be empty.
pub(crate) fn regions(raw: &Raw, job: &Job) -> Result<[Solid; 2]> {
    let bounds = Box3::of(raw.pos.iter().copied());
    let grain = raw.grain.max(bounds.reach() * crate::GRAIN);
    let m = Mender { patches: &raw.patches, grain, size: bounds.size().length(), job };
    let mut s = Soup { pos: raw.pos.clone(), tri: raw.tri.clone(), patch: raw.patch.clone() };
    s.weld(&mut Report::default());
    // As it is: here a surface that runs backward is no cavity, but the other one of the two.
    let one = |s: &Soup| match m.skin(s, &mut Report::default()) {
        Ok(b) => Solid::from_raw(b.raw()),
        Err(e) if e.detail == arrange::NOTHING => Ok(Solid::empty()),
        Err(e) => Err(e),
    };
    let forward = one(&s)?;
    s.turn();
    Ok([forward, one(&s)?])
}

/// Boxes that touch are one place.
pub(super) fn places(boxes: Vec<Box3>, near: f64) -> Vec<Box3> {
    let mut all: Vec<Box3> = Vec::new();
    for mut b in boxes {
        while let Some(i) = all.iter().position(|x| x.grown(near).touches(&b)) {
            b = b.union(all.swap_remove(i));
        }
        all.push(b);
    }
    all
}
