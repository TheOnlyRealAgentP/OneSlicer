//! Printing over a cable: every line exactly once and in order, whatever the cable does to it.

#![cfg(feature = "standins")]

use printers::marlin::{Card, Doubt, Hand, Marlin, State, clean};
use printers::standin::marlin::{Board, Cable};
use proptest::prelude::*;

/// Both ends of the cable, and a clock that runs as fast as the computer can.
struct Desk {
    host: Marlin,
    board: Board,
    there: Cable,
    back: Cable,
    time: u64,
    file: Vec<String>,
    given: usize,
}

const STEP: u64 = 5;

impl Desk {
    fn new(lost: u32, broken: u32, seed: u64) -> Self {
        let mut board = Board::new();
        board.start();
        let cable = |seed| Cable { lost, broken, seed, ..Cable::default() };
        Self { host: Marlin::new(0), board, there: cable(seed), back: cable(seed ^ 0xabcdef), time: 0, file: Vec::new(), given: 0 }
    }

    fn step(&mut self) {
        self.time += STEP;
        while self.host.wants() > 0 {
            self.host.give(self.file.get(self.given).map(String::as_str));
            self.given += 1;
        }
        if let Some(bytes) = self.host.say(self.time) {
            self.board.hear(&self.there.carry(&bytes));
        }
        self.board.tick(self.time, STEP);
        let said = std::mem::take(&mut self.board.out);
        if !said.is_empty() {
            self.host.hear(&self.back.carry(&said), self.time);
        }
    }

    fn until(&mut self, what: &str, minutes: u64, done: impl Fn(&Self) -> bool) {
        let end = self.time + minutes * 60_000;
        while !done(self) {
            assert!(
                self.time < end,
                "waited in vain for {what}: {:?} {:?}\nlast {:?}",
                self.host.state,
                self.host.trouble,
                self.board.done.iter().rev().take(5).collect::<Vec<_>>()
            );
            self.step();
        }
    }

    fn print(&mut self, lines: &[&str]) {
        self.file = lines.iter().map(|l| (*l).to_owned()).collect();
        self.given = 0;
        assert!(self.host.begin());
    }

    /// What was carried out, without the questions in between.
    fn moves(&self) -> Vec<String> {
        self.board.done.iter().filter(|l| *l != "M85" && !["M27", "M105", "M110", "M115", "M155", "M400"].iter().any(|q| l.starts_with(q))).cloned().collect()
    }
}

fn job(count: usize) -> Vec<String> {
    let mut out = vec!["; made by a test".into(), "M104 S210".into(), "G28 ; home".into(), "M109 S210".into(), "M83".into()];
    for i in 0..count {
        if i % 20 == 0 {
            out.push(";LAYER_CHANGE".into());
            out.push(format!("M73 P{} R{}", i * 100 / count, (count - i) / 20));
        }
        out.push(format!("G1 X{}.{} Y{} E0.0{}", i % 200, i % 10, i * 7 % 200, i % 9 + 1));
    }
    out.push("EXCLUDE_OBJECT_END NAME=box".into());
    out.push("M107".into());
    out
}

fn wanted(file: &[String]) -> Vec<String> {
    file.iter().filter_map(|l| clean(l)).collect()
}

#[test]
fn a_print_over_a_good_cable() {
    let mut d = Desk::new(0, 0, 1);
    d.until("the greeting", 1, |d| d.host.state == State::Idle && !d.host.board.firmware.is_empty());
    assert_eq!(
        (d.host.board.machine.as_str(), d.host.board.extruders, d.host.board.firmware.starts_with("Marlin 2.1.2.5")),
        ("Ender-3", 1, true)
    );
    d.until("temperatures", 1, |d| d.host.bed.is_some() && d.host.nozzles.len() == 1);
    let file = job(200);
    (d.board.slow, d.board.each) = (4_000, 20);
    d.print(&file.iter().map(String::as_str).collect::<Vec<_>>());
    d.until("the hot nozzle", 5, |d| d.host.nozzles[0].target == 210.0 && d.host.nozzles[0].now > 150.0);
    d.until("the third layer", 5, |d| d.host.layer == 3 && d.host.left == Some(8));
    assert_eq!(d.host.state, State::Printing);
    d.until("the end", 5, |d| d.host.state == State::Finished);
    assert_eq!(d.moves(), wanted(&file));
    assert_eq!((d.board.again, d.host.done, d.host.layer, d.host.left), (0, wanted(&file).len() as u64, 10, Some(0)));
    // and once more
    let file = ["G1 X1", "G1 X2"];
    d.board.done.clear();
    d.print(&file);
    d.until("the end", 5, |d| d.host.state == State::Finished);
    assert_eq!(d.moves(), file);
}

