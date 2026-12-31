//! The basic shapes have the right size, and combining simple ones gives the right volume.

use solidkit::combine::{Effect, Op, combine};
use solidkit::make::{Detail, ball, cone, cuboid, cylinder, ring, tube, wedge};
use solidkit::{Job, Solid, Transform, Vec3, vec3};
use std::f64::consts::PI;

const D: Detail = Detail { height: 0.001, angle: 3.0 };

fn close(a: f64, b: f64, part: f64) {
    assert!((a - b).abs() <= part * b.abs().max(1e-9), "{a} instead of {b}");
}

#[test]
fn shapes_have_their_volume() {
    close(cuboid(vec3(1.0, 2.0, 3.0), 1).unwrap().volume(), 6.0, 1e-12);
    close(wedge(vec3(4.0, 2.0, 3.0), 1.0, 1).unwrap().volume(), 15.0, 1e-12);
    close(wedge(vec3(4.0, 2.0, 3.0), 0.0, 1).unwrap().volume(), 12.0, 1e-12);
    close(wedge(vec3(4.0, 2.0, 3.0), 7.0, 1).unwrap().volume(), 33.0, 1e-12);
    close(cylinder(5.0, 3.0, D, 1).unwrap().volume(), PI * 75.0, 1e-3);
    close(cone(5.0, 2.0, 3.0, D, 1).unwrap().volume(), PI * (25.0 + 10.0 + 4.0), 1e-3);
    close(cone(5.0, 0.0, 3.0, D, 1).unwrap().volume(), PI * 25.0, 1e-3);
    close(cone(0.0, 5.0, 3.0, D, 1).unwrap().volume(), PI * 25.0, 1e-3);
    close(tube(5.0, 4.0, 3.0, D, 1).unwrap().volume(), PI * 27.0, 2e-3);
    close(ball(5.0, D, 1).unwrap().volume(), PI * 500.0 / 3.0, 2e-3);
    close(ring(5.0, 1.0, D, 1).unwrap().volume(), 2.0 * PI * PI * 5.0, 3e-3);
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY, 1e9] {
        assert!(cuboid(vec3(1.0, bad, 1.0), 0).is_err());
        assert!(
            cylinder(bad, 1.0, D, 0).is_err()
                && ball(bad, D, 0).is_err()
                && ring(bad, 1.0, D, 0).is_err()
                && ring(1.0, bad, D, 0).is_err()
        );
    }
}

fn run(a: &Solid, b: &Solid) -> [f64; 3] {
    let j = Job::new();
    [Op::Join, Op::Cut, Op::Common].map(|op| combine(a, b, op, &j).unwrap().solid.volume())
}

#[test]
fn two_boxes() {
    let a = cuboid(vec3(2.0, 2.0, 2.0), 1).unwrap();
    for turn in [0.0, 17.0] {
        let t = Transform::turned(vec3(0.3, 0.2, 0.1), vec3(1.0, 2.0, 3.0), turn);
        for (shift, common) in [
            (vec3(1.0, 1.0, 1.0), 1.0),
            (vec3(1.0, 0.0, 0.0), 4.0),
            (vec3(1.0, 1.0, 0.0), 2.0),
            (vec3(2.0, 0.0, 0.0), 0.0),
            (vec3(2.0, 2.0, 0.0), 0.0),
            (vec3(2.0, 2.0, 2.0), 0.0),
            (vec3(2.0, 1.0, 0.0), 0.0),
            (vec3(5.0, 0.0, 0.0), 0.0),
            (vec3(0.0, 0.0, 0.0), 8.0),
            (vec3(0.5, 0.7, 0.9), 1.5 * 1.3 * 1.1),
        ] {
            let b = cuboid(vec3(2.0, 2.0, 2.0), 2).unwrap().moved(shift).unwrap();
            let (a, b) = (a.transformed(&t).unwrap(), b.transformed(&t).unwrap());
            let v = run(&a, &b);
            let want = [16.0 - common, 8.0 - common, common];
            for i in 0..3 {
                assert!((v[i] - want[i]).abs() < 1e-5, "turn {turn} shift {shift:?}: {v:?} instead of {want:?}");
            }
        }
    }
}

#[test]
fn flush_boxes_leave_no_scars() {
    let j = Job::new();
    let a = cuboid(vec3(2.0, 2.0, 2.0), 1).unwrap();
    let b = cuboid(vec3(2.0, 2.0, 2.0), 2).unwrap().moved(vec3(2.0, 0.0, 0.0)).unwrap();
    for turn in [0.0, 33.0] {
        let t = Transform::turned(vec3(0.3, 0.2, 0.1), vec3(1.0, 2.0, 3.0), turn);
        let r = combine(&a.transformed(&t).unwrap(), &b.transformed(&t).unwrap(), Op::Join, &j).unwrap();
        assert_eq!(r.effect, Effect::Changed);
        // One box again: 8 corners, 12 triangles, 6 faces.
        assert_eq!((r.solid.positions().len(), r.solid.triangles().len(), r.solid.patches().len()), (8, 12, 6), "turn {turn}");
    }
}

#[test]
fn hole_through_a_plate() {
    let j = Job::new();
    let plate = cuboid(vec3(20.0, 20.0, 3.0), 1).unwrap();
    // The cutter ends exactly at both faces.
    let drill = cylinder(4.0, 3.0, D, 2).unwrap().moved(vec3(10.0, 10.0, 0.0)).unwrap();
    let r = combine(&plate, &drill, Op::Cut, &j).unwrap().solid;
    close(r.volume(), 1200.0 - drill.volume(), 1e-9);
    assert_eq!(r.patches().len(), 7);
    let n = drill.positions().len() / 2;
    assert_eq!(r.positions().len(), 8 + 2 * n);
    let back = combine(&r, &drill, Op::Join, &j).unwrap().solid;
    close(back.volume(), 1200.0, 1e-9);
    let _ = Vec3::ZERO;
}
