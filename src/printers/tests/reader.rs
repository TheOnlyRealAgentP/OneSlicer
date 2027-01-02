//! kernel: second reading of `move-guard`, the conversation over the cable with boards that answer in other ways.
use printers::marlin::{Card, Hand, Marlin};

/// Talks to a board that answers each line with what `says` gives for it, and an "ok".
struct Board<F: FnMut(&str, u64) -> String> {
    m: Marlin,
    t: u64,
    sent: Vec<(u64, String)>,
    says: F,
}
impl<F: FnMut(&str, u64) -> String> Board<F> {
    fn new(says: F) -> Self {
        let mut b = Self { m: Marlin::new(0), t: 0, sent: Vec::new(), says };
        b.run(6_000);
        b
    }
    fn run(&mut self, time: u64) {
        let end = self.t + time;
        while self.t < end {
            self.t += 20;
            if let Some(bytes) = self.m.say(self.t) {
                for line in String::from_utf8_lossy(&bytes).lines().filter(|l| !l.trim().is_empty()) {
                    let plain = line.split('*').next().unwrap().trim();
                    let plain = plain.strip_prefix('N').and_then(|r| r.split_once(' ')).map_or(plain, |r| r.1).to_owned();
                    let answer = (self.says)(&plain, self.t);
                    self.sent.push((self.t, plain));
                    self.m.hear(format!("{answer}ok\n").as_bytes(), self.t);
                }
            }
        }
    }
    fn went(&self, what: &str) -> usize {
        self.sent.iter().filter(|s| s.1.starts_with(what)).count()
    }
}
const COLD: &str = "ok T:21.0 /0.0 B:21.0 /0.0 @:0 B@:0\n";

/// Marlin 1.0.x: `if (cardOK) "SD printing byte sdpos/filesize"`, whether or not anything is printed.
#[test]
fn an_old_marlin_with_a_card_in_it() {
    for place in ["0/0", "815234/815234"] {
        let mut b = Board::new(|l, _| match l {
            "M105" => "T:21.0 /0.0 B:21.0 /0.0 @:0 B@:0\n".into(),
            "M115" => "FIRMWARE_NAME:Marlin V1; Sprinter/grbl mashup for gen6 FIRMWARE_URL:x PROTOCOL_VERSION:1.0 MACHINE_TYPE:i3 EXTRUDER_COUNT:1\n".into(),
            "M27" => format!("SD printing byte {place}\n"),
            _ => String::new(),
        });
        b.run(12_000);
        b.m.order("G28");
        b.run(8_000);
        println!("{place}: card {:?}, hand {:?}, G28 went out {} times", b.m.card, b.m.hand(), b.went("G28"));
        let begins = b.m.begin();
        println!("{place}: a print over the cable may begin: {begins}");
        assert!(begins && b.m.card != Card::Prints, "{place}: nothing prints, and yet no print over the cable ever begins");
    }
    let _ = COLD;
}

/// A file of somebody else without spaces, as some programs write it. The print fails: the heat has to go off as in 0.16.0.
#[test]
fn a_print_that_fails_is_switched_off() {
    for heat in ["M104 S200", "M104S200", "M109 S200 ; wait", "M568 P0 S200", "START_PRINT EXTRUDER_TEMP=200"] {
        let mut b = Board::new(|l, _| match l {
            "M105" => "T:21.0 /0.0 B:21.0 /0.0 @:0 B@:0\n".into(),
            "M115" => "FIRMWARE_NAME:Marlin 2.1 MACHINE_TYPE:x EXTRUDER_COUNT:1\n".into(),
            "M27" => "Not SD printing\n".into(),
            _ => String::new(),
        });
        assert!(b.m.begin());
        for line in [heat, "G28", "G1 X10 Y10 F3000", "G1 X20 Y10 E1"] {
            b.m.give(Some(line));
        }
        b.run(3_000);
        let (t, before) = (b.t, b.went("M104 S0"));
        b.m.hear(b"Error:Printer halted. kill() called!\n", t);
        b.run(4_000);
        println!("{heat}: sent {:?}", b.sent.iter().filter(|s| s.1.starts_with("M1")).map(|s| s.1.as_str()).filter(|l| !l.starts_with("M105") && !l.starts_with("M115")).collect::<Vec<_>>());
        assert!(b.went("M104 S0") > before, "{heat}: the print failed and nobody switches the heat off");
    }
}

/// A board without M27. Somebody has said that nothing prints; a minute later a print from the card begins, which heats first.
#[test]
fn a_yes_and_then_a_print_from_the_card() {
    use std::{cell::Cell, rc::Rc};
    let hot = Rc::new(Cell::new(false));
    let h = hot.clone();
    let mut b = Board::new(move |l, _| match l {
        "M105" if h.get() => "T:150.0 /215.0 B:58.0 /60.0 @:127 B@:127\n".into(),
        "M105" => "T:21.0 /0.0 B:21.0 /0.0 @:0 B@:0\n".into(),
        "M115" => "FIRMWARE_NAME:Marlin 1.1 MACHINE_TYPE:x EXTRUDER_COUNT:1\n".into(),
        "M27" => "echo:Unknown command: \"M27\"\n".into(),
        _ => String::new(),
    });
    b.m.order("G28");
    b.run(3_000);
    assert!(matches!(b.m.take_hand(), Hand::Ask(_)));
    let t = b.t;
    b.m.assure(t);
    b.m.order("G28");
    b.run(3_000);
    assert_eq!((b.m.take_hand(), b.went("G28")), (Hand::Sent, 1));
    hot.set(true);
    b.run(60_000);
    b.m.order("G28");
    b.run(3_000);
    println!("after a minute: {:?}, G28 {} times", b.m.hand(), b.went("G28"));
    assert_eq!(b.went("G28"), 1, "heat that was not there when the person looked, and nobody asks");
}