/// Somebody else's print may run from the card, so whoever only connects asks and does nothing else.
#[test]
fn connecting_only_asks() {
    for reports in [true, false] {
        let mut d = Desk::new(0, 0, 11);
        d.board.reports = reports;
        d.until("the greeting", 1, |d| d.host.state == State::Idle && !d.host.board.firmware.is_empty());
        d.until("temperatures", 1, |d| d.host.bed.is_some());
        let time = d.time;
        d.until("a while", 11, |d| d.time > time + 10 * 60_000);
        assert!(d.board.only_asked(), "{}", String::from_utf8_lossy(&d.board.all));
        assert!(d.board.done.iter().filter(|l| *l == "M105").count() > 100, "the temperatures stay fresh");
        // it restarts, stops for safety, or says nothing more: still nothing but questions
        d.board.start();
        // (an answer that was on its way opens it again at once, so it is known by having to say its name again)
        d.until("a new greeting", 1, |d| !d.host.is_open() || d.host.board.firmware.is_empty());
        d.until("a new greeting", 1, |d| d.host.is_open() && !d.host.board.firmware.is_empty());
        d.board.halt("Heating failed, system stopped! Heater_ID: 0");
        d.until("the end", 5, |d| d.host.state == State::Failed);
        let time = d.time;
        d.until("a while", 5, |d| d.time > time + 3 * 60_000);
        assert!(d.board.only_asked(), "{}", String::from_utf8_lossy(&d.board.all));
        d.host.gone();
        let after: Vec<u8> = (0..100).filter_map(|i| d.host.say(d.time + i * 100)).flatten().collect();
        assert!(!after.is_empty() && after.split(|b| *b == b'\n').all(|l| l.is_empty() || l == b"M105" || l == b"M27"), "{after:?}");
    }
    // over a bad cable, too
    for seed in 0..200 {
        let mut d = Desk::new(6, 6, seed);
        d.back = Cable { lost: 6, broken: 6, seed, ..Cable::default() };
        let mut sent = Vec::new();
        while d.time < 5 * 60_000 {
            d.time += STEP;
            if let Some(bytes) = d.host.say(d.time) {
                sent.extend_from_slice(&bytes);
                d.board.hear(&d.there.carry(&bytes));
            }
            d.board.tick(d.time, STEP);
            let said = std::mem::take(&mut d.board.out);
            d.host.hear(&d.back.carry(&said), d.time);
        }
        let sent = String::from_utf8(sent).unwrap();
        assert!(sent.len() > 100 && sent.split('\n').all(|l| ["", "M27", "M105", "M115", "M85"].contains(&l)), "{sent}");
        assert!(d.host.is_open() && !d.host.board.firmware.is_empty(), "{seed}");
    }
}

