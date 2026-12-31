//! Joining and cutting as the design tool uses it.

use solidkit::combine::{Effect, Op, combine, cut, cut_all, join_all, split, split_by_plane};
use solidkit::make::{Detail, ball, cuboid, cylinder};
use solidkit::{ErrorKind, Job, Limits, Solid, Surface, Transform, Vec3, vec3};

const D: Detail = Detail::NORMAL;

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-4 * b.abs().max(1.0), "{a} instead of {b}");
}

#[test]
fn effects_are_told() {
    let j = Job::new();
    let a = cuboid(vec3(10.0, 10.0, 10.0), 1).unwrap();
    let far = a.moved(vec3(50.0, 0.0, 0.0)).unwrap();
    let small = cuboid(vec3(2.0, 2.0, 2.0), 2).unwrap().moved(vec3(3.0, 3.0, 3.0)).unwrap();
    let of = |a: &Solid, b: &Solid, op| combine(a, b, op, &j).unwrap().effect;
    assert_eq!(of(&a, &far, Op::Cut), Effect::Nothing);
    assert_eq!(of(&a, &far, Op::Common), Effect::Empty);
    assert_eq!(of(&a, &far, Op::Join), Effect::Changed);
    assert_eq!(of(&small, &a, Op::Cut), Effect::Empty);
    assert_eq!(of(&a, &small, Op::Join), Effect::Nothing);
    assert_eq!(of(&small, &a, Op::Common), Effect::Nothing);
    assert_eq!(of(&a, &a.moved(vec3(10.0, 0.0, 0.0)).unwrap(), Op::Cut), Effect::Nothing);
    assert_eq!(of(&a, &Solid::empty(), Op::Cut), Effect::Nothing);
    assert_eq!(of(&Solid::empty(), &a, Op::Common), Effect::Empty);
}

#[test]
fn many_at_once() {
    let j = Job::new();
    let plate = cuboid(vec3(100.0, 100.0, 4.0), 1).unwrap();
    let hole = cylinder(3.0, 4.0, D, 2).unwrap();
    let holes: Vec<Solid> =
        (0..81).map(|i| hole.moved(vec3(10.0 + 10.0 * (i % 9) as f64, 10.0 + 10.0 * (i / 9) as f64, 0.0)).unwrap()).collect();
    let r = cut_all(&plate, &holes, &j).unwrap().solid;
    near(r.volume(), 40_000.0 - 81.0 * hole.volume());
    // All 81 walls come from step 2 but lie on different cylinders.
    assert_eq!(r.patches().len(), 6 + 81);
    near(join_all(&holes, &j).unwrap().solid.volume(), 81.0 * hole.volume());
    assert_eq!(join_all(&holes, &j).unwrap().solid.pieces().len(), 81);
    assert!(join_all(&[], &j).unwrap().solid.is_empty());
    // A row of boxes that touch grows together to one box.
    let row: Vec<Solid> =
        (0..7).map(|i| cuboid(vec3(1.0, 2.0, 3.0), i).unwrap().moved(vec3(i as f64, 0.0, 0.0)).unwrap()).collect();
    let r = join_all(&row, &j).unwrap().solid;
    assert_eq!((r.positions().len(), r.patches().len()), (8, 6));
    assert_eq!(r.patches().iter().find(|p| p.origin.role == 1).unwrap().also.len(), 6);
}

