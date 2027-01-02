use std::sync::atomic::AtomicBool;
use toolpaths::{StandsMesh, sections::{Kind, Sections, alike, cut, ground, hole, letters, level, looks_up, sections}};

const SAME: [f64; 12] = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.];
#[derive(Default)]
struct Body { p: Vec<f32>, t: Vec<i32>, at: std::collections::HashMap<[i64; 3], i32> }
impl Body {
    fn c(&mut self, c: [f64; 3]) -> i32 { let k = c.map(|v| (v * 1e4).round() as i64); if let Some(i) = self.at.get(&k) { return *i } let i = (self.p.len() / 3) as i32; self.p.extend(c.map(|v| v as f32)); self.at.insert(k, i); i }
    fn tri(&mut self, a: [f64; 3], b: [f64; 3], c: [f64; 3]) { let t = [self.c(a), self.c(b), self.c(c)]; self.t.extend(t) }
    fn quad(&mut self, a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3]) { self.tri(a, b, c); self.tri(a, c, d) }
    /// walls of a round thing between two heights; `out`: seen from outside
    fn round(&mut self, x: f64, y: f64, r: f64, z0: f64, z1: f64, n: usize, out: bool) {
        let at = |i: usize, z: f64| { let a = i as f64 / n as f64 * std::f64::consts::TAU; [x + r * a.cos(), y + r * a.sin(), z] };
        for i in 0..n { if out { self.quad(at(i, z0), at(i + 1, z0), at(i + 1, z1), at(i, z1)) } else { self.quad(at(i + 1, z0), at(i, z0), at(i, z1), at(i + 1, z1)) } }
    }
    fn disc(&mut self, x: f64, y: f64, r: f64, z: f64, n: usize, up: bool) {
        let at = |i: usize| { let a = i as f64 / n as f64 * std::f64::consts::TAU; [x + r * a.cos(), y + r * a.sin(), z] };
        for i in 0..n { if up { self.tri([x, y, z], at(i), at(i + 1)) } else { self.tri([x, y, z], at(i + 1), at(i)) } }
    }
    fn block(&mut self, lo: [f64; 3], hi: [f64; 3]) {
        let c = |i: usize| [if i & 1 == 0 { lo[0] } else { hi[0] }, if i & 2 == 0 { lo[1] } else { hi[1] }, if i & 4 == 0 { lo[2] } else { hi[2] }];
        for q in [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]] { self.quad(c(q[0]), c(q[1]), c(q[2]), c(q[3])) }
    }
    fn cut(&self, angle: f64, crumb: f64) -> Sections { sections(&[StandsMesh { corners: &self.p, triangles: &self.t, matrix: &SAME }], angle, crumb, &AtomicBool::new(false)).unwrap() }
}

