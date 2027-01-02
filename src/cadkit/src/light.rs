//! A light picture of a part with very many triangles, for the time while the view is turned. It uses the same corners as the full one, so that it only
//! takes a short list of triangles more: all corners in one small cube become one of them.

use rayon::prelude::*;
use solidkit::Picture;

/// Parts up to this size are drawn in full, always.
const LARGE: usize = 150_000;
/// About as many triangles are left.
const MOST: usize = 50_000;

pub fn light(p: &Picture) -> Vec<[u32; 3]> {
    if p.triangles.len() <= LARGE { return Vec::new() }
    let at = |v: u32| p.positions[v as usize];
    let area: f64 = p.triangles.par_iter().with_min_len(4096).map(|t| {
        let [a, b, c] = t.map(at);
        let (u, v) = ([0, 1, 2].map(|i| f64::from(b[i] - a[i])), [0, 1, 2].map(|i| f64::from(c[i] - a[i])));
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt() * 0.5
    }).collect::<Vec<f64>>().iter().sum();
    let low = p.positions.iter().fold([f32::MAX; 3], |l, p| [0, 1, 2].map(|i| l[i].min(p[i])));
    if !(area > 0.0 && area.is_finite()) || low.iter().any(|x| !x.is_finite()) { return Vec::new() }
    // a crumpled surface fills more cubes than a smooth one
    let mut size = (3.0 * area / MOST as f64).sqrt();
    for _ in 0..4 {
        let l = once(p, low, size);
        if l.len() <= 2 * MOST { return l }
        size *= 1.5;
    }
    Vec::new()
}

fn once(p: &Picture, low: [f32; 3], size: f64) -> Vec<[u32; 3]> {
    let by = 1.0 / size;
    let cube = |v: u32| { let q = p.positions[v as usize]; (0..3).fold(0u64, |k, i| k << 21 | ((f64::from(q[i] - low[i]) * by) as u64).min((1 << 21) - 1)) };
    // the corners cube by cube, those at the same place next to each other: at a sharp edge a place has several, one for each direction
    let mut all: Vec<(u64, [u32; 3], u32)> = (0..p.positions.len() as u32).into_par_iter().with_min_len(4096).map(|v| (cube(v), p.positions[v as usize].map(f32::to_bits), v)).collect();
    all.par_sort_unstable();
    // for each corner the place that stands for its cube: one at an edge if there is any, so that edges stay where they are
    let mut stands = vec![(0u32, 0u32); p.positions.len()];
    let mut first = 0;
    for c in all.chunk_by(|a, b| a.0 == b.0) {
        let (mut best, mut i) = ((0, 0), first);
        for g in c.chunk_by(|a, b| a.1 == b.1) {
            if g.len() > best.1 { best = (i, g.len()) }
            i += g.len();
        }
        for x in c { stands[x.2 as usize] = (best.0 as u32, best.1 as u32) }
        first += c.len();
    }
    // of those at that place the one that looks the same way
    let choose = |v: u32| {
        let ((from, count), n) = (stands[v as usize], p.normals[v as usize]);
        let same = |u: u32| { let m = p.normals[u as usize]; n[0] * m[0] + n[1] * m[1] + n[2] * m[2] };
        all[from as usize..(from + count) as usize].iter().map(|x| x.2).max_by(|a, b| same(*a).total_cmp(&same(*b)).then(b.cmp(a))).unwrap_or(v)
    };
    let mut out: Vec<[u32; 3]> = p.triangles.par_iter().with_min_len(4096).filter_map(|t| {
        let [a, b, c] = t.map(|v| stands[v as usize].0);
        if a == b || b == c || c == a { return None }
        let t = t.map(choose);
        let i = (0..3).min_by_key(|&i| t[i]).unwrap_or(0);
        Some([t[i], t[(i + 1) % 3], t[(i + 2) % 3]])
    }).collect();
    out.par_sort_unstable();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use solidkit::make::{Detail, ball};
    use solidkit::{Draw, Job};

    /// The mesh of a cube of 100 mm, each side cut into n x n squares.
    fn cube(n: u32) -> Picture {
        let mut p = Picture::default();
        for side in 0..6 {
            let (axis, up) = (side / 2, side % 2);
            let first = p.positions.len() as u32;
            for i in 0..=n { for j in 0..=n {
                let (mut q, mut m) = ([0.0; 3], [0.0; 3]);
                (q[axis], q[(axis + 1) % 3], q[(axis + 2) % 3]) = (100.0 * up as f32, 100.0 * i as f32 / n as f32, 100.0 * j as f32 / n as f32);
                m[axis] = 2.0 * up as f32 - 1.0;
                p.positions.push(q);
                p.normals.push(m);
            } }
            for i in 0..n { for j in 0..n {
                let a = first + i * (n + 1) + j;
                let (b, c, d) = (a + n + 1, a + n + 2, a + 1);
                p.triangles.extend(if up == 1 { [[a, b, c], [a, c, d]] } else { [[a, c, b], [a, d, c]] });
            } }
        }
        p
    }
    fn volume(p: &Picture, t: &[[u32; 3]]) -> f64 {
        t.iter().map(|t| { let [a, b, c] = t.map(|v| p.positions[v as usize].map(f64::from)); (a[0] * (b[1] * c[2] - b[2] * c[1]) + a[1] * (b[2] * c[0] - b[0] * c[2]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.0 }).sum()
    }

    #[test]
    fn a_large_part_keeps_its_shape_with_few_triangles() {
        let p = cube(300);
        let l = light(&p);
        assert!(l.len() > 5_000 && l.len() <= 2 * MOST, "{} of {}", l.len(), p.triangles.len());
        assert!((volume(&p, &l) - 1e6).abs() < 1e-2 * 1e6, "{}", volume(&p, &l));
        // each side stays flat and lit as before
        for t in &l {
            let n = p.normals[t[0] as usize];
            let k = (0..3).find(|i| n[*i] != 0.0).unwrap();
            assert!(t.iter().all(|v| p.normals[*v as usize] == n), "no side has the light of another one: {t:?}");
            assert!(t.iter().all(|v| (p.positions[*v as usize][k] - p.positions[t[0] as usize][k]).abs() < 1e-3));
        }
        assert_eq!(l, light(&p), "always the same");
    }
    #[test]
    fn small_and_odd_ones_are_left_alone() {
        let p = ball(20.0, Detail::NORMAL, 1).unwrap().picture(&Draw { detail: None, crease: 30.0 }, &Job::new()).unwrap();
        assert!(light(&p).is_empty());
        let mut flat = cube(200);
        flat.positions.iter_mut().for_each(|p| *p = [1.0; 3]);
        assert!(light(&flat).is_empty(), "without any surface");
        let mut bad = cube(200);
        bad.positions[7][1] = f32::NAN;
        let _ = light(&bad);
    }
}