/// With the first order it begins to count, and what the person has heated goes off when something breaks.
#[test]
fn the_first_press() {
    let mut d = Desk::new(0, 0, 12);
    assert!(!d.host.order("G28"), "nobody has answered yet");
    d.until("the greeting", 1, |d| d.host.state == State::Idle && !d.host.board.firmware.is_empty());
    // the board has counted before, up to a number that would swallow ours
    for old in [0, 1, 2, 3, 57] {
        d.board.hear(format!("{}", numbered(0, &format!("M110 N{old}"))).as_bytes());
        for _ in 0..20 {
            d.time += STEP;
            d.board.tick(d.time, STEP);
        }
        d.board.out.clear();
        d.board.done.clear();
        let mut one = Marlin::new(d.time);
        std::mem::swap(&mut one, &mut d.host);
        d.until("the greeting", 1, |d| d.host.is_open() && !d.host.board.firmware.is_empty());
        // and the word where to begin gets lost
        assert!(d.host.order("G1 Z5"));
        let mut lost = false;
        while !lost {
            d.time += STEP;
            if let Some(bytes) = d.host.say(d.time) {
                lost = String::from_utf8_lossy(&bytes).contains("M110");
                if lost {
                    d.board.hear(b"\n0 M110 N0*125\n");
                } else {
                    d.board.hear(&bytes);
                }
            }
            d.board.tick(d.time, STEP);
            let said = std::mem::take(&mut d.board.out);
            d.host.hear(&said, d.time);
        }
        // that may take so long that nobody expects it any more: it is dropped, and a later press goes through
        d.until("an answer", 1, |d| d.host.hand() != Hand::Waits);
        for _ in 0..3 {
            if d.host.take_hand() != Hand::Late {
                break;
            }
            assert!(d.moves().is_empty() && d.host.order("G1 Z5"));
            d.until("an answer", 1, |d| d.host.hand() != Hand::Waits);
        }
        d.until("the move", 2, |d| d.board.done.iter().any(|l| l == "G1 Z5"));
        let time = d.time;
        d.until("a while", 1, |d| d.time > time + 10_000);
        assert_eq!(d.moves(), ["G1 Z5"], "after {old}");
    }
    assert!(d.host.order("M104 S60"));
    d.until("the heater", 1, |d| d.board.nozzle.1 == 60.0);
    // an order that waits is not carried out after a restart
    d.board.slow = 60_000;
    d.host.order("G28");
    d.until("the way home", 1, |d| d.time.is_multiple_of(1_000));
    d.host.order("G1 X100");
    d.board.start();
    let done = d.board.done.len();
    d.until("a new greeting", 1, |d| !d.host.is_open());
    d.until("a new greeting", 1, |d| d.host.is_open());
    let time = d.time;
    d.until("a while", 5, |d| d.time > time + 60_000);
    assert!(d.board.done[done..].iter().all(|l| ["M27", "M105", "M115", "M85"].contains(&l.as_str())), "{:?}", &d.board.done[done..]);
    // heated by hand, then the board says that something is wrong
    d.board.slow = 50;
    d.host.order("M104 S60");
    d.until("the heater", 1, |d| d.board.nozzle.1 == 60.0);
    d.host.hear(b"Error:MINTEMP triggered, system stopped! Heater_ID: bed\n", d.time);
    d.until("cold", 1, |d| d.board.nozzle.1 == 0.0);
}

fn numbered(number: u32, line: &str) -> String {
    let text = format!("N{number} {line}");
    format!("{text}*{}\n", printers::marlin::checksum(&text))
}

#[test]
fn paused_and_resumed() {
    let mut d = Desk::new(0, 0, 2);
    d.until("the greeting", 1, |d| d.host.state == State::Idle);
    let mut file = vec!["G90".to_owned(), "M82".into(), "G92 E0".into()];
    file.extend((1..=400).map(|i| format!("G1 X{i} E{}.5 F1200", i)));
    d.print(&file.iter().map(String::as_str).collect::<Vec<_>>());
    d.until("the middle", 5, |d| d.host.done > 100);
    d.host.pause();
    d.until("the pause", 1, |d| d.host.state == State::Paused);
    let before = d.moves();
    assert_eq!(before[before.len() - 4..], ["G91", "M83", "G1 E-1 F1800", "G1 Z5 F600"]);
    let time = d.time;
    d.until("a while", 5, |d| d.time > time + 60_000);
    assert_eq!(d.moves(), before, "nothing moves");
    let last = before.iter().rev().find(|l| l.starts_with("G1 X")).unwrap().clone();
    d.host.resume();
    d.until("the end", 5, |d| d.host.state == State::Finished);
    let all = d.moves();
    let e = last.split(" E").nth(1).unwrap().split(' ').next().unwrap().parse::<f64>().unwrap();
    assert_eq!(
        all[before.len()..before.len() + 8],
        ["G91", "M83", "G1 Z-5 F600", "G1 E1 F1800", "G90", "M82", &format!("G92 E{e:.5}"), "G1 F1200"]
    );
    let own: Vec<_> = all.iter().filter(|l| l.starts_with("G1 X")).cloned().collect();
    assert_eq!(own, file[3..]);
}