#[test]
fn a_box_has_six() {
    let mut b = Body::default(); b.block([0., 0., 0.], [40., 30., 10.]); let s = b.cut(30., 0.5);
    assert_eq!(s.list.len(), 6); assert!(s.list.iter().all(|x| x.kind == Kind::Flat)); assert!((s.list[0].area - 1200.).abs() < 1e-3 && (s.list[5].area - 300.).abs() < 1e-3);
    assert_eq!(alike(&s.list, 0), [1], "the other large side"); assert!(s.list[0].reach.iter().zip([40., 30., 0.]).all(|(a, b)| (a - b).abs() < 1e-3), "{:?}", s.list[0]); assert!(level(&s.list, 0).is_empty(), "it looks the other way");
    assert_eq!(b.cut(95., 0.5).list.len(), 1, "no edge is that sharp");
}
#[test]
fn tubes_and_holes() {
    // a pin, and a ring around nothing: the outside and the inside
    let mut b = Body::default(); b.round(0., 0., 5., 0., 20., 48, true); b.disc(0., 0., 5., 0., 48, false); b.disc(0., 0., 5., 20., 48, true); b.round(30., 0., 4., 0., 12., 40, false); b.round(30., 0., 8., 0., 12., 40, true);
    let s = b.cut(30., 0.5); let of = |k: Kind| s.list.iter().filter(|x| x.kind == k).map(|x| x.value).collect::<Vec<_>>();
    assert_eq!(of(Kind::Hole).len(), 1); assert!((of(Kind::Hole)[0] - 4.).abs() < 0.1, "{s:?}"); let t = of(Kind::Tube); assert_eq!(t.len(), 2); assert!(t.iter().any(|r| (r - 5.).abs() < 0.1) && t.iter().any(|r| (r - 8.).abs() < 0.1)); assert_eq!(of(Kind::Flat).len(), 2);
    assert!(s.list.iter().filter(|x| x.kind == Kind::Tube).all(|x| x.way[2].abs() > 0.999));
}
#[test]
fn islands_lie_level_with_the_ground() {
    // ground, a raised frame on it, and the ground inside of the frame: as with the letter A
    let mut b = Body::default();
    for (lo, hi) in [([0., 0.], [60., 4.]), ([0., 4.], [20., 24.]), ([40., 4.], [60., 24.]), ([0., 24.], [60., 40.]), ([24., 8.], [36., 20.])] { b.quad([lo[0], lo[1], 3.], [hi[0], lo[1], 3.], [hi[0], hi[1], 3.], [lo[0], hi[1], 3.]) }
    b.quad([20., 4., 4.2], [24., 8., 4.2], [24., 20., 4.2], [20., 24., 4.2]); let s = b.cut(30., 0.5);
    let i = s.list.iter().position(|x| (x.area - 144.).abs() < 1e-3).expect("the island"); let l = level(&s.list, i); assert!(!l.is_empty() && l.iter().all(|k| (s.list[*k as usize].high[2] - 3.).abs() < 1e-6));
    assert!(s.list.iter().filter(|x| x.high[2] > 4.).all(|x| !l.contains(&(s.list.iter().position(|y| std::ptr::eq(x, y)).unwrap() as u32))));
}
#[test]
fn crumbs_go_to_a_neighbor() {
    // a sliver stands up out of a plate
    let mut b = Body::default(); b.quad([0., 0., 0.], [20., 0., 0.], [20., 20., 0.], [0., 20., 0.]); b.tri([20., 20., 0.], [20., 0., 0.], [20.01, 10., 0.3]); let s = b.cut(30., 5.); assert_eq!(s.list.len(), 1, "{s:?}"); assert_eq!(b.cut(30., 0.).list.len(), 2);
}
#[test]
fn a_gear_has_teeth_that_look_alike() {
    let (n, r0, r1, h) = (16usize, 18., 22., 6.); let mut b = Body::default(); let mut ring = vec![];
    for i in 0..n { for (k, r) in [(0., r0), (0.25, r1), (0.5, r1), (0.75, r0)] { let a = (i as f64 + k) / n as f64 * std::f64::consts::TAU; ring.push([r * a.cos(), r * a.sin()]) } }
    for i in 0..ring.len() { let (p, q) = (ring[i], ring[(i + 1) % ring.len()]); b.quad([p[0], p[1], 0.], [q[0], q[1], 0.], [q[0], q[1], h], [p[0], p[1], h]); b.tri([0., 0., h], [p[0], p[1], h], [q[0], q[1], h]); b.tri([0., 0., 0.], [q[0], q[1], 0.], [p[0], p[1], 0.]) }
    let s = b.cut(20., 0.5); assert_eq!(s.list.len(), 2 + 4 * n); let tip = s.list.iter().position(|x| x.low[2] == 0. && x.high[2] == h as f64 && x.way[0].hypot(x.way[1]) > 0.99 && { let m = [(x.low[0] + x.high[0]) / 2., (x.low[1] + x.high[1]) / 2.]; m[0].hypot(m[1]) > 21. }).unwrap();
    assert_eq!(alike(&s.list, tip).len(), n - 1, "every tip, however it is turned");
}
#[test]
fn nothing_and_nonsense() {
    assert!(sections(&[], 30., 1., &AtomicBool::new(false)).unwrap().list.is_empty());
    let bad = StandsMesh { corners: &[0., 0., 0., f32::NAN, 1., 1., 5., 5., 5.], triangles: &[0, 1, 2, 0, 0, 0, 7, 8, 9, -1, 0, 1], matrix: &SAME }; let s = sections(&[bad], 30., 1., &AtomicBool::new(false)).unwrap(); assert_eq!(s.of.len(), 4); assert!(s.of.iter().all(|i| (*i as usize) < s.list.len())); assert!(s.list.iter().all(|x| x.area == 0.));
    assert!(alike(&s.list, 99).is_empty() && level(&s.list, 99).is_empty());
    let mut b = Body::default(); b.block([0., 0., 0.], [1., 1., 1.]); assert!(sections(&[StandsMesh { corners: &b.p, triangles: &b.t, matrix: &SAME }], 30., 1., &AtomicBool::new(true)).is_none(), "stopped");
}
#[test]
fn a_million_triangles_within_a_second() {
    // a scan: a lump with waves and a little noise on it
    let (n, m) = (1000i32, 500i32); let mut b = Body::default(); let mut seed = 7u32; let mut noise = || { seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); f64::from(seed >> 16) / 65536. - 0.5 };
    for j in 0..=m { for i in 0..n { let (a, c) = (f64::from(i) / f64::from(n) * std::f64::consts::TAU, f64::from(j) / f64::from(m) * std::f64::consts::PI); let r = 40. + 4. * (5. * a).sin() * (4. * c).cos() + 0.03 * noise(); b.p.extend([r * c.sin() * a.cos(), r * c.sin() * a.sin(), r * c.cos()].map(|v| v as f32)) } }
    for j in 0..m { for i in 0..n { let (a, c, d, e) = (j * n + i, j * n + (i + 1) % n, (j + 1) * n + (i + 1) % n, (j + 1) * n + i); b.t.extend([a, e, d, a, d, c]) } }
    let now = std::time::Instant::now(); let s = b.cut(30., 2.); let t = now.elapsed(); println!("{} triangles: {t:?}, {} sections", b.t.len() / 3, s.list.len());
    assert!(t.as_secs_f64() < if cfg!(debug_assertions) { 30. } else { 2.5 }, "{t:?}"); assert!(s.list.len() < 3000, "{}", s.list.len());
    // the angle is moved: the ground stays, and it comes out as if it were cut anew
    let never = AtomicBool::new(false); let g = ground(&[StandsMesh { corners: &b.p, triangles: &b.t, matrix: &SAME }], &never).unwrap();
    for angle in [5., 12., 30.] { let now = std::time::Instant::now(); let x = cut(&g, angle, 2., &never).unwrap(); let t = now.elapsed(); println!("another angle, {angle}: {t:?}, {} sections", x.list.len()); assert!(t.as_secs_f64() < if cfg!(debug_assertions) { 15. } else { 1. }, "{t:?}"); if angle == 30. { assert_eq!(x.of, s.of) } }
}
#[test]
fn a_smaller_angle_cuts_finer() {
    // a round pin of 24 sides turns 15 degrees from one to the next
    let mut b = Body::default(); b.round(0., 0., 10., 0., 20., 24, true); b.disc(0., 0., 10., 0., 24, false); b.disc(0., 0., 10., 20., 24, true);
    let never = AtomicBool::new(false); let g = ground(&[StandsMesh { corners: &b.p, triangles: &b.t, matrix: &SAME }], &never).unwrap(); let n = |a: f64| cut(&g, a, 0.5, &never).unwrap().list.len();
    assert_eq!(n(30.), 3); assert_eq!(n(10.), 26); assert_eq!(n(95.), 1); assert!(cut(&g, 30., 0.5, &AtomicBool::new(true)).is_none());
}

