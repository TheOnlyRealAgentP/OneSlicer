//! Talking to a printer with Marlin over a cable: each line gets a number and a checksum, the printer says "ok" to each, and
//! asks again for one that came broken. The print comes from this device line by line, for hours.
//!
//! Nothing here touches a cable or a clock: bytes and the time come in, bytes go out. The app, the station and the web page
//! (Web Serial) all use this file, so it needs nothing but `serde_json`.
//!
//! What Marlin does was read in its source (2.1.2.5, `queue.cpp`):
//! - `N5 G1 X1*83`: the checksum is every byte before the last `*`, one after the other by XOR.
//! - A wrong checksum or number: `Error:…, Last Line: 4`, `Resend: 5`, `ok`; everything that is still on its way is thrown away.
//! - **The last line or the one before it once more is dropped without a word, even without an `ok`.** So a line whose `ok`
//!   never came is not sent again: the next number goes out with a harmless question (`M105`), and the answer tells what is
//!   missing. That way each line is carried out exactly once.
//!
//! Whoever only connects asks and does nothing else: `M105` (temperatures) and `M115` (who are you), without numbers, because
//! somebody else's print may run from the card. Numbers, and everything that sets, heats or moves something, begin with the
//! first order of a person.

use serde_json::{Value, json};
use std::collections::VecDeque;

/// Milliseconds of any clock that never goes back.
pub type Time = u64;

/// Lines that can be asked for again.
const KEPT: usize = 60;
/// No `ok` and no "busy" for so long: something got lost.
const LOST: Time = 4_000;
/// Heating, homing and measuring say nothing for a long time on some boards.
const LONG: Time = 30_000;
/// Not a single word for so long, although one was asked for.
const DEAD: Time = 90_000;
const DEAD_LONG: Time = 20 * 60_000;
/// After an error the `ok` that belongs to it follows at once; some boards leave it out.
const AFTER_ERROR: Time = 400;
/// The same line broken so often: that cable is of no use.
const TRIES: u32 = 12;
/// A board that has just been switched on or connected starts first; then it is greeted again and again.
const START: Time = 1_500;
const GREET: Time = 2_500;
/// Between two questions for the temperatures, on boards that do not tell by themselves.
const ASK: Time = 3_000;
const LINE_MAX: usize = 4_096;
/// Marlin's own limit is 96 with the end; number and checksum take up to 13.
const ORDER_MAX: usize = 82;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// Nothing sensible was heard yet.
    #[default]
    Greeting,
    Idle,
    Printing,
    Pausing,
    Paused,
    Resuming,
    Stopping,
    Finished,
    Stopped,
    Failed,
}

impl State {
    pub fn has_job(self) -> bool {
        matches!(self, State::Printing | State::Pausing | State::Paused | State::Resuming | State::Stopping)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Heat {
    pub now: f64,
    pub target: f64,
}

/// What the board tells about itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Board {
    pub firmware: String,
    pub machine: String,
    pub extruders: u32,
    /// can tell temperatures without being asked, and does it now
    pub can_report: bool,
    pub reports: bool,
}

/// Whether lines have numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Count {
    /// only questions so far
    #[default]
    Not,
    /// the board was told where to begin
    Asked,
    /// Its `ok` came, but that may have belonged to something else. A line that has a number of the past would be dropped
    /// without a word, so the first one is a question again.
    Trial,
    Counts,
}

/// Why it does not go on. Fixed sentences, so that they can be translated; the board's own words are apart.
#[derive(Clone, Debug, PartialEq)]
pub struct Trouble {
    pub kind: &'static str,
    pub text: &'static str,
    pub hint: &'static str,
    pub words: String,
}

#[derive(Clone, Debug)]
struct Sent {
    number: u32,
    line: String,
    tries: u32,
}

/// How the moves are meant right now; needed to come back from a pause.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Mode {
    relative: bool,
    relative_e: bool,
    e: f64,
    speed: f64,
}