#[test]
fn stopped_while_it_heats() {
    let mut d = Desk::new(0, 0, 3);
    d.board.slow = 600_000;
    d.until("the greeting", 1, |d| d.host.state == State::Idle);
    d.print(&["M109 S210", "G1 X1", "G1 X2"]);
    d.until("heating", 1, |d| d.time > 30_000);
    d.host.stop();
    d.until("the stop", 1, |d| d.host.state == State::Stopped);
    assert_eq!((d.board.nozzle.1, d.board.bed.1), (0.0, 0.0), "cold");
    assert_eq!((d.host.nozzles[0].target, d.host.bed.unwrap().target), (0.0, 0.0), "and that is known here, too");
    assert!(!d.moves().iter().any(|l| l.starts_with("G1 X")));
    // ready for the next one
    d.board.slow = 50;
    d.print(&["G1 X9"]);
    d.until("the end", 5, |d| d.host.state == State::Finished);
}

#[test]
fn what_ends_a_print() {
    // it restarts by itself
    let mut d = Desk::new(0, 0, 4);
    d.until("the greeting", 1, |d| d.host.state == State::Idle);
    let file = job(300);
    let lines: Vec<&str> = file.iter().map(String::as_str).collect();
    d.print(&lines);
    d.until("the middle", 5, |d| d.host.done > 50);
    d.board.start();
    d.until("the end", 5, |d| d.host.state == State::Failed);
    assert_eq!(d.host.trouble.as_ref().unwrap().text, "The printer has restarted by itself.");
    d.until("a new greeting", 1, |d| d.host.is_open());
    d.print(&["G1 X1"]);
    d.until("the end", 5, |d| d.host.state == State::Finished);
    // it stops for safety
    d.print(&lines);
    d.until("the middle", 5, |d| d.host.done > 50);
    d.board.halt("Heating failed, system stopped! Heater_ID: 0");
    d.until("the end", 5, |d| d.host.state == State::Failed);
    let trouble = d.host.trouble.clone().unwrap();
    assert_eq!(
        (trouble.text, trouble.words.as_str()),
        ("The printer has stopped for safety.", "Heating failed, system stopped! Heater_ID: 0")
    );
    // the cable is pulled
    let mut d = Desk::new(0, 0, 5);
    d.until("the greeting", 1, |d| d.host.state == State::Idle);
    d.print(&lines);
    d.until("the middle", 5, |d| d.host.done > 50);
    d.host.gone();
    assert_eq!((d.host.state, d.host.trouble.as_ref().unwrap().kind, d.host.say(d.time + 60_000).is_some()), (State::Failed, "lost", true));
    // the board is dead, but the cable is not
    let mut d = Desk::new(0, 0, 6);
    d.until("the greeting", 1, |d| d.host.state == State::Idle);
    d.print(&lines);
    d.until("the middle", 5, |d| d.host.done > 50);
    d.board.halted = true;
    d.until("the end", 5, |d| d.host.state == State::Failed);
    assert_eq!(d.host.trouble.as_ref().unwrap().text, "The printer does not answer any more.");
    // a cable that breaks everything
    let mut d = Desk::new(0, 0, 7);
    d.until("the greeting", 1, |d| d.host.state == State::Idle);
    d.print(&lines);
    d.until("the middle", 5, |d| d.host.done > 50);
    d.there.broken = 200;
    d.until("the end", 30, |d| d.host.state == State::Failed);
    assert_eq!(d.host.trouble.as_ref().unwrap().text, "The cable delivers broken data.");
}

#[test]
fn boards_of_other_sorts() {
    // no "busy", no temperatures by itself, and very slow
    let mut d = Desk::new(0, 0, 8);
    (d.board.keepalive, d.board.reports, d.board.slow, d.board.each) = (false, false, 150_000, 40);
    d.until("the greeting", 1, |d| d.host.state == State::Idle);
    d.until("temperatures", 1, |d| !d.host.nozzles.is_empty());
    let file = job(100);
    d.print(&file.iter().map(String::as_str).collect::<Vec<_>>());
    d.until("the end", 60, |d| d.host.state == State::Finished);
    assert_eq!(d.moves(), wanted(&file));
}

