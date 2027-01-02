use toolpaths::{StandsMesh, changes::{Changes, Layers, Paint, changes, needed, one_height}};
const SAME: [f64; 12] = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.];
fn mesh<'a>(p: &'a [f32], t: &'a [i32]) -> StandsMesh<'a> { StandsMesh { corners: p, triangles: t, matrix: &SAME } }
/// a box from lo to hi: corners, and the triangles of its six sides (bottom, top, front, back, left, right)
fn cube(lo: [f32; 3], hi: [f32; 3]) -> (Vec<f32>, Vec<i32>) {
    ((0..8).flat_map(|i| [if i & 1 == 0 { lo[0] } else { hi[0] }, if i & 2 == 0 { lo[1] } else { hi[1] }, if i & 4 == 0 { lo[2] } else { hi[2] }]).collect(), vec![0, 2, 1, 1, 2, 3, 4, 5, 6, 5, 7, 6, 0, 1, 4, 1, 5, 4, 2, 6, 3, 3, 6, 7, 0, 4, 2, 2, 4, 6, 1, 3, 5, 3, 7, 5])
}
fn tops(h: f64, n: usize) -> Vec<f64> { (1..=n).map(|i| i as f64 * h).collect() }
const FLUSH: [f64; 9] = [0., 100., 200., 150., 0., 50., 300., 60., 0.];