#[derive(Debug)]
pub struct Marlin {
    pub state: State,
    pub board: Board,
    pub nozzles: Vec<Heat>,
    pub bed: Option<Heat>,
    pub chamber: Option<Heat>,
    /// Why the board waits: "busy: paused for user", a message for the host.
    pub waits: String,
    pub trouble: Option<Trouble>,
    /// lines of the file that were acknowledged, layer, minutes left as the file says
    pub done: u64,
    pub layer: u32,
    pub left: Option<u32>,

    input: Vec<u8>,
    /// it has answered; else it is asked again at this time
    greeted: bool,
    greet: Time,
    count: Count,
    /// a person has ordered something since it answered: from then on more than questions may go out
    pressed: bool,
    /// goes out at once, without a number: what has to work even while the board does something else
    urgent: Vec<u8>,
    /// the next new number, and the next to send: less than that when something is sent again
    next: u32,
    cursor: u32,
    kept: VecDeque<Sent>,
    /// lines that have no `ok` yet, and since when nothing has moved
    open: u32,
    since: Time,
    heard: Time,
    /// the last thing sent takes long
    long: bool,
    /// so often it was asked what is wrong, without an answer
    pokes: u32,
    /// Nothing goes out until then: more may still come that belongs to what was before.
    pause: Option<Time>,
    /// it is an error that is being sorted out: whatever was on its way was thrown away
    error: bool,
    /// so often it asked for a line that never was
    odd: u32,
    asked: Time,
    /// so often it was asked again who it is
    whos: u32,
    /// orders of a person: before the next line of the file
    orders: VecDeque<String>,
    /// lines of the file that are waiting; it is over when there are no more
    file: VecDeque<String>,
    end: bool,
    /// waits until the last moves are made
    last: bool,
    from_file: VecDeque<u32>,
    mode: Mode,
    /// how it was when it was paused
    before: Option<Mode>,
}

impl Default for Marlin {
    fn default() -> Self {
        Self::new(0)
    }
}

/// Everything before `*`, one after the other.
pub fn checksum(text: &str) -> u8 {
    text.bytes().fold(0, |sum, b| sum ^ b)
}

fn numbered(number: u32, line: &str) -> String {
    let text = format!("N{number} {line}");
    format!("{text}*{}\n", checksum(&text))
}

/// The number behind a letter: `X10.5`.
fn word(line: &str, letter: char) -> Option<f64> {
    line.split_ascii_whitespace().skip(1).find_map(|w| w.strip_prefix(letter)?.parse().ok())
}

fn command(line: &str) -> &str {
    line.split_ascii_whitespace().next().unwrap_or_default()
}

/// Heats, homes, measures or waits: nothing is heard for a long time, and that is fine.
fn takes_long(line: &str) -> bool {
    let c = command(line);
    matches!(
        c,
        "G4" | "G28"
            | "G29"
            | "G30"
            | "G33"
            | "G34"
            | "G76"
            | "M0"
            | "M1"
            | "M48"
            | "M109"
            | "M125"
            | "M190"
            | "M191"
            | "M303"
            | "M306"
            | "M400"
            | "M600"
            | "M701"
            | "M702"
    ) || c.starts_with('T')
}

/// A line of the file as the board gets it, or nothing: comments, words of other firmware, and orders that would take the
/// numbering or the card away from under us.
pub fn clean(line: &str) -> Option<String> {
    let line = line.split(';').next().unwrap_or_default().trim();
    let mut letters = line.chars();
    let first = letters.next()?.to_ascii_uppercase();
    if !matches!(first, 'G' | 'M' | 'T') || !letters.next()?.is_ascii_digit() || !line.is_ascii() || line.contains('*') {
        return None;
    }
    let line = format!("{first}{}", &line[1..]);
    // M20 to M32: the memory card; M110: the numbers; M112: stop at once; M117 is the only one that may be long
    let code = command(&line);
    let card = code
        .strip_prefix('M')
        .and_then(|n| n.parse::<u32>().ok())
        .is_some_and(|n| (20..=32).contains(&n) || n == 110 || n == 112 || n == 928);
    if card {
        return None;
    }
    let words = code == "M117" || code == "M118";
    if line.len() > ORDER_MAX && first == 'M' && !words {
        // the board would cut it off and never find the checksum
        return None;
    }
    let length = if words { line.len().min(ORDER_MAX) } else { line.len() };
    Some(line[..length].trim_end().to_owned())
}

