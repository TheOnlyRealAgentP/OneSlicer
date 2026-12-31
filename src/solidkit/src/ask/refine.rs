//! A finer mesh of a finished solid, from the exact surfaces and without its history.

use crate::body::{Body, Raw, Solid};
use crate::error::Result;
use crate::geom::Vec3;
use crate::job::Job;
use crate::make::Detail;
use crate::surface::Surface;

const NONE: u32 = u32::MAX;

/// The point near `p` that lies on both surfaces.
fn onto(s: &Surface, t: &Surface, p: Vec3) -> Option<Vec3> {
    let mut q = p;
    for _ in 0..24 {
        let a = s.project(q)?;
        let b = t.project(a)?;
        let d = b.distance(q);
        q = b;
        if d < 1e-12 * (1.0 + q.length()) {
            break;
        }
    }
    Some(q)
}

impl Solid {
    /// Splits triangles until none is further from its exact surface, or turns more, than `detail` asks for. Free-form and
    /// flat faces stay as they are. Returns the same solid if it is fine enough already. Where a wall is so thin that the exact
    /// surfaces of the coarse mesh run through each other, those faces stay as they are.
    pub fn refined(&self, detail: Detail, job: &Job) -> Result<Solid> {
        let all: Vec<bool> = vec![true; self.patches().len()];
        self.refined_where(detail, all, true, job)
    }

    /// Only the patches named in `wanted`; without the check for crossings if it is only for a picture.
    pub(crate) fn refined_where(&self, detail: Detail, mut wanted: Vec<bool>, check: bool, job: &Job) -> Result<Solid> {
        detail.check()?;
        let own = self.body();
        for _ in 0..8 {
            let mut raw: Option<Raw> = None;
            // Each round halves the sides; the height falls to a quarter.
            for _ in 0..12 {
                job.check()?;
                let next = {
                    let holder;
                    let b: &Body = match &raw {
                        None => own,
                        Some(r) => {
                            holder = Body::checked(r.clone())?;
                            &holder
                        }
                    };
                    split_once(b, detail, &wanted, job)?
                };
                match next {
                    Some(r) => raw = Some(r),
                    None => break,
                }
            }
            let Some(raw) = raw else { return Ok(self.clone()) };
            let s = Solid::from_raw(raw)?;
            if !check {
                return Ok(s);
            }
            let b = s.body();
            let list: Vec<u32> = (0..b.tri.len() as u32)
                .filter(|&t| {
                    wanted[b.patch[t as usize] as usize] || b.tri[t as usize].iter().any(|&v| v as usize >= own.pos.len())
                })
                .collect();
            let bad = b.running_into(&list);
            if bad.is_empty() {
                return Ok(s);
            }
            // The round faces there, and those next to them.
            let mut gave_up = false;
            for t in bad {
                for u in std::iter::once(t).chain((3 * t..3 * t + 3).flat_map(|h| b.fan(h).map(|g| g / 3).collect::<Vec<_>>())) {
                    gave_up |= std::mem::replace(&mut wanted[b.patch[u as usize] as usize], false);
                }
            }
            if !gave_up {
                break;
            }
        }
        Ok(self.clone())
    }
}

