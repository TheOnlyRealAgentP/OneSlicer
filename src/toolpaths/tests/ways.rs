use toolpaths::{StandsMesh, pins, ways};

/// boxes with their normals outward, one mesh
fn boxes(l: &[([f32; 3], [f32; 3])]) -> (Vec<f32>, Vec<i32>) {
    let (mut p, mut t) = (vec![], vec![]);
    for (lo, hi) in l {
        let at = (p.len() / 3) as i32;
        for i in 0..8 { p.extend([if i & 1 == 0 { lo[0] } else { hi[0] }, if i & 2 == 0 { lo[1] } else { hi[1] }, if i & 4 == 0 { lo[2] } else { hi[2] }]); }
        for c in [[0, 2, 1], [1, 2, 3], [4, 5, 6], [5, 7, 6], [0, 1, 4], [1, 5, 4], [2, 6, 3], [3, 6, 7], [0, 4, 2], [2, 4, 6], [1, 3, 5], [3, 7, 5]] { t.extend(c.map(|i| i + at)); }
    }
    (p, t)
}
const SAME: [f64; 12] = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.];
fn close(a: [f64; 3], b: [f64; 3]) -> bool { a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6) }

#[test]
fn a_box_lies_on_its_six_sides() {
    let (p, t) = boxes(&[([0., 0., 0.], [40., 20., 100.])]);
    let l = ways(&[StandsMesh { corners: &p, triangles: &t, matrix: &SAME }], 30.);
    assert_eq!(l.len(), 6);
    assert!((l[0].foot - 4000.).abs() < 1e-3 && (l[0].height - 20.).abs() < 1e-6 && l[0].hangs == 0. && l[0].to[1].abs() > 0.999 && (l[0].wide[0] - 40.).abs() < 1e-6 && (l[0].wide[1] - 100.).abs() < 1e-6, "{:?}", l[0]);
    let down = l.iter().find(|w| close(w.to, [0., 0., -1.])).unwrap(); assert!((down.height - 100.).abs() < 1e-6 && (down.foot - 800.).abs() < 1e-3);
    // the same when it stands askew already: the sides are told as they look now
    let s = std::f64::consts::FRAC_1_SQRT_2;
    let l = ways(&[StandsMesh { corners: &p, triangles: &t, matrix: &[1., 0., 0., 5., 0., s, -s, 0., 0., s, s, 9.] }], 30.);
    assert_eq!(l.len(), 6); assert!((l[0].height - 20.).abs() < 1e-4 && l.iter().any(|w| close(w.to, [0., s, -s]) || close(w.to, [0., s, s])), "{l:?}");
}
#[test]
fn a_bracket_lies_on_its_back() {
    // a wall with an arm at its top: standing, the arm hangs; on the back of the wall only the face where the two boxes touch is left
    let (p, t) = boxes(&[([0., 0., 0.], [30., 5., 80.]), ([0., -60., 75.], [30., 0., 80.])]);
    let l = ways(&[StandsMesh { corners: &p, triangles: &t, matrix: &SAME }], 30.);
    let back = l.iter().find(|w| close(w.to, [0., 1., 0.])).unwrap(); assert!(back.hangs <= 150.1 && (back.height - 65.).abs() < 1e-4 && (back.foot - 2400.).abs() < 1e-3, "{back:?}");
    let now = l.iter().find(|w| close(w.to, [0., 0., -1.])).unwrap(); assert!(now.hangs > 1000., "{now:?}");
    let over = l.iter().find(|w| close(w.to, [0., 0., 1.])).unwrap(); assert!(over.hangs == 0. && over.height == 80.);
}
#[test]
fn round_and_broken_things() {
    assert!(ways(&[], 30.).is_empty());
    let bad = [f32::NAN, 0., 0., 1., 0., 0., 0., 1., 0.];
    assert!(ways(&[StandsMesh { corners: &bad, triangles: &[0, 1, 2, 7, 8, 9, -1, 0, 1], matrix: &SAME }], 30.).is_empty());
}
#[test]
fn pins_stay_inside() {
    let square = |a: f64, b: f64, w: f64, h: f64| vec![[a, b], [a + w, b], [a + w, b + h], [a, b + h]];
    let p = pins(&[square(0., 0., 60., 20.)], 5.);
    assert_eq!(p.len(), 2); assert!((p[0][0] - p[1][0]).abs() > 45. && p.iter().all(|p| p[0] > 4.9 && p[0] < 55.1 && p[1] > 4.9 && p[1] < 15.1), "{p:?}");
    assert_eq!(pins(&[square(0., 0., 14., 14.)], 5.).len(), 1);
    assert!(pins(&[square(0., 0., 8., 60.)], 5.).is_empty(), "too thin for any");
    // a tube: nothing in its hole
    let p = pins(&[square(0., 0., 80., 80.), square(15., 15., 50., 50.)], 5.); assert!(p.len() == 2 && p.iter().all(|p| !(p[0] > 10. && p[0] < 70. && p[1] > 10. && p[1] < 70.)), "{p:?}");
    assert!(pins(&[], 5.).is_empty() && pins(&[vec![]], 5.).is_empty() && pins(&[vec![[f64::NAN, 0.]]], 5.).is_empty());
}
#[test]
fn a_huge_part_does_not_take_long() {
    // a wavy slab with half a million triangles
    let n = 500i32; let (mut p, mut t) = (vec![], vec![]);
    for side in 0..2 { for y in 0..=n { for x in 0..=n { let (a, b) = (x as f32 * 0.4, y as f32 * 0.4); p.extend([a, b, if side == 0 { 0. } else { 20. + 5. * (a * 0.3).sin() * (b * 0.2).cos() }]); } } }
    let at = |s: i32, x: i32, y: i32| s * (n + 1) * (n + 1) + y * (n + 1) + x;
    for s in 0..2 { for y in 0..n { for x in 0..n { let (a, b, c, d) = (at(s, x, y), at(s, x + 1, y), at(s, x + 1, y + 1), at(s, x, y + 1)); if s == 0 { t.extend([a, c, b, a, d, c]); } else { t.extend([a, b, c, a, c, d]); } } } }
    let now = std::time::Instant::now();
    let l = ways(&[StandsMesh { corners: &p, triangles: &t, matrix: &SAME }], 30.);
    println!("{:?} {}", now.elapsed(), l.len());
    assert!(!l.is_empty() && now.elapsed().as_secs() < if cfg!(debug_assertions) { 60 } else { 8 }, "{:?}", now.elapsed());
}