impl Marlin {
    pub fn new(now: Time) -> Self {
        Self {
            state: State::Greeting,
            board: Board::default(),
            nozzles: Vec::new(),
            bed: None,
            chamber: None,
            waits: String::new(),
            trouble: None,
            done: 0,
            layer: 0,
            left: None,
            input: Vec::new(),
            greeted: false,
            greet: now + START,
            count: Count::Not,
            pressed: false,
            urgent: Vec::new(),
            next: 1,
            cursor: 1,
            kept: VecDeque::new(),
            open: 0,
            since: now,
            heard: now,
            long: false,
            pokes: 0,
            pause: None,
            error: false,
            odd: 0,
            asked: now,
            whos: 0,
            orders: VecDeque::new(),
            file: VecDeque::new(),
            end: true,
            last: false,
            from_file: VecDeque::new(),
            mode: Mode::default(),
            before: None,
        }
    }

    /// The first words, until it answers.
    fn hello(&mut self, now: Time) -> Vec<u8> {
        self.forget_numbers();
        (self.count, self.pause) = (Count::Not, None);
        self.greet = now + GREET;
        // the first end of line closes whatever is left of an earlier conversation
        b"\nM105\n".to_vec()
    }

    fn forget_numbers(&mut self) {
        (self.next, self.cursor, self.open, self.pokes, self.odd) = (1, 1, 0, 0, 0);
        self.kept.clear();
        self.from_file.clear();
    }

    /// From here on lines are counted from 1.
    fn begin_to_count(&mut self, now: Time) -> Vec<u8> {
        self.forget_numbers();
        (self.count, self.open, self.since, self.heard, self.long) = (Count::Asked, 1, now, now, false);
        format!("\n{}", numbered(0, "M110 N0")).into_bytes()
    }

    /// It has answered at least once, and nothing has gone wrong since.
    pub fn is_open(&self) -> bool {
        self.greeted
    }

    /// Somebody wants something: a temperature, a move. Not for the file. Only after a person has pressed it.
    pub fn order(&mut self, line: &str) -> bool {
        let Some(line) = clean(line).filter(|l| self.greeted && l.len() <= ORDER_MAX) else { return false };
        self.pressed |= !matches!(command(&line), "M105" | "M115");
        self.orders.push_back(line);
        true
    }

    /// Starts a print; the lines come with [`give`](Self::give).
    pub fn begin(&mut self) -> bool {
        if !self.greeted || self.state.has_job() {
            return false;
        }
        (self.state, self.trouble, self.end, self.last, self.pressed) = (State::Printing, None, false, false, true);
        (self.done, self.layer, self.left) = (0, 0, None);
        self.file.clear();
        self.from_file.clear();
        (self.mode, self.before) = (Mode::default(), None);
        self.waits.clear();
        true
    }

    /// Room for so many more lines of the file.
    pub fn wants(&self) -> usize {
        if self.end || !self.state.has_job() { 0 } else { 40usize.saturating_sub(self.file.len()) }
    }

    /// The next line of the file as it stands there; `None`: that was all.
    pub fn give(&mut self, line: Option<&str>) {
        let Some(line) = line else {
            self.end = true;
            return;
        };
        // what the slicer notes for people goes along as a word of our own
        let text = line.trim();
        if text.starts_with(";LAYER_CHANGE") || text.starts_with("; CHANGE_LAYER") || text.starts_with(";LAYER:") {
            self.file.push_back("\u{1}".into());
        } else if let Some(line) = clean(line) {
            self.file.push_back(line);
        }
    }

    pub fn pause(&mut self) {
        if self.state == State::Printing {
            self.state = State::Pausing;
            self.before = Some(self.mode);
            // up from the part, a little filament back, so that it does not drip; the heaters stay on
            for line in ["M400", "G91", "M83", "G1 E-1 F1800", "G1 Z5 F600"] {
                self.orders.push_back(line.into());
            }
        }
    }