#[test]
fn one_color_changes_nothing() {
    let (p, t) = cube([0., 0., 0.], [20., 20., 10.]); let z = tops(0.2, 50); let l = Layers { tops: &z, top: 4, bottom: 3 };
    let n = needed(&[Paint { slot: 0, mesh: mesh(&p, &t), body: true, span: (0., 0.) }], &l); assert!(n.iter().all(|s| *s == 1)); assert_eq!(changes(&n, &FLUSH, 3), Changes::default());
}
#[test]
fn a_painted_side_changes_twice_in_two_layers() {
    // the front is painted from the bottom to the top: every layer has both, and the order turns around from layer to layer
    let (p, t) = cube([0., 0., 0.], [20., 20., 10.]); let z = tops(0.2, 50); let l = Layers { tops: &z, top: 4, bottom: 3 };
    let n = needed(&[Paint { slot: 0, mesh: mesh(&p, &t), body: true, span: (0., 0.) }, Paint { slot: 1, mesh: mesh(&p, &t[12..18]), body: false, span: (0., 0.) }], &l); assert!(n.iter().all(|s| *s == 3)); let c = changes(&n, &FLUSH, 3);
    assert_eq!((c.changes, c.mixed, c.highest), (50, 50, 50)); assert!((c.purge - (25. * 100. + 25. * 150.)).abs() < 1e-6, "{c:?}");
}
#[test]
fn a_painted_top_goes_through_the_closed_layers() {
    let (p, t) = cube([0., 0., 0.], [20., 20., 10.]); let z = tops(0.2, 50); let l = Layers { tops: &z, top: 4, bottom: 3 };
    let n = needed(&[Paint { slot: 0, mesh: mesh(&p, &t), body: true, span: (0., 0.) }, Paint { slot: 2, mesh: mesh(&p, &t[6..12]), body: false, span: (0., 0.) }], &l); assert_eq!(n.iter().filter(|s| **s == 5).count(), 4); assert_eq!(n[49], 5); assert_eq!(n[45], 1);
    let n = needed(&[Paint { slot: 2, mesh: mesh(&p, &t[..6]), body: false, span: (0., 0.) }], &l); assert_eq!((n[0], n[2], n[3]), (4, 4, 0));
}
#[test]
fn letters_on_a_sign_need_one_change() {
    let (p, t) = cube([0., 0., 0.], [60., 20., 3.]); let (q, u) = cube([10., 5., 3.], [20., 15., 4.2]);
    // what is painted: the top and the four sides of the letter
    let all = [Paint { slot: 0, mesh: mesh(&p, &t), body: true, span: (0., 0.) }, Paint { slot: 0, mesh: mesh(&q, &u), body: true, span: (0., 0.) }, Paint { slot: 1, mesh: mesh(&q, &u[6..]), body: false, span: (0., 0.) }]; let (z, s) = one_height(&all).unwrap(); assert!((z - 3.).abs() < 1e-6 && s == 1);
    // only the top of it is painted, as with one touch: the ground around it is the height
    assert_eq!(one_height(&[Paint { slot: 0, mesh: mesh(&p, &t), body: true, span: (0., 0.) }, Paint { slot: 0, mesh: mesh(&q, &u), body: true, span: (0., 0.) }, Paint { slot: 1, mesh: mesh(&q, &u[6..12]), body: false, span: (0., 0.) }]), Some((3., 1)));
    // a second letter that nobody painted stands as high: then it would get the color too
    let (r, v) = cube([30., 5., 3.], [40., 15., 4.2]); assert!(one_height(&[Paint { slot: 0, mesh: mesh(&p, &t), body: true, span: (0., 0.) }, Paint { slot: 0, mesh: mesh(&q, &u), body: true, span: (0., 0.) }, Paint { slot: 0, mesh: mesh(&r, &v), body: true, span: (0., 0.) }, Paint { slot: 1, mesh: mesh(&q, &u[6..12]), body: false, span: (0., 0.) }]).is_none());
    // a side of the sign itself is painted too: then a height is no help
    assert!(one_height(&[Paint { slot: 0, mesh: mesh(&p, &t), body: true, span: (0., 0.) }, Paint { slot: 1, mesh: mesh(&p, &t[12..18]), body: false, span: (0., 0.) }]).is_none());
    // the same by height, as the engine hands it over: the body up to there, and the other filament above it
    let z = tops(0.2, 21); let n = needed(&[Paint { slot: 0, mesh: mesh(&p, &t), body: true, span: (0., 3.) }, Paint { slot: 0, mesh: mesh(&q, &u), body: true, span: (0., 3.) }, Paint { slot: 1, mesh: mesh(&q, &u), body: true, span: (3., 9.) }], &Layers { tops: &z, top: 4, bottom: 3 }); assert_eq!((n[14], n[15], n[20]), (1, 2, 2));
    // tops that were added up, as the engine does, are not exactly 3 mm where they should be: still no layer has both
    let (mut z, mut h) = (vec![], 0.2); while z.len() < 21 { z.push(h); h += 0.2 } for (from, slots) in [(3., 2), (1., 2), (0.6, 2), (2.4, 2)] { let n = needed(&[Paint { slot: 0, mesh: mesh(&p, &t), body: true, span: (0., from) }, Paint { slot: 0, mesh: mesh(&q, &u), body: true, span: (0., from) }, Paint { slot: 1, mesh: mesh(&p, &t), body: true, span: (from, 9.) }, Paint { slot: 1, mesh: mesh(&q, &u), body: true, span: (from, 9.) }], &Layers { tops: &z, top: 4, bottom: 3 }); assert!(n.iter().all(|s| *s != 3), "{from}: {n:?}"); assert_eq!(changes(&n, &FLUSH, slots + 1).changes, 1, "{from}"); }
    // a thicker first layer: 3 mm lie in the middle of one
    let z: Vec<f64> = (0..21).map(|i| 0.28 + 0.2 * f64::from(i)).collect(); let n = needed(&[Paint { slot: 0, mesh: mesh(&p, &t), body: true, span: (0., 3.) }, Paint { slot: 0, mesh: mesh(&q, &u), body: true, span: (0., 3.) }, Paint { slot: 1, mesh: mesh(&q, &u), body: true, span: (3., 9.) }], &Layers { tops: &z, top: 4, bottom: 3 }); assert!(n.iter().all(|s| *s == 1 || *s == 2 || *s == 0), "{n:?}"); assert_eq!(changes(&n, &FLUSH, 3).changes, 1);
    // by height: below the one, above the other
    let n: Vec<u32> = (0..21).map(|i| if i < 15 { 1 } else { 2 }).collect(); let c = changes(&n, &FLUSH, 3); assert_eq!((c.changes, c.mixed, c.highest, c.purge), (1, 0, 16, 100.));
}
#[test]
fn three_colors_take_the_cheap_way_around() {
    let c = changes(&[7, 7], &FLUSH, 3); assert_eq!(c.changes, 4, "{c:?}"); assert!(c.purge <= 2. * (100. + 50.) + 1e-9 + 60. + 150., "{c:?}");
    assert_eq!(changes(&[], &FLUSH, 3), Changes::default()); assert_eq!(changes(&[0, 0], &[], 0), Changes::default()); assert_eq!(changes(&[3, 0, 0, 3], &FLUSH, 3).changes, 2);
}
