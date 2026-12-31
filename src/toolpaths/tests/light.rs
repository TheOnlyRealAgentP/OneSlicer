use toolpaths::light::{Columns, Corner, HIDDEN, INNER, Ribbons, SURFACE, THIN, WALL, Wanted};
use toolpaths::{Kind, Store};

const COLUMNS: Columns = Columns { position: [0, 1, 2], height: 3, width: 4, look: 5, layer: 6 };
const EXTRUDE: u32 = 10 << 8;
const TRAVEL: u32 = 8 << 8;

struct Print {
    store: Store,
    rows: Vec<([f32; 3], u32, u32)>,
}
impl Print {
    fn new() -> Self {
        Print { store: Store::new(&[Kind::Float, Kind::Float, Kind::Float, Kind::Float, Kind::Float, Kind::Bits, Kind::Bits]), rows: vec![] }
    }
    fn add(&mut self, at: [f32; 3], look: u32, layer: u32) {
        self.store.push(&[at[0].to_bits(), at[1].to_bits(), at[2].to_bits(), 0.2f32.to_bits(), 0.42f32.to_bits(), look, layer]);
        self.rows.push((at, look, layer));
    }
    /// a line as the slicer writes it: its first point stands there twice, once as the end of the way to it
    fn line(&mut self, points: &[[f32; 3]], look: u32, layer: u32) {
        self.add(points[0], TRAVEL, layer);
        for p in points {
            self.add(*p, look, layer);
        }
    }
}
fn kinds() -> Vec<u8> {
    let mut k = vec![HIDDEN; 1 << 16];
    k[(EXTRUDE | 1) as usize] = WALL;
    k[(EXTRUDE | 2) as usize] = SURFACE;
    k[(EXTRUDE | 3) as usize] = INNER;
    k
}
fn wanted(kinds: &[u8]) -> Wanted<'_> {
    Wanted { columns: COLUMNS, kinds, seen: &[], tolerance: 0.1, thin: 0.05, merge: 1, layers: 40, low: LOW, step: STEP }
}
const LOW: [f32; 3] = [-40., -40., 0.];
const STEP: f32 = 80. / 65535.;
fn at(c: &Corner) -> [f32; 3] {
    [0, 1, 2].map(|k| LOW[k] + f32::from(c.position[k]) * STEP)
}
fn ring(r: f32, z: f32, n: usize) -> Vec<[f32; 3]> {
    (0..=n).map(|i| { let a = (i % n) as f32 / n as f32 * std::f32::consts::TAU; [r * a.cos(), r * a.sin(), z] }).collect()
}
fn print() -> Print {
    let mut p = Print::new();
    for layer in 0..40 {
        let z = 0.2 * (layer + 1) as f32;
        p.line(&ring(20. + layer as f32 * 0.1, z, 700), EXTRUDE | 1, layer);
        p.line(&(0..30).map(|i| [if i % 2 == 0 { -10. } else { 10. }, i as f32 * 0.4, z]).collect::<Vec<_>>(), EXTRUDE | 3, layer);
        if layer == 39 {
            p.line(&(0..60).map(|i| [if i / 2 % 2 == 0 { -10. } else { 10. }, (i / 2) as f32 * 0.4, z]).collect::<Vec<_>>(), EXTRUDE | 2, layer);
        }
    }
    p.store.finish();
    p
}
fn distance(p: [f32; 3], a: [f32; 3], b: [f32; 3]) -> f32 {
    let (d, e) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
    let l = d[0] * d[0] + d[1] * d[1];
    let t = if l > 0. { ((d[0] * e[0] + d[1] * e[1]) / l).clamp(0., 1.) } else { 0. };
    ((e[0] - t * d[0]).powi(2) + (e[1] - t * d[1]).powi(2)).sqrt()
}