#[test]
fn only_what_a_board_understands() {
    for (line, want) in [
        ("G1 X1 Y2 ; go", Some("G1 X1 Y2")),
        ("  g28", Some("G28")),
        ("; words", None),
        ("", None),
        ("M110 N5", None),
        ("M28 file.gco", None),
        ("M23 x", None),
        ("M203 X500", Some("M203 X500")),
        ("EXCLUDE_OBJECT_DEFINE NAME=a", None),
        ("SET_PRESSURE_ADVANCE ADVANCE=0.04", None),
        ("T1", Some("T1")),
        ("G1X5Y3", Some("G1X5Y3")),
        ("M30file.gco", None),
        ("M112S", None),
        ("M117 grün", None),
        ("M486 S1", Some("M486 S1")),
    ] {
        assert_eq!(clean(line).as_deref(), want, "{line}");
    }
    assert_eq!(clean(&format!("M117 {}", "a".repeat(200))).unwrap().len(), 82);
    assert_eq!(clean(&format!("M851 {}", "a".repeat(200))), None);
}

/// Prints over a cable with these faults: how it ended, what was carried out, and what should have been.
fn over(seed: u64, lost: u32, broken: u32, gap: u32) -> (State, Vec<String>, Vec<String>) {
    let mut d = Desk::new(0, 0, seed);
    d.until("the greeting", 1, |d| d.host.state == State::Idle && !d.host.board.firmware.is_empty());
    for cable in [&mut d.there, &mut d.back] {
        (cable.lost, cable.broken, cable.gap) = (lost, broken, gap);
    }
    let file = job(150);
    d.print(&file.iter().map(String::as_str).collect::<Vec<_>>());
    d.until("the end", 600, |d| !d.host.state.has_job());
    (d.host.state, d.moves(), wanted(&file))
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 60, ..ProptestConfig::default() })]

    /// Bytes get lost and broken in both directions, at most one in each line: Marlin's checksum finds every one of them, so
    /// every line is carried out exactly once, in order and unchanged.
    #[test]
    fn a_bad_cable(seed in any::<u64>(), lost in 0u32..12, broken in 0u32..12) {
        let (state, done, want) = over(seed, lost, broken, 100);
        prop_assert_eq!(state, State::Finished);
        prop_assert_eq!(done, want);
    }

    /// A cable that is worse than any. Two faults in one line can cancel each other out in a checksum like this, and nobody
    /// can notice. But it goes on, nothing is done twice, and hardly a line is hurt.
    #[test]
    fn a_terrible_cable(seed in any::<u64>(), lost in 0u32..4, broken in 0u32..4) {
        let (state, done, want) = over(seed, lost, broken, 0);
        prop_assert_eq!(state, State::Finished);
        let missing = want.iter().filter(|l| !done.contains(l)).count();
        prop_assert!(done.len() <= want.len() && missing <= 3, "{} of {}, {missing} missing", done.len(), want.len());
    }

    /// Whatever a board says, nothing panics, and nothing goes out without end.
    #[test]
    fn any_words(words in proptest::collection::vec(("(ok|Resend: [0-9]{1,3}|Error:[a-z ]{0,20}|start|wait|echo:busy: processing| T:[0-9./ ]{0,9}|//action:[a-z]{0,8}|[ -~]{0,40}|\\PC{0,9})", 0u64..9000), 0..60)) {
        let mut host = Marlin::new(0);
        let mut time = 0;
        host.hear(b"ok\n", 0);
        host.begin();
        for (word, pause) in words {
            for i in 0..10 { if host.wants() > 0 { host.give(Some(&format!("G1 X{i}"))); } }
            for _ in 0..5 { host.say(time); }
            host.hear(format!("{word}\n").as_bytes(), time);
            time += pause;
            let _ = host.json();
        }
    }
}