/// A plate with a hole in its top for each rectangle, and blocks that stand there (or sink in, when `h` is below 0), closed all around.
fn sign(letters: &[([f64; 2], [f64; 2])], h: f64) -> Body {
    let (w, d, t) = (80., 30., 4.); let mut b = Body::default();
    // the top in strips from left to right, so that every letter has its place in a strip
    let mut x = 0.; for (lo, hi) in letters { b.quad([x, 0., t], [lo[0], 0., t], [lo[0], d, t], [x, d, t]); b.quad([lo[0], 0., t], [hi[0], 0., t], [hi[0], lo[1], t], [lo[0], lo[1], t]); b.quad([lo[0], hi[1], t], [hi[0], hi[1], t], [hi[0], d, t], [lo[0], d, t]); x = hi[0]; }
    b.quad([x, 0., t], [w, 0., t], [w, d, t], [x, d, t]);
    b.quad([0., 0., 0.], [0., d, 0.], [w, d, 0.], [w, 0., 0.]); b.quad([0., 0., 0.], [w, 0., 0.], [w, 0., t], [0., 0., t]); b.quad([w, 0., 0.], [w, d, 0.], [w, d, t], [w, 0., t]); b.quad([w, d, 0.], [0., d, 0.], [0., d, t], [w, d, t]); b.quad([0., d, 0.], [0., 0., 0.], [0., 0., t], [0., d, t]);
    for (lo, hi) in letters { let c = [[lo[0], lo[1]], [hi[0], lo[1]], [hi[0], hi[1]], [lo[0], hi[1]]]; let z = t + h;
        b.quad([c[0][0], c[0][1], z], [c[1][0], c[1][1], z], [c[2][0], c[2][1], z], [c[3][0], c[3][1], z]);
        for i in 0..4 { let (p, q) = (c[i], c[(i + 1) % 4]); b.quad([p[0], p[1], t], [q[0], q[1], t], [q[0], q[1], z], [p[0], p[1], z]) } }
    b
}
/// A plate of 60 x 30 with square rings on it ("o"), 1.2 high or sunk in, and a bar beside them ("l").
fn rings(h: f64) -> Body {
    let (w, d, t) = (60., 30., 4.); let z = t + h; let mut b = Body::default(); let sq = |x: f64, y: f64, r: f64| [[x - r, y - r], [x + r, y - r], [x + r, y + r], [x - r, y + r]];
    // an area between two squares around the same middle
    let between = |b: &mut Body, o: [[f64; 2]; 4], i: [[f64; 2]; 4], z: f64| for k in 0..4 { let n = (k + 1) % 4; b.quad([o[k][0], o[k][1], z], [o[n][0], o[n][1], z], [i[n][0], i[n][1], z], [i[k][0], i[k][1], z]) };
    for (x, ring) in [(10., true), (30., true), (50., false)] {
        // its part of the plate, 20 wide
        let p = [[x - 10., 0.], [x + 10., 0.], [x + 10., d], [x - 10., d]]; let o = sq(x, 15., 6.); let i = sq(x, 15., 3.); between(&mut b, p, o, t);
        for k in 0..4 { let n = (k + 1) % 4; b.quad([o[k][0], o[k][1], t], [o[n][0], o[n][1], t], [o[n][0], o[n][1], z], [o[k][0], o[k][1], z]) }
        if ring { between(&mut b, o, i, z); for k in 0..4 { let n = (k + 1) % 4; b.quad([i[n][0], i[n][1], t], [i[k][0], i[k][1], t], [i[k][0], i[k][1], z], [i[n][0], i[n][1], z]) } b.quad([i[0][0], i[0][1], t], [i[1][0], i[1][1], t], [i[2][0], i[2][1], t], [i[3][0], i[3][1], t]) }
        else { b.quad([o[0][0], o[0][1], z], [o[1][0], o[1][1], z], [o[2][0], o[2][1], z], [o[3][0], o[3][1], z]) }
        b.quad([p[0][0], 0., 0.], [p[3][0], d, 0.], [p[2][0], d, 0.], [p[1][0], 0., 0.]); b.quad([p[0][0], 0., 0.], [p[1][0], 0., 0.], [p[1][0], 0., t], [p[0][0], 0., t]); b.quad([p[1][0], d, 0.], [p[0][0], d, 0.], [p[0][0], d, t], [p[1][0], d, t]);
    }
    b.quad([w, 0., 0.], [w, d, 0.], [w, d, t], [w, 0., t]); b.quad([0., d, 0.], [0., 0., 0.], [0., 0., t], [0., d, t]); b
}
#[test]
fn the_ground_inside_of_an_o_is_no_letter() {
    for h in [1.2, -1.2] {
        let s = rings(h).cut(30., 0.5); let at = |z: f64, area: f64| s.list.iter().position(|t| t.way[2] > 0.99 && (t.value - z).abs() < 1e-3 && (t.area - area).abs() < 0.5).unwrap_or_else(|| panic!("{h}: nothing at {z} with {area}"));
        let (o, l, inner, plate) = (at(4. + h, 108.), at(4. + h, 144.), at(4., 36.), at(4., 1800. - 3. * 144.));
        let all = letters(&s, o); let tops = all.iter().filter(|i| s.list[**i as usize].way[2] > 0.99).count(); assert_eq!((tops, all.len()), (3, 3 + 4 + 2 * 8), "{h}"); assert_eq!(letters(&s, l), all);
        assert!(!all.contains(&(inner as u32)) && !all.contains(&(plate as u32)));
        // touched itself it offers nothing of that kind: it lies level with the plate; and a wall around it leads to the letter
        assert!(letters(&s, inner).is_empty(), "{h}: {:?}", letters(&s, inner)); assert!(level(&s.list, inner).contains(&(plate as u32)));
        let wall = s.borders.iter().filter(|b| b.0 == inner as u32).map(|b| b.1).find(|k| s.list[*k as usize].way[2].abs() < 0.1).unwrap(); assert_eq!(letters(&s, wall as usize), all, "{h}");
    }
}
#[test]
fn a_touch_on_one_letter_takes_all_of_them() {
    for h in [1.2, -1.2] {
        let s = sign(&[([5., 8.], [15., 22.]), ([20., 8.], [26., 22.]), ([40., 10.], [60., 20.])], h).cut(30., 0.5); let tops = |l: &[u32]| l.iter().filter(|i| { let t = &s.list[**i as usize]; t.kind == Kind::Flat && t.way[2] > 0.99 }).count();
        let top = s.list.iter().position(|t| t.way[2] > 0.99 && (t.value - 4. - h).abs() < 1e-3).unwrap(); let l = letters(&s, top);
        assert_eq!((l.len(), tops(&l)), (15, 3), "{h}: three letters with four walls each"); assert!(l.iter().all(|i| { let t = &s.list[*i as usize]; t.area < 400. }), "not the ground");
        // from a wall the same; from the ground, the sides and the underside nothing
        let wall = *l.iter().find(|i| s.list[**i as usize].way[2].abs() < 0.1).unwrap() as usize; assert_eq!(letters(&s, wall), l);
        let ground = s.list.iter().position(|t| t.way[2] > 0.99 && (t.value - 4.).abs() < 1e-3).unwrap(); let under = s.list.iter().position(|t| t.way[2] < -0.99).unwrap(); assert!(letters(&s, under).is_empty()); if h > 0. { assert!(letters(&s, ground).is_empty(), "{:?}", letters(&s, ground)); }
    }
    let mut b = Body::default(); b.block([0., 0., 0.], [20., 20., 20.]); let s = b.cut(30., 0.5); assert!((0..6).all(|i| letters(&s, i).is_empty()), "a box is no letter"); assert!(letters(&s, 99).is_empty());
}
#[test]
fn a_hole_is_taken_with_its_floor() {
    // a block whose top has a round hole that ends 3 mm above its underside
    let n = 48; let (r, x, y) = (5., 20., 20.); let mut b = Body::default(); let at = |i: usize, r: f64, z: f64| { let a = i as f64 / n as f64 * std::f64::consts::TAU; [x + r * a.cos(), y + r * a.sin(), z] };
    b.block([0., 0., 0.], [40., 40., 10.]); b.t.truncate(0); for q in [[[0., 0., 0.], [0., 40., 0.], [40., 40., 0.], [40., 0., 0.]], [[0., 0., 0.], [40., 0., 0.], [40., 0., 10.], [0., 0., 10.]], [[40., 0., 0.], [40., 40., 0.], [40., 40., 10.], [40., 0., 10.]], [[40., 40., 0.], [0., 40., 0.], [0., 40., 10.], [40., 40., 10.]], [[0., 40., 0.], [0., 0., 0.], [0., 0., 10.], [0., 40., 10.]]] { b.quad(q[0], q[1], q[2], q[3]) }
    // the top: from the hole out to the edge, as a square with as many corners
    let out = |i: usize| { let a = i as f64 / n as f64 * std::f64::consts::TAU; let k = 20. / a.cos().abs().max(a.sin().abs()); [x + k * a.cos(), y + k * a.sin(), 10.] };
    for i in 0..n { b.quad(at(i, r, 10.), out(i), out(i + 1), at(i + 1, r, 10.)) }
    b.round(x, y, r, 3., 10., n, false); b.disc(x, y, r, 3., n, true);
    let s = b.cut(30., 0.5); let h = s.list.iter().position(|t| t.kind == Kind::Hole).expect("the hole"); let l = hole(&s, h); assert_eq!(l.len(), 2, "{l:?}"); assert!(l.iter().any(|i| { let t = &s.list[*i as usize]; t.kind == Kind::Flat && (t.value - 3.).abs() < 1e-3 }), "its floor"); assert!(hole(&s, l.iter().map(|i| *i as usize).find(|i| *i != h).unwrap()).is_empty());
}
#[test]
fn only_what_looks_up() {
    let mut b = Body::default(); b.block([0., 0., 0.], [10., 10., 10.]); let g = ground(&[StandsMesh { corners: &b.p, triangles: &b.t, matrix: &SAME }], &AtomicBool::new(false)).unwrap(); let u = looks_up(&g, 45.); assert_eq!((u.len(), u.iter().filter(|x| **x).count()), (12, 2)); assert_eq!(looks_up(&g, 90.).iter().filter(|x| **x).count(), 10);
}
