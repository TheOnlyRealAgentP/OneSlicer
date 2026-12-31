//! A file takes a while to be read. Meanwhile the user taps "New part", or a lesson begins: the file belongs to the sheet it
//! was chosen for, whatever arrives first.
use cadkit::design::*;
use cadkit::session::*;
use cadkit::shapes::Kind;
use solidkit::open::OpenOptions;
use solidkit::rng::Rng;
use std::sync::Arc;
use std::time::Duration;

fn session() -> Session {
    Session::new(|| {})
}
fn wait(s: &Session) -> Shown {
    assert!(s.settle(Duration::from_secs(60)));
    s.shown()
}
fn file(s: &Session, name: &str, ticket: Ticket) -> bool {
    let (c, t) = cadkit::teach::sample().unwrap();
    s.open_for(ticket, c, t, Source { name: name.into(), ..Source::default() }, OpenOptions::default(), None)
}
fn on(s: &Session, sheet: u64) -> Ticket {
    Ticket { sheet, stage: s.shown().stage }
}

#[test]
fn a_file_for_a_sheet_that_was_left_does_not_come() {
    let s = session();
    let first = s.shown().sheet;
    assert!(first > 0);
    let before = on(&s, first);
    // "New part" is faster than the file
    assert!(s.new_sheet(first + 1, false));
    assert!(!file(&s, "Late.stl", before));
    let x = wait(&s);
    assert!(x.empty && x.message.is_none() && x.parts == 0);
    // the file was there first and is still being prepared: it goes too
    assert!(file(&s, "Slow.stl", on(&s, first + 1)));
    assert!(s.new_sheet(first + 2, false));
    let x = wait(&s);
    assert!(x.empty && x.busy.is_none());
}

#[test]
fn a_file_chosen_after_new_part_is_never_lost() {
    // the usual order
    let s = session();
    let n = s.shown().sheet + 1;
    s.arm(Kind::Cone);
    assert!(s.new_sheet(n, false));
    assert!(file(&s, "A.stl", on(&s, n)));
    assert_eq!((wait(&s).title.as_str(), s.shown().parts), ("A", 1));
    // the file overtakes "New part": it makes the sheet, and the late call must not take it away
    let s = session();
    s.arm(Kind::Cone);
    wait(&s);
    assert!(file(&s, "B.stl", on(&s, n)));
    assert!(!s.new_sheet(n, false));
    let x = wait(&s);
    assert_eq!((x.title.as_str(), x.parts, x.sheet), ("B", 1, n));
    // and undo leads back to the part before, as after every "New part"
    while s.shown().can_undo && s.shown().title == "B" { s.undo(); }
    let x = wait(&s);
    assert_eq!((x.parts, x.steps[0].name.as_str()), (1, "Cone"));
}

#[test]
fn an_object_of_the_plate_that_comes_late_does_not_take_the_new_part_away() {
    let s = session();
    let n = s.shown().sheet;
    // "Edit" was tapped (n + 1), then "New part" (n + 2), and that was faster
    assert!(s.new_sheet(n + 2, false));
    s.arm(Kind::Box);
    assert!(!s.go_on(n + 1));
    assert!(!s.new_sheet(n + 1, true));
    assert!(!s.fill_sheet(n + 1, true, Design::default(), Models::new()));
    assert!(!file(&s, "Object", on(&s, n + 1)));
    assert_eq!(wait(&s).steps[0].name, "Box");
    // going on with the open design gives it the number: a file chosen then belongs to it
    let s = session();
    s.arm(Kind::Box);
    assert!(s.go_on(n + 1));
    assert!(file(&s, "Beside.stl", on(&s, n + 1)));
    assert_eq!(wait(&s).parts, 2);
}

#[test]
fn a_lesson_that_begins_or_ends_says_which_file_was_not_opened() {
    if std::env::var_os("ALONE").is_some() { return }   // without threads nothing goes on beside it that could be left
    let said = |x: &Shown, name: &str| assert_eq!(x.message.as_ref().unwrap().to_string(), format!("\"{name}\" was not opened, because a lesson began or ended in the meantime. Open it again."));
    let s = session();
    s.arm(Kind::Cone);
    let own = on(&s, s.shown().sheet);
    // still being read when the lesson begins
    s.set_aside();
    assert!(!file(&s, "Own.stl", own));
    let x = wait(&s);
    assert!(x.empty);
    said(&x, "Own.stl");
    s.seen_lost();
    assert!(s.shown().message.is_none());
    // chosen in the lesson and prepared when it ends; the user's own part is as it was
    assert!(file(&s, "Inside.stl", on(&s, x.sheet)));
    s.bring_back();
    let x = wait(&s);
    said(&x, "Inside.stl");
    assert_eq!((x.parts, x.steps.len(), x.steps[0].name.as_str()), (1, 1, "Cone"));
    // from one lesson to the next
    s.set_aside();
    let a = on(&s, x.sheet);
    s.next_lesson();
    assert!(!file(&s, "Between.stl", a));
    said(&wait(&s), "Between.stl");
    s.bring_back();
    // afterwards it opens
    s.seen_lost();
    assert!(file(&s, "Again.stl", on(&s, x.sheet)));
    let x = wait(&s);
    assert_eq!((x.parts, x.message.is_none()), (2, true));
}

/// The screens' calls run on threads of their own and overtake each other: what counts in the end is the order of the taps.
#[test]
fn calls_that_overtake_each_other() {
    for seed in 1..=40 {
        let mut r = Rng::new(seed);
        let s = Arc::new(session());
        let mut sheet = s.shown().sheet;
        // what the user does, one after the other: "New part", or a file, which arrives up to 60 ms later
        let (mut want, mut calls) = (Vec::new(), Vec::new());
        for n in 0..6 {
            let late = Duration::from_millis(u64::from(r.below(30)) * if r.below(2) == 0 { 0 } else { 2 });
            let t = s.clone();
            if r.below(2) == 0 {
                sheet += 1;
                want.clear();
                let k = sheet;
                calls.push(std::thread::spawn(move || { std::thread::sleep(late); t.new_sheet(k, false); }));
            } else {
                let name = format!("F{n}");
                want.push(name.clone());
                let ticket = on(&s, sheet);
                calls.push(std::thread::spawn(move || { std::thread::sleep(late); file(&t, &name, ticket); }));
            }
            std::thread::sleep(Duration::from_millis(u64::from(r.below(8))));
        }
        for c in calls { c.join().unwrap() }
        let x = wait(&s);
        assert_eq!((x.parts, x.sheet), (want.len(), sheet), "seed {seed}: {want:?}");
    }
}