    pub fn resume(&mut self) {
        let (State::Paused, Some(mode)) = (self.state, self.before.take()) else { return };
        self.state = State::Resuming;
        self.waits.clear();
        for line in ["G91", "M83", "G1 Z-5 F600", "G1 E1 F1800"] {
            self.orders.push_back(line.into());
        }
        self.orders.push_back(if mode.relative { "G91" } else { "G90" }.into());
        self.orders.push_back(if mode.relative_e { "M83" } else { "M82" }.into());
        if !mode.relative_e {
            self.orders.push_back(format!("G92 E{:.5}", mode.e));
        }
        if mode.speed > 0.0 {
            self.orders.push_back(format!("G1 F{:.0}", mode.speed));
        }
    }

    /// Ends the print: heaters off, away from the part.
    pub fn stop(&mut self) {
        if !self.state.has_job() || self.state == State::Stopping {
            return;
        }
        let paused = self.state == State::Paused;
        self.state = State::Stopping;
        self.file.clear();
        self.end = true;
        self.orders.clear();
        // a board that is heating or moving only reads these two when they have no number
        self.urgent.extend_from_slice(b"M108\nM410\n");
        self.open += 2;
        for line in ["M104 S0", "M140 S0", "M107", "G91", if paused { "G1 Z1 F600" } else { "G1 Z5 F600" }, "G90", "M82", "M105"] {
            // the last one, so that "stopped" is never seen with a heater that seems to be on
            self.orders.push_back(line.into());
        }
    }

    /// The person has seen what went wrong.
    pub fn forgive(&mut self) {
        if self.state == State::Failed && self.greeted {
            (self.state, self.trouble) = (State::Idle, None);
        }
    }

    fn fail(&mut self, kind: &'static str, text: &'static str, hint: &'static str, words: &str) {
        if self.trouble.is_none() || self.state != State::Failed {
            self.trouble = Some(Trouble { kind, text, hint, words: words.chars().filter(|c| !c.is_control()).take(200).collect() });
        }
        self.state = State::Failed;
        self.file.clear();
        self.orders.clear();
        self.end = true;
        self.open = 0;
        self.pause = None;
        // Whatever it is, it must not stay hot; and then it is greeted anew. But what somebody else has heated is not ours: it
        // may be printing from its card.
        self.urgent = if self.pressed { b"\nM104 S0\nM140 S0\nM107\n".to_vec() } else { Vec::new() };
        (self.greeted, self.pressed) = (false, false);
    }

    /// The cable was pulled, or the system took it away.
    pub fn gone(&mut self) {
        let (text, hint) = if self.state.has_job() {
            (
                "The connection to the printer broke while it was printing.",
                "The print can't go on, and the nozzle and the plate may stay hot. Go there and switch the heaters off: in the printer's own menu, often called Cooldown, or with its power switch.",
            )
        } else {
            ("The printer is not connected any more.", "Check the cable and whether the printer is on.")
        };
        self.fail("lost", text, hint, "");
        self.urgent.clear();
    }

    /// What came over the cable.
    pub fn hear(&mut self, bytes: &[u8], now: Time) {
        for &b in bytes {
            if b == b'\n' || b == b'\r' {
                if !self.input.is_empty() {
                    let line = String::from_utf8_lossy(&std::mem::take(&mut self.input)).trim().to_owned();
                    self.line(&line, now);
                }
            } else if self.input.len() < LINE_MAX {
                self.input.push(b);
            }
        }
    }