#[test]
fn ribbons_stay_near_their_lines_and_need_far_fewer_points() {
    let p = print();
    let k = kinds();
    let r = Ribbons::of(&p.store, &wanted(&k), 0, p.store.len());
    assert_eq!(r.starts.each_ref().map(Vec::len), [40, 1, 40]);
    assert!(r.corners[0].len() < 40 * 2 * 60, "a ring of 700 points needs about 40: {}", r.corners[0].len());
    for (list, wall) in [(0, 1), (2, 3)] {
        for (n, start) in r.starts[list].iter().enumerate() {
            let end = r.starts[list].get(n + 1).map_or(r.corners[list].len(), |s| s.corner as usize);
            let line: Vec<_> = r.corners[list][start.corner as usize..end].iter().filter(|c| c.half[1] > 0).map(at).collect();
            let mut row = start.id as usize;
            assert_eq!(p.rows[row].1 & 0xff, wall);
            while row < p.rows.len() && p.rows[row].1 == p.rows[start.id as usize].1 {
                let near = line.windows(2).map(|w| distance(p.rows[row].0, w[0], w[1])).fold(f32::MAX, f32::min);
                assert!(near < 0.102, "row {row} is {near} mm off");
                row += 1;
            }
            let (first, last) = (p.rows[start.id as usize].0, p.rows[row - 1].0);
            for (a, b) in [(line[0], first), (line[line.len() - 1 - usize::from(n + 1 < r.starts[list].len())], last)] { assert!((a[0] - b[0]).abs() < 0.001 && (a[1] - b[1]).abs() < 0.001, "it begins and ends where the line does: {a:?} {b:?}"); }
        }
    }
    let c = r.corners[0][4];
    assert_eq!((c.half, (at(&c)[2] * 100.).round(), r.corners[0][5].half), ([860, 410], 10., [860, -410]), "in the middle of its height");
    let long = (f32::from(c.across[0]).powi(2) + f32::from(c.across[1]).powi(2)).sqrt() / 8192.;
    assert!((0.99..1.1).contains(&long), "{long}");
}
#[test]
fn parts_make_the_same_as_the_whole() {
    let p = print();
    let k = kinds();
    let whole = Ribbons::of(&p.store, &wanted(&k), 0, p.store.len());
    for size in [1024, 3072, 7 * 1024] {
        let parts = (0..p.store.len().div_ceil(size)).map(|i| Ribbons::of(&p.store, &wanted(&k), i * size, ((i + 1) * size).min(p.store.len()))).collect();
        let r = Ribbons::join(parts);
        assert_eq!(r.corners, whole.corners, "{size}");
        for list in 0..3 { assert_eq!(r.ids[list].len(), r.corners[list].len()); }
        assert_eq!(r.starts, whole.starts, "{size}");
    }
}
#[test]
fn a_part_of_the_print_is_one_piece_of_each_list() {
    let p = print();
    let k = kinds();
    let r = Ribbons::of(&p.store, &wanted(&k), 0, p.store.len());
    let row = p.rows.iter().position(|r| r.2 == 17).unwrap() as u32;
    let corner = r.before(0, row);
    assert!(r.corners[0][..corner - 1].iter().all(|c| c.layer < 17) && r.corners[0][corner..].iter().all(|c| c.layer >= 17));
    assert_eq!(r.before(0, u32::MAX), r.corners[0].len());
    let mut dropped = Ribbons::join(vec![r]);
    let end = dropped.corners[0].len();
    dropped.drop_corners();
    assert_eq!((dropped.before(0, row), dropped.before(0, u32::MAX), dropped.before(1, 0)), (corner, end, 0));
    assert_eq!(Ribbons::default().before(2, 5), 0);
}
#[test]
fn walls_of_several_layers_become_one() {
    let p = print();
    let k = kinds();
    let r = Ribbons::of(&p.store, &Wanted { merge: 3, ..wanted(&k) }, 0, p.store.len());
    assert_eq!(r.starts.each_ref().map(Vec::len), [14, 0, 0], "13 times three layers, and the last one");
    let of = |n: usize| r.corners[0][r.starts[0][n].corner as usize];
    assert_eq!((of(0).layer, of(0).half[1], (at(&of(0))[2] * 100.).round()), (2, 1229, 30.));
    assert_eq!((of(13).layer, of(13).half[1]), (39, 410));
}
#[test]
fn moves_without_material_are_thin() {
    let mut p = Print::new();
    p.add([0., 0., 1.], TRAVEL, 0);
    p.add([5., 0., 1.], TRAVEL, 0);
    p.add([5., 5., 1.4], TRAVEL, 0);
    p.store.finish();
    let mut k = kinds();
    assert!(Ribbons::of(&p.store, &wanted(&k), 0, 3).corners.iter().all(Vec::is_empty));
    k[TRAVEL as usize] = THIN;
    let r = Ribbons::of(&p.store, &wanted(&k), 0, 3);
    assert_eq!(r.corners[1].len(), 6);
    assert_eq!((at(&r.corners[1][0]).map(|v| (v * 100.).round()), r.corners[1][0].half, &r.ids[1][..]), ([0., 0., 100.], [205, 205], &[0, 0, 1, 1, 2, 2][..]));
}
#[test]
fn odd_lines_do_no_harm() {
    let mut p = Print::new();
    // back and forth on one line, a point that is there three times, a line of one point, and values that are none
    p.line(&[[0., 0., 0.2], [10., 0., 0.2], [2., 0., 0.2], [2., 0., 0.2], [2., 0., 0.2], [12., 0., 0.2]], EXTRUDE | 1, 0);
    p.line(&[[3., 3., 0.2]], EXTRUDE | 1, 0);
    p.line(&[[f32::NAN, 0., 0.2], [1., f32::INFINITY, 0.2]], EXTRUDE | 1, 0);
    p.store.finish();
    let k = kinds();
    let r = Ribbons::of(&p.store, &wanted(&k), 0, p.store.len());
    let x: Vec<f32> = r.corners[0].iter().take(8).step_by(2).map(|c| at(c)[0].round()).collect();
    assert_eq!(x, [0., 10., 2., 12.], "every turn is there");
    assert!(Ribbons::of(&Store::new(&[Kind::Bits; 7]), &wanted(&k), 0, 0).starts.iter().all(Vec::is_empty));
}

