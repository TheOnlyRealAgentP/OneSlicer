//! What supports would have to hold: how large the flattest underside is, and whether the plate lies free below everything that hangs. The ways
//! supports come off (lookkit, come_off.rs) are chosen by it.
use crate::stands::Mesh;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Undersides {
    /// the largest level underside that hangs in the air, in mm²; what lies on the same height counts together
    pub flat: f64,
    /// 1: something hangs, and below all of it is nothing but the plate. 0: something hangs over the part itself. -1: nothing hangs
    pub plate_below: i32,
}

/// Closer than this to the plate, or to what carries it, is no overhang.
const NEAR: f64 = 0.05;
/// Flatter than this is level.
const LEVEL: f64 = 5.;
/// Places on each side of the grid, at most.
const MOST: f64 = 700.;

pub fn undersides(parts: &[Mesh], angle: f64) -> Undersides {
    let corners = |m: &Mesh, t: [usize; 3]| -> Option<([[f64; 3]; 3], [f64; 3], f64)> {
        let p = [m.at(t[0])?, m.at(t[1])?, m.at(t[2])?];
        let (u, v) = ([0, 1, 2].map(|k| p[1][k] - p[0][k]), [0, 1, 2].map(|k| p[2][k] - p[0][k]));
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let l = n.iter().map(|x| x * x).sum::<f64>().sqrt();
        (l.is_finite() && l > 0.).then(|| (p, n.map(|x| x / l), l / 2.))
    };
    let all = || parts.iter().flat_map(|m| m.triangles().filter_map(move |t| corners(m, t)));
    let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
    for (p, _, _) in all() { for q in p { for k in 0..2 { low[k] = low[k].min(q[k]); high[k] = high[k].max(q[k]) } } }
    let nothing = Undersides { flat: 0., plate_below: -1 };
    if low[0] >= high[0] || low[1] >= high[1] { return nothing }
    let h = ((high[0] - low[0]).max(high[1] - low[1]) / MOST).max(0.25);
    let (w, n) = (((high[0] - low[0]) / h) as usize + 1, ((high[1] - low[1]) / h) as usize + 1);
    // the lowest surface at each place that looks up: what a support would come to stand on
    let mut top = vec![f32::MAX; w * n];
    let at = |i: usize, j: usize| [low[0] + (i as f64 + 0.5) * h, low[1] + (j as f64 + 0.5) * h];
    // every place of the grid inside of a triangle, with its height there
    let fill = |p: &[[f64; 3]; 3], each: &mut dyn FnMut(usize, f64)| {
        let d = (p[1][1] - p[2][1]) * (p[0][0] - p[2][0]) + (p[2][0] - p[1][0]) * (p[0][1] - p[2][1]);
        if d.abs() < 1e-12 { return }
        let (x0, x1) = (p.iter().map(|q| q[0]).fold(f64::MAX, f64::min), p.iter().map(|q| q[0]).fold(f64::MIN, f64::max));
        let (y0, y1) = (p.iter().map(|q| q[1]).fold(f64::MAX, f64::min), p.iter().map(|q| q[1]).fold(f64::MIN, f64::max));
        let (i0, i1) = (((x0 - low[0]) / h) as usize, (((x1 - low[0]) / h) as usize + 1).min(w));
        let (j0, j1) = (((y0 - low[1]) / h) as usize, (((y1 - low[1]) / h) as usize + 1).min(n));
        for j in j0..j1 { for i in i0..i1 {
            let q = at(i, j);
            let a = ((p[1][1] - p[2][1]) * (q[0] - p[2][0]) + (p[2][0] - p[1][0]) * (q[1] - p[2][1])) / d;
            let b = ((p[2][1] - p[0][1]) * (q[0] - p[2][0]) + (p[0][0] - p[2][0]) * (q[1] - p[2][1])) / d;
            if a >= -1e-9 && b >= -1e-9 && a + b <= 1. + 1e-9 { each(j * w + i, a * p[0][2] + b * p[1][2] + (1. - a - b) * p[2][2]) }
        } }
    };
    for (p, up, _) in all() { if up[2] > 0.01 { fill(&p, &mut |k, z| top[k] = top[k].min(z as f32)) } }
    let (steep, level) = (angle.clamp(1., 89.).to_radians().cos(), LEVEL.to_radians().cos());
    let mut levels: std::collections::HashMap<i64, f64> = Default::default();
    let (mut hangs, mut over) = (false, false);
    for (p, up, area) in all() {
        if -up[2] < steep || p.iter().all(|q| q[2] < NEAR) { continue }
        hangs = true;
        if -up[2] >= level {
            // half a step apart they count twice, so that a border does not cut one in two
            let z = p.iter().map(|q| q[2]).sum::<f64>() / 3. / 0.2;
            for k in [2 * z.floor() as i64, 2 * (z - 0.5).floor() as i64 + 1] { *levels.entry(k).or_default() += area * -up[2] }
        }
        // a support stands on the first thing below; the underside itself is not in the grid
        if !over { fill(&p, &mut |k, z| over |= (top[k] as f64) < z - NEAR) }
    }
    if !hangs { return nothing }
    Undersides { flat: levels.values().copied().fold(0., f64::max), plate_below: i32::from(!over) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: [f64; 12] = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.];
    /// boxes, each from one corner to the other
    fn boxes(l: &[[f32; 6]]) -> (Vec<f32>, Vec<i32>) {
        let (mut c, mut t) = (vec![], vec![]);
        for b in l {
            let n = c.len() as i32 / 3;
            for i in 0..8 { c.extend([b[if i & 1 == 0 { 0 } else { 3 }], b[if i & 2 == 0 { 1 } else { 4 }], b[if i & 4 == 0 { 2 } else { 5 }]]) }
            t.extend([[0, 2, 1], [1, 2, 3], [4, 5, 6], [5, 7, 6], [0, 1, 4], [1, 5, 4], [2, 6, 3], [3, 6, 7], [0, 4, 2], [2, 4, 6], [1, 3, 5], [3, 7, 5]].concat().iter().map(|i| i + n));
        }
        (c, t)
    }
    fn of(l: &[[f32; 6]]) -> Undersides { let (c, t) = boxes(l); undersides(&[Mesh { corners: &c, triangles: &t, matrix: &ONE }], 30.) }

    #[test]
    fn a_table_a_shelf_and_a_box() {
        // a plate of 40 x 40 on a leg of 8 x 8: below it is only the bed
        let u = of(&[[0., 0., 0., 8., 8., 20.], [-16., -16., 20., 24., 24., 24.]]);
        assert!((u.flat - 1600.).abs() < 1. && u.plate_below == 1, "{u:?}");
        // the same over a wide foot: supports would stand on the part
        assert_eq!(of(&[[-16., -16., 0., 24., 24., 3.], [0., 0., 3., 8., 8., 20.], [-16., -16., 20., 24., 24., 24.]]).plate_below, 0);
        assert_eq!(of(&[[0., 0., 0., 30., 30., 30.]]), Undersides { flat: 0., plate_below: -1 });
        // two small ones on different heights are not one large one
        let u = of(&[[0., 0., 0., 5., 5., 40.], [5., 0., 10., 15., 5., 12.], [-10., 0., 30., 0., 5., 32.]]);
        assert!((u.flat - 50.).abs() < 1. && u.plate_below == 1, "{u:?}");
    }

    #[test]
    fn a_leaning_underside_hangs_but_is_not_flat() {
        // a wedge, its underside 20 degrees from level
        let c: Vec<f32> = [[0., 0., 5.], [30., 0., 16.], [30., 20., 16.], [0., 20., 5.], [0., 0., 20.], [30., 0., 20.], [30., 20., 20.], [0., 20., 20.]].concat();
        let t = [[0, 2, 1], [0, 3, 2], [4, 5, 6], [4, 6, 7]].concat();
        let u = undersides(&[Mesh { corners: &c, triangles: &t, matrix: &ONE }], 30.);
        assert_eq!((u.flat, u.plate_below), (0., 1));
        assert_eq!(undersides(&[Mesh { corners: &c, triangles: &t, matrix: &ONE }], 15.).plate_below, -1);
    }

    #[test]
    fn broken_meshes() {
        let none: [f32; 0] = [];
        for (c, t) in [(&none[..], &[0, 1, 2][..]), (&[f32::NAN; 9][..], &[0, 1, 2][..]), (&[0.; 9][..], &[0, 1, 2, 3, -4, 9][..])] {
            assert_eq!(undersides(&[Mesh { corners: c, triangles: t, matrix: &ONE }], 30.).plate_below, -1);
        }
        assert_eq!(undersides(&[], 30.).plate_below, -1);
    }
}