fn greeted(change: impl FnOnce(&mut Board)) -> Desk {
    let mut d = Desk::new(0, 0, 5);
    change(&mut d.board);
    d.until("the greeting", 1, |d| d.host.state == State::Idle && !d.host.board.firmware.is_empty() && d.host.bed.is_some());
    d.until("the word about its card", 1, |d| d.host.card != Card::Unknown || d.time > 20_000);
    d
}

/// Presses something and waits for what becomes of it.
fn press(d: &mut Desk, lines: &[&str]) -> Hand {
    assert!(lines.iter().all(|l| d.host.order(l)));
    d.until("an answer", 1, |d| d.host.hand() != Hand::Waits);
    let hand = d.host.take_hand();
    let time = d.time;
    d.until("a moment", 1, |d| d.time > time + 3_000);
    hand
}

const SOME: [&str; 3] = ["G91", "G1 X10 F3000", "G90"];

/// Somebody has started a print at the screen: nothing that moves or heats or cools goes out from here, not a single line of it.
#[test]
fn a_print_from_the_card_is_left_alone() {
    for first in [false, true] {
        let mut d = greeted(|b| b.card = first);
        if !first {
            assert_eq!(press(&mut d, &["M104 S200"]), Hand::Sent);
            d.until("the heat", 1, |d| d.board.nozzle.1 == 200.0);
            // and right after that somebody starts one: it hasn't been asked again yet
            d.board.card = true;
        }
        d.board.done.clear();
        d.board.all.clear();
        for what in [&SOME[..], &["G28"], &["M104 S200"], &["M104 S0", "M140 S0", "M107"]] {
            assert_eq!(press(&mut d, what), Hand::Prints, "{what:?}");
        }
        assert!(d.moves().is_empty(), "{:?}", d.moves());
        assert_eq!(d.host.card, Card::Prints);
        // a print over the cable doesn't begin either
        assert!(!d.host.begin());
        // it ends badly: whose heat that is is clear
        d.host.gone();
        d.board.start();
        d.board.card = true;
        d.until("a new greeting", 2, |d| d.host.is_open() && d.host.card == Card::Prints);
        assert!(d.moves().is_empty(), "{:?}", d.moves());
        // it is done
        d.board.card = false;
        assert_eq!(press(&mut d, &SOME), Hand::Sent);
        assert_eq!(d.moves(), SOME);
    }
}

/// It is started between the press on "Print" and the first line.
#[test]
fn a_print_over_the_cable_waits_for_the_card() {
    let mut d = greeted(|_| {});
    d.board.card = true;
    d.print(&["M104 S200", "G28", "G1 X1"]);
    d.until("the end", 1, |d| !d.host.state.has_job());
    let trouble = d.host.trouble.clone().unwrap();
    assert_eq!((d.host.state, trouble.kind, trouble.text), (State::Failed, "busy", "The printer is printing from its own card."));
    let time = d.time;
    d.until("a moment", 1, |d| d.time > time + 5_000);
    assert!(d.moves().is_empty(), "{:?}", d.moves());
    d.host.forgive();
    d.board.card = false;
    d.until("its word", 1, |d| d.host.card == Card::Free);
    d.print(&["G28", "G1 X1"]);
    d.until("the end", 1, |d| d.host.state == State::Finished);
    assert_eq!(d.moves(), ["G28", "G1 X1"]);
    // stopped before the first line: nothing is switched off that somebody else may need
    d.board.done.clear();
    assert!(d.host.begin());
    d.host.stop();
    let time = d.time;
    d.until("a moment", 1, |d| d.time > time + 3_000);
    assert!(d.host.state == State::Stopped && d.moves().is_empty(), "{:?}", d.moves());
}