#[test]
fn what_nothing_covers_is_seen() {
    let k = kinds();
    let bits = |s: &[u64]| -> Vec<u32> { (0..s.len() as u32 * 64).filter(|i| s[*i as usize / 64] >> (i % 64) & 1 == 1).collect() };
    let square = |z: f32, from: f32, to: f32| (0..=((to - from) / 0.4) as i32).flat_map(|i| { let y = from + i as f32 * 0.4; let l = [[from, y, z], [to, y, z]]; if i % 2 == 0 { l } else { [l[1], l[0]] } }).collect::<Vec<_>>();
    // three layers of filling and a lid over the left half; the floor is filling, too
    let mut p = Print::new();
    for layer in 0..3 {
        p.line(&square(0.2 * (layer + 1) as f32, 0., 20.), EXTRUDE | 3, layer);
    }
    p.line(&square(0.8, 0., 10.).into_iter().map(|q| [q[0], q[1] * 2., q[2]]).collect::<Vec<_>>(), EXTRUDE | 2, 3);
    p.store.finish();
    let seen = bits(&toolpaths::exposure::seen_from_outside(&p.store, COLUMNS, &k));
    let layer_of = |row: u32| p.rows[row as usize].2;
    assert!(seen.iter().all(|&r| layer_of(r) != 1 && layer_of(r) != 3), "the middle is hidden, the lid is no inside");
    assert!(seen.iter().filter(|&&r| layer_of(r) == 0).count() > 45 && seen.iter().filter(|&&r| layer_of(r) == 2).count() > 45, "from below and from above");
    // a print whose filling lies open is seen to the ground, through the gaps
    let mut p = Print::new();
    for layer in 0..5 {
        let line = if layer % 2 == 0 { vec![[1., 5., 0.], [9., 5., 0.]] } else { vec![[5., 1., 0.], [5., 9., 0.]] };
        p.line(&line, EXTRUDE | 3, layer);
        p.line(&[[0., 0., 0.], [10., 10., 0.]], EXTRUDE | 1, layer);
    }
    p.store.finish();
    assert_eq!(bits(&toolpaths::exposure::seen_from_outside(&p.store, COLUMNS, &k)).len(), 5, "beside the lines over it each one is seen, down to the ground");
    let empty = Store::new(&[Kind::Bits; 7]);
    assert!(toolpaths::exposure::seen_from_outside(&empty, COLUMNS, &k).is_empty());
    // and the light picture keeps such lines among those that are always drawn
    let p = print();
    let seen = toolpaths::exposure::seen_from_outside(&p.store, COLUMNS, &k);
    let r = Ribbons::of(&p.store, &Wanted { seen: &seen, ..wanted(&k) }, 0, p.store.len());
    assert_eq!(r.starts.each_ref().map(Vec::len), [40, 41, 0], "no wall is around this filling, so each layer of it is seen at its edge");
}