    fn line(&mut self, line: &str, now: Time) {
        // at a wrong speed there is only rubbish, and that is no sign of life
        if line.is_empty() || line.chars().filter(|c| c.is_ascii_graphic() || *c == ' ').count() * 10 < line.chars().count() * 9 {
            return;
        }
        self.heard = now;
        let lower = line.to_ascii_lowercase();
        self.temperatures(line);
        if lower == "ok" || lower.starts_with("ok ") {
            return self.okay(now);
        }
        if let Some(number) = lower.strip_prefix("resend:").or_else(|| lower.strip_prefix("resend ")).or_else(|| lower.strip_prefix("rs "))
        {
            let number = number.trim().trim_start_matches('n').split(|c: char| !c.is_ascii_digit()).next().and_then(|n| n.parse().ok());
            return self.again(number, now);
        }
        if let Some(words) = lower.strip_prefix("error:") {
            return self.error(words.trim(), line[6..].trim(), now);
        }
        if lower.starts_with("!! kill") {
            return self.error("halted", line, now);
        }
        if lower == "start" || lower.starts_with("start\u{0}") {
            if self.state.has_job() {
                self.fail(
                    "refused",
                    "The printer has restarted by itself.",
                    "The print can't go on. Look at the printer; a weak power supply or a loose plug can be the reason.",
                    "",
                );
            }
            // it begins to count anew, and what was ordered before is over
            (self.greeted, self.greet, self.pressed) = (false, now + 200, false);
            self.orders.clear();
            self.urgent.clear();
            return;
        }
        if let Some(rest) = lower.strip_prefix("echo:busy:").or_else(|| lower.strip_prefix("busy:")) {
            self.since = now;
            self.pokes = 0;
            self.waits = if rest.contains("paused for user") || rest.contains("paused for input") {
                "The printer waits for you at its screen.".into()
            } else {
                String::new()
            };
            return;
        }
        // an empty table, says the board; so whatever we wait for got lost
        if lower == "wait" && self.open > 0 && now.saturating_sub(self.since) > 500 {
            self.since = now.saturating_sub(LONG);
            return;
        }
        if let Some(action) = line.strip_prefix("//action:") {
            return self.action(action.trim());
        }
        if line.starts_with("FIRMWARE_NAME:") {
            self.introduces(line);
        } else if let Some(cap) = line.strip_prefix("Cap:")
            && let Some((name, value)) = cap.rsplit_once(':')
            && name == "AUTOREPORT_TEMP"
            && value.trim() == "1"
        {
            self.board.can_report = true;
        }
    }

    fn introduces(&mut self, line: &str) {
        const KEYS: [&str; 7] =
            ["FIRMWARE_NAME:", "SOURCE_CODE_URL:", "PROTOCOL_VERSION:", "MACHINE_TYPE:", "KINEMATICS:", "EXTRUDER_COUNT:", "UUID:"];
        let value = |key: &str| {
            let rest = line.split_once(key)?.1;
            let end = KEYS.iter().filter_map(|k| rest.find(k)).min().unwrap_or(rest.len());
            Some(rest[..end].trim().chars().take(80).collect::<String>())
        };
        self.board.firmware = value("FIRMWARE_NAME:").unwrap_or_default();
        self.board.machine = value("MACHINE_TYPE:").unwrap_or_default();
        self.board.extruders = value("EXTRUDER_COUNT:").and_then(|n| n.parse().ok()).unwrap_or(1);
    }

    fn action(&mut self, what: &str) {
        match what.split_whitespace().next().unwrap_or_default() {
            // somebody pressed it at the printer
            "pause" | "paused" => self.pause(),
            "resume" | "resumed" => self.resume(),
            "cancel" => self.stop(),
            "notification" => self.waits = what.trim_start_matches("notification").trim().chars().take(120).collect(),
            _ => {}
        }
    }

