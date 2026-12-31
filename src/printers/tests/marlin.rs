//! Printing over a cable: every line exactly once and in order, whatever the cable does to it.

#![cfg(feature = "standins")]

use printers::marlin::{Marlin, State, clean};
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
        self.board.done.iter().filter(|l| !["M105", "M110", "M115", "M155", "M400"].iter().any(|q| l.starts_with(q))).cloned().collect()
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
        d.until("a new greeting", 1, |d| !d.host.is_open());
        d.until("a new greeting", 1, |d| d.host.is_open());
        d.board.halt("Heating failed, system stopped! Heater_ID: 0");
        d.until("the end", 5, |d| d.host.state == State::Failed);
        let time = d.time;
        d.until("a while", 5, |d| d.time > time + 3 * 60_000);
        assert!(d.board.only_asked(), "{}", String::from_utf8_lossy(&d.board.all));
        d.host.gone();
        let after: Vec<u8> = (0..100).filter_map(|i| d.host.say(d.time + i * 100)).flatten().collect();
        assert!(!after.is_empty() && after.split(|b| *b == b'\n').all(|l| l.is_empty() || l == b"M105"), "{after:?}");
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
        assert!(sent.len() > 100 && sent.split('\n').all(|l| ["", "M105", "M115"].contains(&l)), "{sent}");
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
    assert!(d.board.done[done..].iter().all(|l| l == "M105" || l == "M115"), "{:?}", &d.board.done[done..]);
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