/// A board that can't say it: a person is asked, and the word holds for a while.
#[test]
fn a_board_without_a_word_for_its_card() {
    let mut d = greeted(|b| b.cardless = true);
    assert_eq!(d.host.card, Card::Silent);
    assert_eq!(press(&mut d, &SOME), Hand::Ask(Doubt::Card));
    assert_eq!(press(&mut d, &["M104 S200"]), Hand::Ask(Doubt::Card));
    assert!(d.moves().is_empty(), "{:?}", d.moves());
    d.host.assure(d.time);
    for _ in 0..3 {
        assert_eq!(press(&mut d, &SOME), Hand::Sent);
        let time = d.time;
        d.until("a minute", 3, |d| d.time > time + 60_000);
    }
    assert_eq!(d.moves().len(), 9);
    // what only asks or blows needs no word
    assert!(d.host.order("M106 S255") && d.host.hand() == Hand::None);
    // two minutes without an order
    let time = d.time;
    d.until("two minutes", 5, |d| d.time > time + 125_000);
    assert_eq!(press(&mut d, &SOME), Hand::Ask(Doubt::Card));
    // another board may be behind the same cable now
    d.host.assure(d.time);
    d.board.start();
    d.until("a new greeting", 1, |d| !d.host.is_open());
    d.until("a new greeting", 1, |d| d.host.is_open());
    assert_eq!(press(&mut d, &SOME), Hand::Ask(Doubt::Card));
}

/// A heater is on that nobody here has switched on: paused at the screen, or fed by a second screen with a card of its own.
#[test]
fn heat_of_somebody_else_is_a_question() {
    let mut d = greeted(|b| b.bed.1 = 60.0);
    assert_eq!(press(&mut d, &["G28"]), Hand::Ask(Doubt::Heat));
    assert!(d.moves().is_empty());
    d.host.assure(d.time);
    assert_eq!(press(&mut d, &["G28"]), Hand::Sent);
    // our own heat raises no question, neither the new number nor the one before
    let mut d = greeted(|_| {});
    for order in ["M140 S60", "M104 S200", "M104 S215", "M104 S0"] {
        assert_eq!(press(&mut d, &[order]), Hand::Sent);
        assert_eq!(press(&mut d, &["G28"]), Hand::Sent, "after {order}");
    }
    d.board.nozzle.1 = 180.0;
    let time = d.time;
    d.until("its temperatures", 1, |d| d.time > time + 4_000);
    assert_eq!(press(&mut d, &["G28"]), Hand::Ask(Doubt::Heat));
}

/// Marlin 1.0 names a place as soon as a card is in, and newer ones do it of a print that is paused.
#[test]
fn a_place_in_a_file_that_stays_the_same() {
    for (place, hot, want) in [
        ((0, 0), false, Hand::Sent),
        ((815_234, 815_234), false, Hand::Sent),
        ((815_234, 815_234), true, Hand::Ask(Doubt::Stands)),
        ((4_000, 815_234), false, Hand::Ask(Doubt::Stands)),
        ((0, 815_234), false, Hand::Ask(Doubt::Stands)),
    ] {
        let mut d = greeted(|b| b.place = Some(place));
        let time = d.time;
        d.until("a while", 1, |d| d.time > time + 11_000);
        if hot {
            d.host.assure(d.time);
            assert_eq!(press(&mut d, &["M140 S60"]), Hand::Sent);
            let time = d.time;
            d.until("the word behind the two minutes", 5, |d| d.time > time + 130_000);
        }
        d.board.done.clear();
        assert_eq!(press(&mut d, &["G28"]), want, "{place:?} {hot}");
        assert_eq!(d.moves().len(), usize::from(want == Hand::Sent));
        // somebody says that the plate is empty: a print over the cable may begin
        d.print(&["G28", "G1 X1"]);
        d.until("the end", 2, |d| !d.host.state.has_job());
        assert_eq!(d.host.state, State::Finished, "{place:?}");
    }
    // one that goes on reading prints, however slowly
    let mut d = greeted(|b| b.card = true);
    let time = d.time;
    d.until("a while", 1, |d| d.time > time + 30_000);
    assert_eq!(press(&mut d, &["G28"]), Hand::Prints);
}

/// Somebody has looked and said yes; then something begins.
#[test]
fn a_yes_is_about_the_heat_that_was_there() {
    let mut d = greeted(|b| (b.cardless, b.bed.1) = (true, 40.0));
    assert_eq!(press(&mut d, &["G28"]), Hand::Ask(Doubt::Heat));
    d.host.assure(d.time);
    assert_eq!(press(&mut d, &["G28"]), Hand::Sent);
    d.board.nozzle.1 = 215.0;
    d.board.reports = false;
    // at once, before the next report of the temperatures
    assert_eq!(press(&mut d, &["G28"]), Hand::Ask(Doubt::Heat));
    d.host.assure(d.time);
    assert_eq!(press(&mut d, &["G28"]), Hand::Sent);
}

