//! A model on its way: it is shown as it is in the file, at once. Repairing it and finding its faces can take long, and go on behind that.

use crate::design::State;
use crate::view::{Layer, Scene, Tint};
use rayon::prelude::*;
use solidkit::{Box3, Picture, vec3};
use std::sync::Arc;

/// Up to this many triangles each one gets corners of its own, so that edges are sharp. More are so small that nobody sees the difference, and their
/// corners are shared, as in the picture that comes after this one.
const SHARP: usize = 400_000;

type P = [f32; 3];
fn minus(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross(a: P, b: P) -> P {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn unit(a: P) -> P {
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    if l > 0.0 && l.is_finite() { a.map(|x| x / l) } else { [0.0, 0.0, 1.0] }
}

/// The triangles of a file, `by` times as large. What can't be drawn is left out. None when nothing is left.
pub fn picture(corners: &[P], triangles: &[[u32; 3]], by: f32) -> Option<(Picture, Box3)> {
    let n = corners.len();
    let at = |v: u32| corners[v as usize].map(|x| x * by);
    let good = |t: &&[u32; 3]| t.iter().all(|&v| (v as usize) < n && corners[v as usize].iter().all(|x| x.is_finite()));
    let triangles: Vec<[u32; 3]> = triangles.par_iter().filter(good).copied().collect();
    if triangles.is_empty() { return None }
    let normal = |t: &[u32; 3]| { let [a, b, c] = t.map(at); cross(minus(b, a), minus(c, a)) };
    let p = if triangles.len() <= SHARP {
        let positions: Vec<P> = triangles.iter().flatten().map(|v| at(*v)).collect();
        let normals = triangles.iter().flat_map(|t| [unit(normal(t)); 3]).collect();
        Picture { positions, normals, triangles: (0..triangles.len() as u32).map(|t| [3 * t, 3 * t + 1, 3 * t + 2]).collect(), ..Picture::default() }
    } else {
        // the larger a triangle the more it counts for the direction at its corners
        let mut sum = vec![[0.0f32; 3]; n];
        for t in &triangles {
            let d = normal(t);
            for v in t { for k in 0..3 { sum[*v as usize][k] += d[k] } }
        }
        Picture { positions: corners.par_iter().map(|p| p.map(|x| if x.is_finite() { x * by } else { 0.0 })).collect(), normals: sum.into_par_iter().map(unit).collect(), triangles, ..Picture::default() }
    };
    let (low, high) = p.triangles.par_iter().fold(|| ([f32::MAX; 3], [f32::MIN; 3]), |(mut l, mut h), t| {
        for v in t { for k in 0..3 { let x = p.positions[*v as usize][k]; l[k] = l[k].min(x); h[k] = h[k].max(x) } }
        (l, h)
    }).reduce(|| ([f32::MAX; 3], [f32::MIN; 3]), |a, b| (std::array::from_fn(|k| a.0[k].min(b.0[k])), std::array::from_fn(|k| a.1[k].max(b.1[k]))));
    let v = |p: P| vec3(p[0].into(), p[1].into(), p[2].into());
    Some((p, Box3 { min: v(low), max: v(high) }))
}

impl Scene {
    /// What is there, and the model that is on its way. `id`: which one it is.
    pub fn with_coming(state: &State, old: &Scene, p: Picture, id: u64) -> Scene {
        let mut s = Scene::of(state, &crate::session::Selection::None, old);
        s.layers.push(Layer { body: 0, light: Arc::new(crate::light::light(&p)), picture: Arc::new(p), marked: Vec::new(), lines: Arc::default(), geometry: 0xC0_u64 << 56 | id, tint: Tint::Part, color: None, glow: Vec::new() });
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box of 2 x 3 x 4 as a file has it.
    fn cube() -> (Vec<P>, Vec<[u32; 3]>) {
        let m = solidkit::make::cuboid(vec3(2.0, 3.0, 4.0), 1).unwrap().slicer_mesh();
        (m.positions, m.triangles)
    }

    #[test]
    fn a_file_is_drawn_as_it_is() {
        let (c, t) = cube();
        let (p, b) = picture(&c, &t, 10.0).unwrap();
        assert_eq!((p.triangles.len(), p.positions.len(), p.normals.len()), (12, 36, 36));
        assert_eq!((b.size().x, b.size().y, b.size().z), (20.0, 30.0, 40.0));
        for t in &p.triangles {
            let [a, b, c] = t.map(|v| p.positions[v as usize]);
            assert_eq!(unit(cross(minus(b, a), minus(c, a))), p.normals[t[0] as usize], "as flat as the triangle");
        }
    }
    #[test]
    fn what_cannot_be_drawn_is_left_out() {
        let (mut c, mut t) = cube();
        c.push([f32::NAN, 0.0, 0.0]);
        t.extend([[0, 1, 8], [0, 1, 99], [3, 3, 3]]);
        let (p, b) = picture(&c, &t, 1.0).unwrap();
        assert_eq!(p.triangles.len(), 13, "one without any area can't be seen, and does no harm");
        assert!(p.positions.iter().chain(&p.normals).flatten().all(|x| x.is_finite()) && b.size().z == 4.0);
        assert!(picture(&c, &[[0, 1, 99]], 1.0).is_none() && picture(&[], &[], 1.0).is_none());
    }
    #[test]
    fn many_triangles_share_their_corners() {
        // a flat sheet in one direction: the directions at the corners are those of the sheet
        let n = 500u32;
        let c: Vec<P> = (0..(n + 1) * (n + 1)).map(|i| [(i % (n + 1)) as f32, (i / (n + 1)) as f32, 7.0]).collect();
        let t: Vec<[u32; 3]> = (0..n * n).flat_map(|i| { let a = i / n * (n + 1) + i % n; [[a, a + 1, a + n + 2], [a, a + n + 2, a + n + 1]] }).collect();
        assert!(t.len() > SHARP);
        let (p, b) = picture(&c, &t, 1.0).unwrap();
        assert_eq!((p.positions.len(), b.size().x, b.size().z), (c.len(), 500.0, 0.0));
        assert!(p.normals.iter().all(|n| *n == [0.0, 0.0, 1.0]));
    }
}