    /// ` T:21.5 /0.0 B:22.0 /60.0 T0:21.5 /0.0 @:0`
    fn temperatures(&mut self, line: &str) {
        let mut rest = line;
        let mut many = Vec::new();
        while let Some(at) = rest.find(':') {
            let name = rest[..at].rsplit(|c: char| c.is_whitespace()).next().unwrap_or_default().to_owned();
            rest = &rest[at + 1..];
            let mut parts = rest.trim_start().split_ascii_whitespace();
            let Some(now) = parts.next().and_then(|n| n.split('/').next()?.parse::<f64>().ok()).filter(|n| n.is_finite()) else { continue };
            let target = rest.split('/').nth(1).filter(|_| rest.find('/').is_some_and(|s| rest.find(':').is_none_or(|c| s < c)));
            let Some(target) = target.and_then(|t| t.split_ascii_whitespace().next()?.parse::<f64>().ok()) else { continue };
            let heat = Heat { now, target };
            match name.as_str() {
                "T" => many.insert(0, (usize::MAX, heat)),
                "B" => self.bed = Some(heat),
                "C" => self.chamber = Some(heat),
                _ => {
                    if let Some(index) = name.strip_prefix('T').and_then(|n| n.parse::<usize>().ok()).filter(|i| *i < 16) {
                        many.push((index, heat));
                    }
                }
            }
        }
        // T alone is the one in use; with several all of them follow by number
        let each: Vec<_> = many.iter().filter(|m| m.0 != usize::MAX).collect();
        if !each.is_empty() {
            self.nozzles = vec![Heat::default(); each.iter().map(|m| m.0 + 1).max().unwrap_or(1)];
            each.into_iter().for_each(|(i, h)| self.nozzles[*i] = *h);
        } else if let Some((_, heat)) = many.first() {
            self.nozzles = vec![*heat];
        }
    }

    fn okay(&mut self, now: Time) {
        if !self.greeted {
            (self.greeted, self.open, self.since, self.asked) = (true, 0, now, 0);
            self.board = Board::default();
            if self.state == State::Greeting {
                self.state = State::Idle;
            }
            self.orders.push_front("M115".into());
            return;
        }
        if self.error {
            // this one belongs to the error
            (self.error, self.pause, self.open, self.since) = (false, None, 0, now);
            return;
        }
        if self.open == 0 {
            return;
        }
        if self.count == Count::Asked {
            self.forget_numbers();
            (self.count, self.since) = (Count::Trial, now);
            return;
        }
        self.open -= 1;
        self.since = now;
        self.odd = 0;
        self.waits.clear();
        // several are open after questions in between. Perhaps one was only lost on its way back: the others get a moment, then it goes on
        self.pause = (self.open > 0).then_some(now + AFTER_ERROR);
        if self.open == 0 {
            self.pokes = 0;
        }
        if self.count == Count::Trial {
            self.count = Count::Counts;
            if self.board.can_report {
                self.board.reports = true;
                self.orders.push_front("M155 S2".into());
            }
        }
        self.settle();
    }

    /// Everything that was sent before `cursor` and has no open `ok` is done.
    fn settle(&mut self) {
        let certain = self.cursor.saturating_sub(self.open);
        while self.from_file.front().is_some_and(|n| *n < certain) {
            self.from_file.pop_front();
            self.done += 1;
        }
    }

    /// The board asks for a line again. It says so twice, in the words of the error and with "Resend", and either may be broken itself.
    fn again(&mut self, number: Option<u32>, now: Time) {
        if !self.greeted {
            return;
        }
        let first = !self.error;
        (self.since, self.pokes, self.error, self.pause) = (now, 0, true, Some(now + AFTER_ERROR));
        if matches!(self.count, Count::Not | Count::Asked) {
            // it is told once more where to begin, if there is anything to count
            return;
        }
        let known = number.filter(|n| *n == self.next || self.kept.iter().any(|s| s.number == *n));
        match known {
            // at the number after the last it has everything
            Some(number) => (self.cursor, self.odd) = (number, 0),
            // the beginning got lost on its way
            None if self.count == Count::Trial => self.count = Count::Asked,
            None if !first => {}
            None => {
                // the next new line brings the question up once more
                self.cursor = self.next;
                self.odd += 1;
                if self.odd < 4 {
                    return;
                }
                if self.state.has_job() {
                    let words = number.map(|n| format!("asked for line {n}")).unwrap_or_default();
                    self.fail(
                        "refused",
                        "The printer has lost the thread.",
                        "The print can't go on. It may have restarted by itself; look at it.",
                        &words,
                    );
                }
                // it counts differently
                (self.greeted, self.greet) = (false, now + AFTER_ERROR);
            }
        }
    }

