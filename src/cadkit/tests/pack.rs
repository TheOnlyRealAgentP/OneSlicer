//! Saved designs: whole, damaged, and kept after every change.

use cadkit::design::*;
use cadkit::pack;
use cadkit::session::{Session, Ticket};
use cadkit::shapes::Kind;
use solidkit::open::OpenOptions;
use solidkit::rng::Rng;
use solidkit::{Job, make, vec3};
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(30);

fn with_model() -> Session {
    let s = Session::new(|| {});
    let m = make::cuboid(vec3(30.0, 20.0, 10.0), 0).unwrap().slicer_mesh();
    s.open(m.positions, m.triangles, Source { name: "Block".into(), ..Source::default() }, OpenOptions::default());
    assert!(s.settle(WAIT));
    let body = s.state().bodies[0].id;
    let f = FaceRef::of(&s.state().bodies[0].solid, 0).unwrap();
    let mut d = (*s.design()).clone();
    d.add(What::Pull { body, face: f, by: 5.0.into() });
    s.load(d, (*s.models()).clone());
    assert!(s.settle(WAIT));
    s
}

#[test]
fn a_saved_design_comes_back_whole() {
    let s = with_model();
    let bytes = s.to_bytes();
    assert_eq!(bytes, s.to_bytes(), "the same design gives the same bytes");
    let (d, m) = pack::from_bytes(&bytes, &Job::new()).unwrap();
    let t = Session::new(|| {});
    t.load(d, m);
    assert!(t.settle(WAIT));
    assert_eq!(t.state().bodies[0].solid.fingerprint(), s.state().bodies[0].solid.fingerprint());
    assert_eq!(t.design(), s.design());
}

#[test]
fn damaged_designs_never_crash() {
    let good = with_model().to_bytes();
    for cut in (0..good.len()).step_by(good.len() / 150 + 1) {
        assert!(pack::from_bytes(&good[..cut], &Job::new()).is_err(), "cut at {cut}");
    }
    // also exactly between two blocks
    let mut at = 8;
    while at < good.len() {
        assert!(pack::from_bytes(&good[..at], &Job::new()).is_err(), "cut before the block at {at}");
        at += 12 + u64::from_le_bytes(good[at + 4..at + 12].try_into().unwrap()) as usize;
    }
    let mut r = Rng::new(3);
    let mut opened = 0;
    for _ in 0..10_000 {
        let mut bad = good.clone();
        for _ in 0..1 + r.below(4) {
            // mostly into the steps, which stand in front
            let n = if r.below(3) == 0 { bad.len() } else { bad.len().min(700) };
            let at = r.below(n as u32) as usize;
            bad[at] = [r.next() as u8, b'9', b'-', b'0'][r.below(4) as usize];
        }
        if let Ok((d, m)) = pack::from_bytes(&bad, &Job::new()) {
            // whatever is in there: it can be computed, and every solid is sound
            let store = Store { models: m.into(), font: None };
            let state = Computer::default().compute(&d, &store, &Job::new()).unwrap();
            for b in &state.bodies { assert_eq!(b.solid.slicer_mesh().bad, 0) }
            opened += 1;
        }
    }
    assert!(opened > 50, "only {opened} were read at all, the test says little");
}

#[test]
fn the_open_design_is_kept_after_every_change() {
    let dir = std::env::temp_dir().join(format!("cadkit-{}", std::process::id()));
    pack::forget(&dir);
    {
        let s = Session::new(|| {});
        assert!(!s.keep_in(&dir));
        let m = make::cuboid(vec3(30.0, 20.0, 10.0), 0).unwrap().slicer_mesh();
        s.open(m.positions, m.triangles, Source::default(), OpenOptions::default());
        assert!(s.settle(WAIT));
        s.arm(Kind::Box);
        s.disarm();
        s.rename("Kept");
        assert!(s.settle(WAIT));
        std::thread::sleep(Duration::from_millis(200));
        // the app ends here without a word
        std::mem::forget(s);
    }
    let s = Session::new(|| {});
    assert!(s.keep_in(&dir));
    assert!(s.settle(WAIT));
    assert_eq!((s.design().title.as_str(), s.state().bodies.len()), ("Kept", 1));
    // the screens are made once more: nothing changes
    s.rename("Twice");
    assert!(!s.keep_in(&dir) && s.settle(WAIT) && s.design().title == "Twice" && s.state().bodies.len() == 1);
    s.rename("Kept");
    assert!(s.settle(WAIT));
    std::thread::sleep(Duration::from_millis(200));
    drop(s);
    std::thread::sleep(Duration::from_millis(300));
    // another app hands a file over, and the new sheet for it comes before the kept design is read: the two don't mix
    let s = Session::new(|| {});
    assert!(s.new_sheet(2, false));
    let m = make::cuboid(vec3(5.0, 5.0, 5.0), 0).unwrap().slicer_mesh();
    assert!(!s.keep_in(&dir));
    assert!(s.open_for(Ticket { sheet: 2, stage: s.shown().stage }, m.positions, m.triangles, Source::default(), OpenOptions::default(), None));
    assert!(s.settle(WAIT));
    assert_eq!((s.design().steps.len(), s.state().bodies.len(), s.design().title.as_str()), (1, 1, ""));
    assert!(s.shown().volume < 126.0);
    // and going back leads to what was kept
    s.undo();
    s.undo();
    assert!(s.settle(WAIT));
    assert_eq!((s.design().title.as_str(), s.state().bodies.len()), ("Kept", 1));
    drop(s);
    std::thread::sleep(Duration::from_millis(300));
    // half a file
    std::fs::write(dir.join("design.json"), b"{\"title\": \"Ke").unwrap();
    assert!(!Session::new(|| {}).keep_in(&dir));
    pack::forget(&dir);
}