/// A print from here that fails leaves nothing hot, in whatever words it was heated.
#[test]
fn a_print_that_fails_is_switched_off() {
    for heat in ["M104 S200", "M104S200", "M109 S200 ; wait", "M568 P0 S200"] {
        let mut d = greeted(|_| {});
        d.board.slow = 20_000;
        d.print(&[heat, "G28", "G1 X10 Y10 F3000", "G1 X20 Y10 E1"]);
        d.until("the way home", 1, |d| d.board.done.iter().any(|l| l.starts_with("M1") && l.contains("S200") || l.starts_with("M568")));
        d.board.done.clear();
        d.host.hear(b"Error:Heating failed, system stopped! Heater_ID: 0\n", d.time);
        d.until("everything off", 2, |d| d.board.done.iter().any(|l| l == "M104 S0") && d.board.done.iter().any(|l| l == "M140 S0"));
    }
}

/// It does something else and hears nothing: whatever was pressed is dropped, and doesn't come as a surprise a minute later.
#[test]
fn what_waited_too_long_is_dropped() {
    let mut d = greeted(|_| {});
    d.board.works(40_000);
    assert!(SOME.iter().all(|l| d.host.order(l)));
    let time = d.time;
    d.until("the answer", 1, |d| d.host.hand() != Hand::Waits);
    assert!(d.host.take_hand() == Hand::Late && (5_000..6_000).contains(&(d.time - time)), "{}", d.time - time);
    d.until("a while", 2, |d| d.time > time + 90_000);
    assert!(d.moves().is_empty(), "{:?}", d.moves());
    assert_eq!(press(&mut d, &SOME), Hand::Sent);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(60))]

    /// Whatever the cable loses or breaks: while the card prints nothing goes out that touches it.
    #[test]
    fn a_bad_cable_never_hides_the_card(lost in 0u32..12, broken in 0u32..12, seed: u64, presses in 1usize..6) {
        let mut d = Desk::new(lost, broken, seed);
        d.board.card = true;
        let mut pressed = 0;
        for _ in 0..40_000 {
            d.step();
            if pressed < presses && d.host.is_open() && d.time % 2_000 == 0 && d.host.hand() != Hand::Waits {
                pressed += usize::from(d.host.order("G28"));
            }
        }
        let touched = d.board.done.iter().any(|l| ["G28", "M104 S", "M140 S"].iter().any(|w| l.starts_with(w)));
        prop_assert!(!touched, "{:?}", d.board.done);
    }
}

/// While a print comes over the cable its card is not asked for: on a slow board one more word between two lines could leave a blob.
#[test]
fn no_question_for_the_card_between_two_lines() {
    let mut d = greeted(|_| {});
    let file = job(600);
    (d.board.slow, d.board.each) = (2_000, 60);
    d.print(&file.iter().map(String::as_str).collect::<Vec<_>>());
    d.until("the middle", 10, |d| d.host.done > 300);
    d.host.pause();
    d.until("the pause", 1, |d| d.host.state == State::Paused);
    let time = d.time;
    d.until("a while", 5, |d| d.time > time + 60_000);
    d.host.resume();
    // tuned by hand meanwhile
    assert!(d.host.order("M220 S90") && d.host.order("M104 S205") && d.host.hand() == Hand::None);
    d.until("the end", 10, |d| d.host.state == State::Finished);
    let first = d.board.done.iter().position(|l| l == "M104 S210").unwrap();
    let last = d.board.done.iter().rposition(|l| l.starts_with("G1 X")).unwrap();
    assert!(d.time - time > 60_000 && last - first > 600);
    assert_eq!(d.board.done[first..=last].iter().filter(|l| *l == "M27").count(), 0);
    // once before the first line, and again when it is over
    assert!(d.board.done[..first].iter().any(|l| l == "M27"));
    let time = d.time;
    d.until("a moment", 1, |d| d.time > time + 10_000);
    assert!(d.board.done[last..].iter().any(|l| l == "M27"));
}