    fn error(&mut self, lower: &str, words: &str, now: Time) {
        // these are answered with Resend, which follows
        if ["checksum", "line number", "last line"].iter().any(|w| lower.contains(w)) {
            let last = lower.rsplit(':').next().and_then(|n| n.trim().parse::<u32>().ok());
            return self.again(last.map(|n| n.saturating_add(1)), now);
        }
        let end = ["halted", "kill", "heating failed", "thermal", "maxtemp", "mintemp", "stopped", "m999"];
        if end.iter().any(|w| lower.contains(w)) {
            self.fail(
                "refused",
                "The printer has stopped for safety.",
                "Look at the printer. It has to be switched off and on before it prints again.",
                words,
            );
        } else {
            // something it does not know or cannot do; it says ok all the same
            self.waits = words.chars().filter(|c| !c.is_control()).take(120).collect();
        }
    }

    /// What goes out now. Call it often: after something was heard, and at least every 100 ms.
    pub fn say(&mut self, now: Time) -> Option<Vec<u8>> {
        if !self.urgent.is_empty() {
            return Some(std::mem::take(&mut self.urgent));
        }
        if !self.greeted {
            return (now >= self.greet).then(|| self.hello(now));
        }
        if let Some(until) = self.pause {
            if now < until {
                return None;
            }
            (self.pause, self.error, self.open, self.pokes, self.since) = (None, false, 0, 0, now);
            self.settle();
        }
        if self.open > 0 {
            return self.patience(now);
        }
        match self.count {
            Count::Not if self.pressed => return Some(self.begin_to_count(now)),
            Count::Not => {
                let (question, _) = self.pick(now)?;
                (self.open, self.since, self.heard, self.long) = (1, now, now, false);
                return Some(format!("{question}\n").into_bytes());
            }
            Count::Asked => return Some(self.begin_to_count(now)),
            Count::Trial if self.next == 1 => {
                self.orders.push_front("M105".into());
            }
            _ => {}
        }
        if self.cursor < self.next {
            // asked for again
            let line = self.old()?;
            let number = self.cursor;
            self.cursor += 1;
            return Some(self.out(&line, number, now));
        }
        let (line, file) = self.pick(now)?;
        let number = self.next;
        self.next += 1;
        self.cursor = self.next;
        if file {
            self.from_file.push_back(number);
        }
        self.keep(number, &line);
        Some(self.out(&line, number, now))
    }

    fn out(&mut self, line: &str, number: u32, now: Time) -> Vec<u8> {
        self.open += 1;
        self.since = now;
        if self.open == 1 {
            self.heard = now;
        }
        self.long = takes_long(line);
        numbered(number, line).into_bytes()
    }

    /// Nothing came back yet.
    fn patience(&mut self, now: Time) -> Option<Vec<u8>> {
        let silent = now.saturating_sub(self.heard);
        if silent > if self.long { DEAD_LONG } else { DEAD } {
            let hint = if self.pressed {
                "Check the cable. The nozzle and the plate may stay hot: look at the printer, and switch the heaters off in its own menu or with its power switch."
            } else {
                "Check the cable and whether the printer is on."
            };
            self.fail("timeout", "The printer does not answer any more.", hint, "");
            return None;
        }
        // seldom, and more and more so: the questions wait in the same small memory
        let wait = if self.long { LONG } else { LOST } << self.pokes.min(4);
        if now.saturating_sub(self.since) < wait {
            return None;
        }
        match self.count {
            Count::Not => {
                (self.open, self.since, self.pokes) = (self.open + 1, now, self.pokes + 1);
                return Some(b"\nM105\n".to_vec());
            }
            Count::Asked => {
                let (pokes, heard) = (self.pokes, self.heard);
                let out = self.begin_to_count(now);
                (self.pokes, self.heard) = (pokes + 1, heard);
                return Some(out);
            }
            _ => {}
        }
        // in the middle of sending again the next old line does the same
        let (number, line) = if self.cursor < self.next {
            let line = self.old()?;
            self.cursor += 1;
            (self.cursor - 1, line)
        } else {
            let number = self.next;
            self.next += 1;
            self.cursor = self.next;
            self.keep(number, "M105");
            (number, "M105".to_owned())
        };
        let (long, heard) = (self.long, self.heard);
        // an end of line may have been lost, too
        let mut out = b"\n".to_vec();
        out.extend(self.out(&line, number, now));
        (self.long, self.heard) = (long, heard);
        self.pokes += 1;
        Some(out)
    }

