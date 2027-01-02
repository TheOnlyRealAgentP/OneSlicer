//! The box with a lid: every kind of lid at small, usual and large sizes comes out whole, and closed it does not run into its box.
use cadkit::design::{Computer, Store};
use cadkit::recipe::built_in;
use makers::form::Values;
use solidkit::{Job, Solid, Transform, combine, vec3};

const SIZES: [&[(&str, &str)]; 4] = [
    &[],
    &[("width", "30"), ("depth", "30"), ("height", "16"), ("wall", "1.2"), ("diameter", "40")],
    &[("width", "210"), ("depth", "180"), ("height", "120"), ("wall", "4"), ("diameter", "150"), ("thick", "5")],
    &[("width", "45"), ("depth", "160"), ("height", "25"), ("wall", "2.4"), ("fit", "loose"), ("diameter", "90")],
];

/// The box and the lid as they come from the design, and the names of the design.
fn made(lid: &str, sizes: &[(&str, &str)]) -> (Solid, Solid, impl Fn(&str) -> f64 + use<>) {
    let r = built_in().iter().find(|r| r.id == "box_lid").unwrap();
    let mut v = Values::new(r.fields);
    v.set("lid", lid).unwrap();
    for (k, x) in sizes { v.set(k, x).unwrap() }
    let (d, _) = r.design(&v, 0.4).unwrap();
    let s = Computer::default().compute(&d, &Store::default(), &Job::new()).unwrap();
    assert!(s.notes.is_empty(), "{lid} {sizes:?}: {:?}", s.notes);
    assert_eq!(s.bodies.len(), 2, "{lid} {sizes:?}");
    for b in &s.bodies {
        let c = b.solid.check(&Job::new()).unwrap();
        assert!(c.is_clean() && b.solid.slicer_mesh().bad == 0, "{lid} {sizes:?}: {c:?}");
        assert!(b.solid.bounds().min.z.abs() < 1e-3 || lid == "hinge", "{lid} {sizes:?} stands on the plate: {:?}", b.solid.bounds());
    }
    let names = d.values();
    (s.bodies[0].solid.clone(), s.bodies[1].solid.clone(), move |n: &str| names[n].as_ref().unwrap().value)
}
fn shared(a: &Solid, b: &Solid) -> f64 {
    let c = combine::common(a, b, &Job::new()).unwrap().solid;
    if c.is_empty() { 0.0 } else { c.volume() }
}
/// Turned over about x, then moved.
fn over(s: &Solid, by: [f64; 3]) -> Solid {
    s.transformed(&Transform::turned(vec3(0.0, 0.0, 0.0), vec3(1.0, 0.0, 0.0), 180.0)).unwrap().moved(vec3(by[0], by[1], by[2])).unwrap()
}

