//! The mesh for the slicer, whose corners are 32 bit numbers.

use crate::body::Solid;
use crate::geom::Vec3;
use crate::mend::Mend;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SlicerMesh {
    pub positions: Vec<[f32; 3]>,
    pub triangles: Vec<[u32; 3]>,
    /// Triangles that are still without area or turned over, because nothing could be done without damage. Normally 0.
    pub bad: usize,
}

impl Solid {
    /// Closed by corner numbers, like the solid. Where rounding would flip or flatten a triangle, corners are drawn together or
    /// a diagonal is swapped.
    pub fn slicer_mesh(&self) -> SlicerMesh {
        let b = self.body();
        let mut small: Vec<[f32; 3]> = b.pos.iter().map(|p| [p.x as f32, p.y as f32, p.z as f32]).collect();
        let mut true_way: Vec<Vec3> = (0..b.tri.len() as u32).map(|t| b.cross(t)).collect();
        let mut bad: Vec<u32> =
            (0..b.tri.len() as u32).filter(|&t| !good(&small, b.tri[t as usize], true_way[t as usize])).collect();
        if bad.is_empty() {
            return SlicerMesh { positions: small, triangles: b.tri.clone(), bad: 0 };
        }
        let mut m = Mend::new(b.tri.clone(), b.twin.clone(), b.pos.len());
        for round in 0..12 {
            let mut left = Vec::new();
            for t in std::mem::take(&mut bad) {
                if m.dead[t as usize] || good(&small, m.tri[t as usize], true_way[t as usize]) {
                    continue;
                }
                let long = |h: u32| at(&small, m.from(h)).distance(at(&small, m.to(h)));
                let mut sides = [3 * t, 3 * t + 1, 3 * t + 2];
                sides.sort_by(|&x, &y| long(x).total_cmp(&long(y)));
                // Short sides first; later rounds accept what only makes it no worse.
                let limit = long(sides[2]) * [0.02, 0.1, 0.5, 1.0][(round / 2).min(3)] + 1e-300;
                let mut done = false;
                for h in [sides[0], m.twin[sides[0] as usize], sides[1], m.twin[sides[1] as usize]] {
                    if long(h) > limit || !m.can_collapse(h) {
                        continue;
                    }
                    let (u, v) = (m.from(h), m.to(h));
                    let (mut before, mut after) = (0, 0);
                    for x in m.fan(u) {
                        let (t, c) = (x as usize / 3, m.tri[x as usize / 3]);
                        before += !good(&small, c, true_way[t]) as i32;
                        if !c.contains(&v) {
                            after += !good(&small, c.map(|w| if w == u { v } else { w }), true_way[t]) as i32;
                        }
                    }
                    if after == 0 || (round > 5 && after < before) {
                        m.collapse(h);
                        done = true;
                        break;
                    }
                }
                if !done {
                    let h = sides[2];
                    let g = m.twin[h as usize];
                    if m.can_flip(h) {
                        let way = true_way[h as usize / 3] + true_way[g as usize / 3];
                        let bad = m.flipped(h).iter().filter(|&&c| !good(&small, c, way)).count();
                        if bad == 0 || (bad == 1 && round % 3 == 2) {
                            m.flip(h);
                            true_way[h as usize / 3] = way;
                            true_way[g as usize / 3] = way;
                            left.extend([h / 3, g / 3]);
                            done = true;
                        }
                    }
                }
                if !done {
                    left.push(t);
                }
            }
            bad = left;
            if bad.is_empty() {
                break;
            }
        }
        // What is left gets a corner moved by a few of the smallest steps that these numbers can take. Some places are so crowded
        // that no triangle can go.
        for &t in &bad {
            if !m.dead[t as usize] && !good(&small, m.tri[t as usize], true_way[t as usize]) {
                nudge(&m, &mut small, t, &true_way);
            }
        }
        // A sliver thinner than such a step has no direction any more. It only has to be there, as it closes the surface.
        let reach = b.bounds.0.reach() as f32;
        let step = (reach.next_up() - reach) as f64;
        let fine = |t: usize| {
            let c = m.tri[t];
            let long = [0, 1, 2].map(|i| at(&small, c[i]).distance(at(&small, c[(i + 1) % 3]))).into_iter().fold(0.0, f64::max);
            good(&small, c, true_way[t]) || (normal(&small, c).length2() > 0.0 && true_way[t].length() < 2.0 * step * long)
        };
        let mut out = SlicerMesh::default();
        let mut number = vec![u32::MAX; small.len()];
        for t in 0..m.tri.len() {
            if m.dead[t] {
                continue;
            }
            out.bad += !fine(t) as usize;
            out.triangles.push(m.tri[t].map(|v| {
                let n = &mut number[v as usize];
                if *n == u32::MAX {
                    *n = out.positions.len() as u32;
                    out.positions.push(small[v as usize]);
                }
                *n
            }));
        }
        out
    }
}

fn at(small: &[[f32; 3]], v: u32) -> Vec3 {
    let p = small[v as usize];
    Vec3 { x: p[0] as f64, y: p[1] as f64, z: p[2] as f64 }
}
fn normal(small: &[[f32; 3]], t: [u32; 3]) -> Vec3 {
    let [p, q, r] = t.map(|v| at(small, v));
    (q - p).cross(r - p)
}
/// Has it an area, and does it look the way it should?
fn good(small: &[[f32; 3]], t: [u32; 3], way: Vec3) -> bool {
    let n = normal(small, t);
    n.length2() > 0.0 && n.dot(way) > 0.0
}

/// Moves one corner of a bad triangle a little, if that makes it good and no other one bad.
fn nudge(m: &Mend, small: &mut [[f32; 3]], t: u32, way: &[Vec3]) {
    let shift = |x: f32, by: i32| (0..by.abs()).fold(x, |x, _| if by > 0 { x.next_up() } else { x.next_down() });
    for far in 1..=6 {
        for v in m.tri[t as usize] {
            let fan = m.fan(v);
            let bad =
                |small: &[[f32; 3]]| fan.iter().filter(|h| !good(small, m.tri[**h as usize / 3], way[**h as usize / 3])).count();
            let old = small[v as usize];
            let before = bad(small);
            for k in 0..27 {
                let by = [k % 3 - 1, k / 3 % 3 - 1, k / 9 - 1];
                // Near zero the steps are much smaller than elsewhere.
                small[v as usize] = [0, 1, 2].map(|i| {
                    let near = old.iter().fold(0.0f32, |a, x| a.max(x.abs()));
                    if old[i].abs() * 64.0 < near {
                        old[i] + by[i] as f32 * far as f32 * (near.next_up() - near)
                    } else {
                        shift(old[i], by[i] * far)
                    }
                });
                if good(small, m.tri[t as usize], way[t as usize]) && bad(small) < before {
                    return;
                }
            }
            small[v as usize] = old;
        }
    }
}