fn split_once(b: &Body, detail: Detail, wanted: &[bool], job: &Job) -> Result<Option<Raw>> {
    let cos = libm::cos(detail.angle.clamp(0.5, 90.0).to_radians() * 1.0001);
    let surface = |t: u32| &b.patches[b.patch[t as usize] as usize].surface;
    let round = |s: &Surface| !matches!(s, Surface::Plane { .. } | Surface::Free);
    // For each side its new corner.
    let mut mid = vec![NONE; b.twin.len()];
    let mut pos = b.pos.clone();
    let mut plain: Vec<Vec3> = Vec::new();
    for h in 0..b.twin.len() as u32 {
        let g = b.twin[h as usize];
        if h > g {
            continue;
        }
        // A side between two faces belongs to both; neither may be one that has to stay.
        if !wanted[b.patch[h as usize / 3] as usize] && !wanted[b.patch[g as usize / 3] as usize] {
            continue;
        }
        let (s, t) = (surface(h / 3), surface(g / 3));
        if [(h, s), (g, t)].iter().any(|x| round(x.1) && !wanted[b.patch[x.0 as usize / 3] as usize]) {
            continue;
        }
        if !round(s) && !round(t) {
            continue;
        }
        let (p, q) = (b.pos[b.from(h) as usize], b.pos[b.to(h) as usize]);
        let m = (p + q) * 0.5;
        let on = if b.patch[h as usize / 3] == b.patch[g as usize / 3] { s.project(m) } else { onto(s, t, m) };
        let Some(on) = on else { continue };
        let (d, l) = (on.distance(m), p.distance(q));
        let turn = |s: &Surface| match (s.normal_at(p), s.normal_at(q)) {
            (Some(x), Some(y)) if round(s) => x.dot(y),
            _ => 1.0,
        };
        // Very short sides are never split for their angle.
        let bent = l > 4.0 * detail.height && d > 0.05 * detail.height && turn(s).min(turn(t)) < cos;
        // The tip of a cone and corners beside their surface send points far away: leave those sides alone.
        if (d > detail.height || bent) && d < 0.4 * l {
            mid[h as usize] = pos.len() as u32;
            mid[g as usize] = pos.len() as u32;
            pos.push(on);
            plain.push(m);
        }
    }
    if plain.is_empty() {
        return Ok(None);
    }
    let old = b.pos.len();
    let count = |mid: &[u32]| (0..b.tri.len()).map(|t| 1 + (0..3).filter(|i| mid[3 * t + i] != NONE).count()).sum::<usize>();
    job.triangles(count(&mid))?;
    job.room(count(&mid), 64)?;
    // A triangle must not turn over. Where it would, the new corners stay in the middle of their sides.
    for _ in 0..4 {
        let mut again = false;
        for t in 0..b.tri.len() {
            let m = b.cross(t as u32);
            for c in pieces(b, &mid, &pos, t).into_iter().flatten() {
                let [p, q, r] = c.map(|v| pos[v as usize]);
                if (q - p).cross(r - p).dot(m) <= 0.0 {
                    for i in 0..3 {
                        let x = mid[3 * t + i];
                        if x != NONE && pos[x as usize] != plain[x as usize - old] {
                            pos[x as usize] = plain[x as usize - old];
                            again = true;
                        }
                    }
                }
            }
        }
        if !again {
            break;
        }
    }
    let mut raw = Raw { patches: b.patches.clone(), grain: b.grain, ..Raw::default() };
    for t in 0..b.tri.len() {
        for c in pieces(b, &mid, &pos, t).into_iter().flatten() {
            raw.tri.push(c);
            raw.patch.push(b.patch[t]);
        }
    }
    raw.pos = pos;
    Ok(Some(raw))
}

/// The up to four triangles that take the place of triangle t.
fn pieces(b: &Body, mid: &[u32], pos: &[Vec3], t: usize) -> [Option<[u32; 3]>; 4] {
    let v = b.tri[t];
    let m = [mid[3 * t], mid[3 * t + 1], mid[3 * t + 2]];
    let far = |a: u32, b: u32| pos[a as usize].distance(pos[b as usize]);
    match m.iter().filter(|&&x| x != NONE).count() {
        0 => [Some(v), None, None, None],
        3 => [Some([v[0], m[0], m[2]]), Some([m[0], v[1], m[1]]), Some([m[2], m[1], v[2]]), Some(m)],
        1 => {
            let i = (0..3).find(|&i| m[i] != NONE).unwrap_or(0);
            let (a, b, c) = (v[i], v[(i + 1) % 3], v[(i + 2) % 3]);
            [Some([a, m[i], c]), Some([m[i], b, c]), None, None]
        }
        _ => {
            // Side i stays whole: a b; the other two are cut at x (b c) and y (c a).
            let i = (0..3).find(|&i| m[i] == NONE).unwrap_or(0);
            let (a, b, c) = (v[i], v[(i + 1) % 3], v[(i + 2) % 3]);
            let (x, y) = (m[(i + 1) % 3], m[(i + 2) % 3]);
            let tip = Some([x, c, y]);
            if far(a, x) < far(b, y) {
                [tip, Some([a, b, x]), Some([a, x, y]), None]
            } else {
                [tip, Some([a, b, y]), Some([b, x, y]), None]
            }
        }
    }
}