    /// The line at `cursor` once more; too often, and the cable is of no use.
    fn old(&mut self) -> Option<String> {
        let sent = self.kept.iter_mut().find(|s| s.number == self.cursor)?;
        sent.tries += 1;
        if sent.tries <= TRIES {
            return Some(sent.line.clone());
        }
        self.fail(
            "lost",
            "The cable delivers broken data.",
            "Use a shorter or better cable, away from motors and power supplies, and print again.",
            "",
        );
        None
    }

    fn keep(&mut self, number: u32, line: &str) {
        self.kept.push_back(Sent { number, line: line.to_owned(), tries: 0 });
        if self.kept.len() > KEPT {
            self.kept.pop_front();
        }
    }

    /// The next new line, and whether it is one of the file.
    fn pick(&mut self, now: Time) -> Option<(String, bool)> {
        if let Some(order) = self.orders.pop_front() {
            return Some((order, false));
        }
        match self.state {
            State::Pausing => {
                self.state = State::Paused;
            }
            State::Resuming => self.state = State::Printing,
            State::Stopping => self.state = State::Stopped,
            _ => {}
        }
        if self.state == State::Printing {
            while let Some(line) = self.file.pop_front() {
                if line == "\u{1}" {
                    self.layer += 1;
                    continue;
                }
                self.follow(&line);
                return Some((line, true));
            }
            if self.end {
                // the last moves are still being made
                if !self.last {
                    self.last = true;
                    return Some(("M400".into(), false));
                }
                self.from_file.clear();
                self.state = State::Finished;
                self.left = Some(0);
            }
        }
        if now.saturating_sub(self.asked) >= ASK && !self.board.reports {
            self.asked = now;
            // the answer to the first question got lost, or it is a very old board that does not know it
            let again = self.board.firmware.is_empty() && self.whos < 5;
            self.whos += u32::from(again);
            return Some((if again && self.whos % 2 == 1 { "M115" } else { "M105" }.into(), false));
        }
        None
    }

    /// Remembers how the moves are meant, for a pause.
    fn follow(&mut self, line: &str) {
        let mode = &mut self.mode;
        match command(line) {
            "G90" => (mode.relative, mode.relative_e) = (false, false),
            "G91" => (mode.relative, mode.relative_e) = (true, true),
            "M82" => mode.relative_e = false,
            "M83" => mode.relative_e = true,
            "G92" => mode.e = word(line, 'E').unwrap_or(mode.e),
            "G0" | "G1" | "G2" | "G3" => {
                if let Some(e) = word(line, 'E') {
                    mode.e = if mode.relative_e { mode.e + e } else { e };
                }
                mode.speed = word(line, 'F').unwrap_or(mode.speed);
            }
            "M73" => self.left = word(line, 'R').filter(|r| *r >= 0.0).map(|r| r as u32).or(self.left),
            _ => {}
        }
    }

    pub fn json(&self) -> Value {
        let heat = |h: &Heat| json!({"now": h.now, "target": h.target});
        json!({
            "state": format!("{:?}", self.state).to_lowercase(), "waits": self.waits, "nozzles": self.nozzles.iter().map(heat).collect::<Vec<_>>(),
            "bed": self.bed.as_ref().map(heat), "chamber": self.chamber.as_ref().map(heat), "done": self.done, "layer": self.layer, "left": self.left,
            "firmware": self.board.firmware, "machine": self.board.machine,
            "error": self.trouble.as_ref().map(|t| json!({"kind": t.kind, "text": t.text, "hint": t.hint, "detail": t.words})),
        })
    }
}