#[test]
fn a_lid_that_is_closed_does_not_run_into_its_box() {
    for sizes in SIZES {
        for lid in ["lift", "snap", "hinge", "slide"] {
            let (b, l, v) = made(lid, sizes);
            let (width, depth, height, wall, play, plate, beside) = (v("ow"), v("od"), v("oh"), v("wall"), v("play"), v("plate"), v("beside"));
            let closed = if lid == "slide" {
                let (slab, ld) = (v("slab"), v("ld"));
                l.moved(vec3(-beside, -depth / 2.0 + ld / 2.0, height - slab - play + 0.02)).unwrap()
            } else {
                over(&l, [-beside, 0.0, height + plate + 0.01])
            };
            let into = shared(&b, &closed);
            // what has to fit in does: a block of the sizes that were typed, less at the corners, which are round inside
            if v("measure") == 0.0 {
                let (w, d, h, floor) = (v("width"), v("depth"), v("height"), if lid == "slide" { v("thick") } else { wall });
                for (x, y) in [(w - 4.0, d - 0.02), (w - 0.02, d - 4.0)] {
                    let thing = solidkit::make::cuboid(vec3(x, y, h - 0.02), 1).unwrap().moved(vec3(-x / 2.0, -y / 2.0, floor + 0.01)).unwrap();
                    let (a, c) = (shared(&thing, &b), shared(&thing, &closed));
                    assert!(a < 0.5 && c < 0.5, "{lid} {sizes:?}: a thing of {w} x {d} x {h} does not fit: {a} mm3 in the box, {c} in the lid");
                }
            }
            if lid == "slide" {
                // the groove leaves a wall outside of it
                let probe = solidkit::make::cuboid(vec3(0.5, depth / 3.0, 0.5), 1).unwrap().moved(vec3(-width / 2.0 + 0.1, -depth / 6.0, height - 1.5)).unwrap();
                let full = shared(&b, &probe);
                assert!((full - probe.volume()).abs() < 0.01, "{sizes:?}: the wall beside the groove is not whole: {full} of {}", probe.volume());
                assert!(v("thick") - 1.4 - play > 0.7, "{sizes:?}");
                assert!((v("lw") - (width - 2.0 * v("thick") + 2.8)).abs() < 1e-9);
            }
            assert!(into < 0.5, "{lid} {sizes:?}: {into} mm3 inside of each other ({width} x {depth} x {height}, wall {wall})");
            if lid == "slide" {
                // the lip holds it: it cannot be lifted out
                assert!(shared(&b, &closed.moved(vec3(0.0, 0.0, 1.5)).unwrap()) > 5.0, "{sizes:?}: the lid comes out upward");
            }
            if lid == "hinge" {
                // it swings open past upright without running into the box
                let (ax, az) = (v("ax"), v("az"));
                for turn in [-30.0, -90.0, -110.0] {
                    let open = closed.transformed(&Transform::turned(vec3(0.0, ax, az), vec3(1.0, 0.0, 0.0), turn)).unwrap();
                    assert!(shared(&b, &open) < 0.5, "{sizes:?}: opening by {turn}: {} mm3", shared(&b, &open));
                }
            }
        }
        made("screw", sizes);
    }
}

/// Outside sizes are those of the closed box; the choices of the fit are the three gaps; the fit test is made.
#[test]
fn outside_sizes_fits_and_the_fit_test() {
    for lid in ["lift", "snap", "hinge", "slide", "screw"] {
        let (b, l, v) = made(lid, &[("measure", "outside"), ("width", "90"), ("depth", "70"), ("height", "45"), ("diameter", "80")]);
        let (box_, lid_) = (b.bounds().size(), l.bounds().size());
        let high = match lid { "slide" => box_.z, "screw" => box_.z + 3.0, "hinge" => v("oh") + v("plate"), _ => box_.z + v("plate") };
        assert!((high - 45.0).abs() < 1e-6, "{lid}: closed {high} high");
        if lid != "screw" { assert!((lid_.x - 90.0).abs() < 1e-6 || lid == "slide", "{lid}: {lid_:?}") }
    }
    for (fit, play) in [("tight", 0.15), ("normal", 0.25), ("loose", 0.4)] {
        let (_, _, v) = made("lift", &[("fit", fit)]);
        assert!((v("play") - play).abs() < 1e-9, "{fit}: {}", v("play"));
    }
    let r = built_in().iter().find(|r| r.id == "box_lid").unwrap();
    for lid in ["lift", "screw"] {
        let mut values = Values::new(r.fields);
        values.set("lid", lid).unwrap();
        values.set("test", "on").unwrap();
        let (d, _) = r.design(&values, 0.4).unwrap();
        let s = Computer::default().compute(&d, &Store::default(), &Job::new()).unwrap();
        assert!(s.notes.is_empty(), "{:?}", s.notes);
        assert_eq!(s.bodies.len(), if lid == "screw" { 2 } else { 4 });
        assert!(s.bodies.iter().all(|b| b.solid.slicer_mesh().bad == 0 && b.solid.bounds().min.z.abs() < 1e-6));
    }
}