#[test]
fn planes_split() {
    let j = Job::new();
    let b = ball(10.0, D, 1).unwrap();
    for (p, n) in [
        (Vec3::ZERO, Vec3::Z),
        (vec3(1.0, 2.0, 3.0), vec3(1.0, 1.0, 1.0)),
        (vec3(0.0, 0.0, 9.9999), Vec3::Z),
        (vec3(4.0, 0.0, 0.0), -Vec3::X),
    ] {
        let (up, down) = split_by_plane(&b, p, n, 7, &j).unwrap();
        near(up.solid.volume() + down.solid.volume(), b.volume());
        for (s, side) in [(&up.solid, -1.0), (&down.solid, 1.0)] {
            let f = s.patches().iter().find(|p| p.origin.step == 7).expect("the cut face");
            assert_eq!(f.origin.role, 0);
            let Surface::Plane { normal, .. } = f.surface else { panic!() };
            assert!(normal.dot(n.unit()) * side > 0.999, "the plane of a face looks out of the solid");
        }
    }
    let (up, down) = split_by_plane(&b, vec3(0.0, 0.0, 10.0), Vec3::Z, 7, &j).unwrap();
    assert_eq!((up.effect, down.effect), (Effect::Empty, Effect::Nothing));
    assert_eq!(split_by_plane(&b, Vec3::ZERO, Vec3::ZERO, 7, &j).unwrap_err().kind, ErrorKind::BadInput);
}

#[test]
fn pieces_keep_their_cavities() {
    let j = Job::new();
    let big = cuboid(Vec3::splat(20.0), 1).unwrap();
    let hollow = cut(&big, &ball(5.0, D, 2).unwrap().moved(Vec3::splat(10.0)).unwrap(), &j).unwrap().solid;
    let inner = ball(2.0, D, 3).unwrap().moved(Vec3::splat(10.0)).unwrap();
    let all = join_all(&[hollow.clone(), inner.clone(), big.moved(vec3(30.0, 0.0, 0.0)).unwrap()], &j).unwrap().solid;
    let p = all.pieces();
    assert_eq!(p.len(), 3);
    near(p[0].volume(), 8000.0);
    near(p[1].volume(), hollow.volume());
    near(p[2].volume(), inner.volume());
}

#[test]
fn stops_wherever_it_is_told_to() {
    let (a, b) = (ball(10.0, D, 1).unwrap(), ball(10.0, D, 1).unwrap().moved(vec3(3.0, 4.0, 5.0)).unwrap());
    let j = Job::new();
    let all = split(&a, &b, &j).map(|_| j.checks()).unwrap();
    assert!(all > 5);
    for n in 0..all {
        let j = Job::new();
        j.cancel_after_checks(n);
        assert_eq!(split(&a, &b, &j).unwrap_err().kind, ErrorKind::Canceled);
    }
    let j = Job::with_limits(Limits { triangles: 100, ..Limits::default() });
    assert_eq!(combine(&a, &b, Op::Join, &j).unwrap_err().kind, ErrorKind::TooLarge);
}

#[test]
fn same_bits_with_any_number_of_threads() {
    let t = Transform::turned(Vec3::ZERO, vec3(1.0, 2.0, 3.0), 31.0);
    let run = || {
        let a = ball(50.0, Detail { height: 0.002, angle: 1.0 }, 1).unwrap();
        let b = a.transformed(&t).unwrap().moved(vec3(20.0, 30.0, 10.0)).unwrap();
        combine(&a, &b, Op::Join, &Job::new()).unwrap().solid.fingerprint()
    };
    let with = |n| rayon::ThreadPoolBuilder::new().num_threads(n).build().unwrap().install(run);
    let one = with(1);
    assert!(with(2) == one && with(7) == one && with(16) == one);
}

/// Many threads ask the same new solid for its search tree while they work on it.
#[test]
fn sharing_a_solid_between_threads_does_not_lock_up() {
    let (done, wait) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        use rayon::prelude::*;
        for k in 0..40 {
            let a = ball(50.0, Detail { height: 0.002, angle: 1.5 }, 1).unwrap().moved(vec3(k as f64, 0.0, 0.0)).unwrap();
            (0..64).into_par_iter().for_each(|i| {
                assert!(a.contains(vec3(k as f64, i as f64 * 0.1, 0.0)) && !a.faces().is_empty());
            });
        }
        done.send(()).unwrap();
    });
    wait.recv_timeout(std::time::Duration::from_secs(120)).expect("locked up");
}
