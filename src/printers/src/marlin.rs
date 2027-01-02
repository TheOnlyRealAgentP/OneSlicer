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
//! Whoever only connects asks and does nothing else: `M105` (temperatures), `M115` (who are you) and `M27` (do you print from
//! your card), without numbers, because somebody else's print may run from the card. Marlin itself is also asked what it does when nobody uses it:
//! `M85` without a value only tells it (`M85.cpp`). Numbers, and everything that sets, heats or moves something, begin with the
//! first order of a person.
//!
//! **What must stay true:** nothing that moves or heats goes out while the board prints from its card. Before every such order, and
//! before the first line of a print, it is asked again. When it can't say, or when a heater is on that was not switched on from
//! here, the order is not sent and a person is asked: see [`Hand`].

use serde_json::{Value, json};
use std::collections::{BTreeMap, VecDeque};

/// Milliseconds of any clock that never goes back.
pub type Time = u64;

/// What it does when nobody uses it; without a value this only asks.
const IDLE: &str = "M85";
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
/// So long after the last move from here the head is still where it was. Marlin's own time for that (`DEFAULT_STEPPER_DEACTIVE_TIME`) is 120 s.
const MOTORS: Time = 100_000;
/// A print that reads nothing from its card for so long stands still: it is paused, or over.
const STILL: Time = 4_000;
/// Between two questions whether it prints from its card.
const CARD: Time = 5_000;
/// The same for one that had no word for it: perhaps the cable only broke it.
const CARD_SILENT: Time = 60_000;
/// An order that could not go out for so long is dropped: nobody expects it any more. A print may wait longer until its first line goes out.
const STALE: Time = 5_000;
const STALE_PRINT: Time = 30_000;
/// So long the word of a person holds that nothing is printed, counted from the last order.
const SURE: Time = 120_000;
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

/// Does it print from its own card? Over the cable nobody sees that without asking.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Card {
    /// It has not answered yet.
    #[default]
    Unknown,
    Free,
    Prints,
    /// It names a place in a file, and always the same: paused, stopped or done. Marlin 1.0 says that as long as a card is in.
    Stands,
    /// It has no word for that.
    Silent,
}

/// Why a person is asked before something moves or heats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doubt {
    Card,
    Stands,
    Heat,
}

impl Doubt {
    pub fn text(self) -> &'static str {
        match self {
            Doubt::Card => {
                "Is nothing printing right now? This printer can't say whether it prints from its own card, and moving or heating would ruin such a print. Look at it first."
            }
            Doubt::Stands => {
                "Is nothing printing right now? The printer has a file from its own card open, and it stands still: it may be paused, or done. Look at it first."
            }
            Doubt::Heat => {
                "Is nothing printing right now? A heater is on that was not switched on from here, so something else may be using the printer. Look at it first."
            }
        }
    }
}

/// What became of the last order that moves or heats.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Hand {
    #[default]
    None,
    /// The board is being asked.
    Waits,
    Sent,
    /// Not sent: it prints from its card.
    Prints,
    /// Not sent: a person has to look first, see [`Marlin::assure`].
    Ask(Doubt),
    /// Not sent: it did not answer in time, because it does something else.
    Late,
}

pub const PRINTS: (&str, &str) = ("The printer is printing from its own card.", "Wait until it is done. It can be stopped at its screen.");
pub const LATE: (&str, &str) = ("The printer is still busy with something else.", "Wait until it stands still, then press again.");

/// How hot each heater should be because of an order from here: the last two, as the board may still tell the one before.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OwnHeat(BTreeMap<u8, [f64; 2]>);

impl OwnHeat {
    pub const BED: u8 = 254;
    pub const CHAMBER: u8 = 255;

    pub fn set(&mut self, heater: u8, degrees: f64) {
        let pair = self.0.entry(heater).or_default();
        *pair = [pair[1], degrees];
    }

    /// Nobody else has switched it on, as far as its target tells.
    pub fn explains(&self, heater: u8, target: f64) -> bool {
        target <= 0.0 || self.0.get(&heater).is_some_and(|pair| pair.iter().any(|d| (d - target).abs() < 1.5))
    }

    fn hot(&self) -> bool {
        self.0.values().any(|pair| pair[1] > 0.0)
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
    /// it can move the nozzle a little while it prints (`M290`)
    pub can_nudge: bool,
    pub reports: bool,
    /// Seconds without work after which it stops altogether and switches everything off (`M85`); 0: it does not. `None`: it does not say.
    /// `M86` is no safety: it only counts while the nozzle is very hot, and a plate alone stays on.
    pub halts: Option<u32>,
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
    /// Where the head is, once somebody has asked (`M114`), and which axes have found their start since the board woke up.
    pub at: Option<[f64; 3]>,
    pub homed: [bool; 3],
    /// Percent, as it was ordered last; no board tells it.
    pub fan: Option<u8>,
    pub flow: u16,
    /// Millimeters that the nozzle was brought nearer (less) or further.
    pub offset: f64,
    /// It has said that it has stopped everything and does nothing any more.
    pub halted: bool,
    /// When something was moved from here last.
    moved: Time,
    /// What it said last.
    pub card: Card,

    card_asked: Time,
    /// The question for the card is on its way, what was heard since, and so often nothing was.
    asking: bool,
    told: Option<Card>,
    tries: u8,
    /// The place in the file it has named last, and since when it is the same.
    place: Option<(u64, u64, Time)>,
    /// The heat was asked for, too, before an order goes out.
    warmth: bool,
    /// Orders that move or heat, until it is clear that they may.
    held: VecDeque<String>,
    /// The same for a print that has just been started.
    unchecked: bool,
    waiting: Option<Time>,
    hand: Hand,
    /// A person has said that nothing is printed; good until then, and for the heat that was there.
    sure: Option<Time>,
    seen: OwnHeat,
    own: OwnHeat,
    tool: u8,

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

/// The number behind a letter: `X10.5`. Marlin needs no spaces: `M104S200T1`.
fn word(line: &str, letter: char) -> Option<f64> {
    let rest = &line[command(line).len()..];
    let fits = |i: usize, c: char| c.eq_ignore_ascii_case(&letter) && !rest[..i].ends_with(|b: char| b.is_ascii_alphabetic());
    rest.char_indices().filter(|(i, c)| fits(*i, *c)).find_map(|(i, c)| {
        let tail = &rest[i + c.len_utf8()..];
        let end = tail.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+'))).unwrap_or(tail.len());
        tail[..end].parse().ok()
    })
}

/// `X:10.00 Y:20.00 Z:5.00 E:0.00 Count X:800 Y:1600 Z:2000`
fn whereabouts(line: &str) -> Option<[f64; 3]> {
    let line = line.strip_prefix("ok ").unwrap_or(line).split("Count").next()?;
    let value = |axis: &str| line.split_once(axis)?.1.split_ascii_whitespace().next()?.parse::<f64>().ok().filter(|v| v.abs() < 1e5);
    line.starts_with("X:").then(|| Some([value("X:")?, value("Y:")?, value("Z:")?]))?
}

/// `G1` of `G1 X5` and of `G1X5`.
fn command(line: &str) -> &str {
    let end = line.char_indices().skip(1).find(|(_, c)| !(c.is_ascii_digit() || *c == '.')).map_or(line.len(), |(i, _)| i);
    &line[..end]
}

/// `SD printing byte 2134/815234`
fn place(lower: &str) -> Option<(u64, u64)> {
    let (at, all) = lower.split_once("sd printing byte")?.1.split_once('/')?;
    let number = |text: &str| text.trim().split(|c: char| !c.is_ascii_digit()).next()?.parse().ok();
    Some((number(at)?, number(all)?))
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

/// Goes out beside a print from the card, too: questions, fans, percent, a word on the screen.
fn harmless(line: &str) -> bool {
    line == IDLE || matches!(
        command(line),
        "M27" | "M105" | "M106" | "M107" | "M114" | "M115" | "M117" | "M118" | "M119" | "M155" | "M220" | "M221" | "M503"
    )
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
            at: None,
            homed: [false; 3],
            fan: None,
            flow: 100,
            offset: 0.0,
            halted: false,
            moved: now,
            card: Card::Unknown,
            card_asked: 0,
            asking: false,
            told: None,
            tries: 0,
            place: None,
            warmth: false,
            held: VecDeque::new(),
            unchecked: false,
            waiting: None,
            hand: Hand::None,
            sure: None,
            seen: OwnHeat::default(),
            own: OwnHeat::default(),
            tool: 0,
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
        self.forget_card();
        self.greet = now + GREET;
        // the first end of line closes whatever is left of an earlier conversation
        b"\nM105\n".to_vec()
    }

    fn forget_numbers(&mut self) {
        (self.next, self.cursor, self.open, self.pokes, self.odd) = (1, 1, 0, 0, 0);
        self.kept.clear();
        self.from_file.clear();
    }

    /// It is a new conversation: whatever it said about its card, and a person about it, is over.
    fn forget_card(&mut self) {
        (self.card, self.card_asked, self.asking, self.told, self.tries) = (Card::Unknown, 0, false, None, 0);
        (self.place, self.warmth) = (None, false);
        (self.sure, self.waiting, self.unchecked, self.own) = (None, None, false, OwnHeat::default());
        if !self.held.is_empty() {
            self.held.clear();
            self.hand = Hand::Late;
        }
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
    ///
    /// What moves or heats waits until the board has said that it does not print from its card; [`hand`](Self::hand) tells what became of it.
    pub fn order(&mut self, line: &str) -> bool {
        let Some(line) = clean(line).filter(|l| self.greeted && l.len() <= ORDER_MAX) else { return false };
        // what comes after one that waits must not overtake it
        if self.held.is_empty() && (harmless(&line) || self.state.has_job() && !self.unchecked) {
            self.pressed |= !matches!(command(&line), "M105" | "M115" | "M27") && line != IDLE;
            self.by_hand(&line);
            self.orders.push_back(line);
        } else {
            self.held.push_back(line);
            self.hand = Hand::Waits;
        }
        true
    }

    /// What an order of a person changes that the board does not tell by itself.
    fn by_hand(&mut self, line: &str) {
        match command(line) {
            "G28" => {
                let named = ['X', 'Y', 'Z'].map(|a| line.split_ascii_whitespace().skip(1).any(|w| w.starts_with(a)));
                for i in 0..3 {
                    self.homed[i] |= named[i] || named == [false; 3];
                }
                self.at = None;
            }
            "G0" | "G1" => self.at = None,
            // it counts from another place now, or in other millimeters
            "G92" | "G20" | "M206" | "M428" => self.lost_its_place(),
            "M17" | "M18" | "M84" => self.lost_its_place(),
            "M106" => self.fan = Some((word(line, 'S').unwrap_or(255.0).clamp(0.0, 255.0) / 2.55).round() as u8),
            "M107" => self.fan = Some(0),
            "M221" => self.flow = word(line, 'S').map_or(self.flow, |s| s.clamp(1.0, 999.0) as u16),
            "M290" => self.offset += word(line, 'Z').unwrap_or(0.0),
            _ => {}
        }
    }

    /// The motors were off, or something was printed: nobody knows where the head is.
    fn lost_its_place(&mut self) {
        (self.at, self.homed) = (None, [false; 3]);
    }

    /// Stops everything at once. Afterwards the board has to be switched off and on.
    pub fn halt(&mut self) {
        self.fail("halted", "Everything was stopped at once.", "Switch the printer off and on before you go on.", "");
        self.lost_its_place();
        // some boards read the first one even while they do something else
        self.urgent = b"\nM112\nM104 S0\nM140 S0\nM107\n".to_vec();
    }

    /// What became of the last order that moves or heats.
    pub fn hand(&self) -> Hand {
        self.hand
    }

    /// The same, and it is told only once.
    pub fn take_hand(&mut self) -> Hand {
        if self.hand == Hand::Waits { Hand::Waits } else { std::mem::take(&mut self.hand) }
    }

    /// A person has looked at the printer and says that nothing is printed. The order itself has to be given again.
    pub fn assure(&mut self, now: Time) {
        self.sure = Some(now + SURE);
        self.seen = OwnHeat::default();
        self.nozzles.iter().enumerate().for_each(|(i, h)| self.seen.set(i as u8, h.target));
        self.bed.iter().for_each(|h| self.seen.set(OwnHeat::BED, h.target));
        self.chamber.iter().for_each(|h| self.seen.set(OwnHeat::CHAMBER, h.target));
    }

    /// A print was started and the board has not yet said that it may begin.
    pub fn unchecked(&self) -> bool {
        self.unchecked
    }

    /// Something is hot that nobody here has switched on, and that nobody has seen who said that nothing is printed.
    fn foreign_heat(&self, sure: bool) -> bool {
        let foreign = |heater: u8, h: &Heat| !self.own.explains(heater, h.target) && !(sure && self.seen.explains(heater, h.target));
        let nozzles = self.nozzles.iter().enumerate().any(|(i, h)| foreign(i as u8, h));
        nozzles || self.bed.iter().any(|h| foreign(OwnHeat::BED, h)) || self.chamber.iter().any(|h| foreign(OwnHeat::CHAMBER, h))
    }

    /// What it means that it names a place in a file of its card.
    fn stands(&mut self, lower: &str, now: Time) -> Card {
        let Some((at, all)) = place(lower) else { return Card::Prints };
        if all == 0 {
            // no file is open
            self.place = None;
            return Card::Free;
        }
        let since = self.place.filter(|old| (old.0, old.1) == (at, all)).map_or(now, |old| old.2);
        self.place = Some((at, all, since));
        let cold = !self.nozzles.is_empty() && self.nozzles.iter().chain(&self.bed).chain(&self.chamber).all(|h| h.target <= 0.0);
        match now.saturating_sub(since) >= STILL {
            false => Card::Prints,
            true if at == all && cold => Card::Free,
            true => Card::Stands,
        }
    }

    /// This line only switches off what was switched on from here.
    fn cools_ours(&self, line: &str) -> bool {
        if harmless(line) {
            return true;
        }
        if word(line, 'S') != Some(0.0) {
            return false;
        }
        let tool = word(line, 'T').map_or(self.tool, |t| t as u8);
        let (heater, now) = match command(line) {
            "M104" => (tool, self.nozzles.get(usize::from(tool)).copied()),
            "M140" => (OwnHeat::BED, self.bed),
            "M141" => (OwnHeat::CHAMBER, self.chamber),
            _ => return false,
        };
        now.is_some_and(|h| h.target <= 0.0 || self.own.explains(heater, h.target))
    }

    /// The question for the card has been answered, or not: what follows from it for the orders that wait.
    fn judge(&mut self, now: Time) {
        if !std::mem::take(&mut self.asking) {
            return;
        }
        let card = match self.told.take() {
            Some(card) => card,
            // it may have been lost on its way
            None if self.tries < 2 => {
                (self.tries, self.card_asked) = (self.tries + 1, 0);
                return;
            }
            // it has known the question before, so only the cable is to blame
            None if matches!(self.card, Card::Free | Card::Prints | Card::Stands) => {
                self.tries = 0;
                if !self.held.is_empty() {
                    self.held.clear();
                    self.hand = Hand::Late;
                }
                self.card
            }
            None => Card::Silent,
        };
        (self.card, self.tries) = (card, 0);
        if card == Card::Prints {
            // from now on its heat belongs to that print
            (self.own, self.pressed, self.sure) = (OwnHeat::default(), false, None);
        }
        if std::mem::take(&mut self.unchecked) {
            self.waiting = None;
            // who starts a print has said that the plate is empty, so only a clear word stops it
            if card == Card::Prints { self.no_print(PRINTS) } else { self.pressed = true }
        }
        if self.held.is_empty() {
            return;
        }
        (self.waiting, self.warmth) = (None, false);
        let sure = self.sure.is_some_and(|until| now < until);
        // heat from here is switched off without a question: a print from the card would have set its own
        let cools = self.held.iter().all(|line| self.cools_ours(line));
        self.hand = match card {
            Card::Prints => Hand::Prints,
            _ if cools => Hand::Sent,
            // new heat since somebody has looked: something has begun
            _ if self.foreign_heat(sure) => Hand::Ask(Doubt::Heat),
            Card::Silent if !sure => Hand::Ask(Doubt::Card),
            Card::Stands if !sure => Hand::Ask(Doubt::Stands),
            _ => Hand::Sent,
        };
        if self.hand == Hand::Sent {
            self.pressed = true;
            self.sure = self.sure.filter(|_| sure).map(|_| now + SURE);
            for line in std::mem::take(&mut self.held) {
                self.by_hand(&line);
                self.orders.push_back(line);
            }
        }
        self.held.clear();
    }

    /// A print that was wanted does not begin. Nothing has gone out of it, so nothing is switched off either.
    fn no_print(&mut self, (text, hint): (&'static str, &'static str)) {
        self.trouble = Some(Trouble { kind: "busy", text, hint, words: String::new() });
        (self.state, self.unchecked, self.end) = (State::Failed, false, true);
        self.file.clear();
    }

    /// Nobody knows what it does, and whoever pressed something does not expect it any more.
    fn too_late(&mut self, now: Time) {
        if self.held.is_empty() && !self.unchecked {
            self.waiting = None;
            return;
        }
        let most = if self.unchecked { STALE_PRINT } else { STALE };
        if now.saturating_sub(*self.waiting.get_or_insert(now)) < most {
            return;
        }
        (self.waiting, self.warmth) = (None, false);
        if self.unchecked {
            self.no_print(LATE);
        }
        if !self.held.is_empty() {
            self.held.clear();
            self.hand = Hand::Late;
        }
    }

    /// Starts a print; the lines come with [`give`](Self::give).
    pub fn begin(&mut self) -> bool {
        if !self.greeted || self.state.has_job() || self.card == Card::Prints {
            return false;
        }
        (self.state, self.trouble, self.end, self.last) = (State::Printing, None, false, false);
        // it is asked once more before the first line
        (self.unchecked, self.card_asked, self.waiting) = (true, 0, None);
        (self.done, self.layer, self.left) = (0, 0, None);
        self.file.clear();
        self.from_file.clear();
        (self.mode, self.before) = (Mode::default(), None);
        self.waits.clear();
        self.lost_its_place();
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
        if self.unchecked {
            // nothing has gone out yet
            (self.state, self.unchecked, self.end, self.waiting) = (State::Stopped, false, true, None);
            return self.file.clear();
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
        // whatever a print from here has switched on, in whatever words
        let printed = self.state.has_job() && !self.unchecked;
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
        let ours = printed || self.pressed && self.own.hot() && self.card != Card::Prints;
        self.urgent = if ours { b"\nM104 S0\nM140 S0\nM107\n".to_vec() } else { Vec::new() };
        (self.greeted, self.pressed) = (false, false);
        self.forget_card();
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
        self.halted |= lower.contains("kill() called") || lower.contains("printer halted");
        self.temperatures(line);
        // some tell it by themselves now and then. Anything else that looks like it was broken on its way, and is asked again
        let card = if lower.contains("not sd printing") {
            self.place = None;
            Some(Card::Free)
        } else if lower.contains("sd printing byte") {
            Some(self.stands(&lower, now))
        } else {
            Some(Card::Prints).filter(|_| lower.contains("sd print paused") || lower.contains("sd printing paused"))
        };
        if let Some(card) = card {
            if self.asking {
                self.told = Some(card);
            } else if card == Card::Prints && !self.state.has_job() {
                self.card = card;
            }
        } else if self.asking && lower.contains("unknown command") && lower.contains("m27") {
            self.told = Some(Card::Silent);
        }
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
            self.lost_its_place();
            (self.fan, self.flow, self.offset, self.halted) = (None, 100, 0.0, false);
            // it begins to count anew, and what was ordered before is over
            (self.greeted, self.greet, self.pressed) = (false, now + 200, false);
            self.orders.clear();
            self.urgent.clear();
            self.forget_card();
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
        if let Some(at) = whereabouts(line) {
            self.at = Some(at);
        } else if let Some(seconds) = lower.strip_prefix("inactivity timeout ") {
            self.board.halts = seconds.split_ascii_whitespace().next().and_then(|s| s.parse().ok());
        } else if line.starts_with("FIRMWARE_NAME:") {
            self.introduces(line);
        } else if let Some(cap) = line.strip_prefix("Cap:")
            && let Some((name, value)) = cap.rsplit_once(':')
            && value.trim() == "1"
        {
            self.board.can_report |= name == "AUTOREPORT_TEMP";
            self.board.can_nudge |= name == "BABYSTEPPING";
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
        let first = self.board.firmware.is_empty();
        self.board.firmware = value("FIRMWARE_NAME:").unwrap_or_default();
        self.board.machine = value("MACHINE_TYPE:").unwrap_or_default();
        self.board.extruders = value("EXTRUDER_COUNT:").and_then(|n| n.parse().ok()).unwrap_or(1);
        // another program in the board may mean something else by it
        if first && self.board.firmware.starts_with("Marlin") && !self.state.has_job() {
            self.orders.push_back(IDLE.to_owned());
        }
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
            self.forget_card();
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
        self.too_late(now);
        // most boards let their motors go two minutes after the last move, and then a hand can push the head anywhere
        if self.homed.contains(&true) && !self.state.has_job() && now.saturating_sub(self.moved) > MOTORS {
            self.lost_its_place();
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
        self.judge(now);
        match self.count {
            // with a number and a checksum nothing of a question or an order can be misheard
            Count::Not if self.pressed || self.unchecked || !self.held.is_empty() => return Some(self.begin_to_count(now)),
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
            self.remember_heat(&order);
            if matches!(command(&order), "G0" | "G1" | "G28") {
                self.moved = now;
            }
            return Some((order, false));
        }
        let waits = self.unchecked || !self.held.is_empty();
        // what it said of its heat may be from before somebody started something
        if !self.held.is_empty() && !std::mem::replace(&mut self.warmth, true) {
            self.asked = now;
            return Some(("M105".into(), false));
        }
        let pause = if self.card == Card::Silent { CARD_SILENT } else { CARD };
        let time = now.saturating_sub(self.card_asked) >= pause || self.card_asked == 0;
        if waits || time && !self.state.has_job() {
            (self.asking, self.told, self.card_asked) = (true, None, now.max(1));
            return Some(("M27".into(), false));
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
                self.remember_heat(&line);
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
            let again = self.board.firmware.is_empty() && self.whos < 9;
            self.whos += u32::from(again);
            return Some((if again && self.whos % 2 == 1 { "M115" } else { "M105" }.into(), false));
        }
        None
    }

    /// Which heat is ours.
    fn remember_heat(&mut self, line: &str) {
        let degrees = || word(line, 'S').or_else(|| word(line, 'R'));
        let tool = word(line, 'T').map_or(self.tool, |t| t as u8);
        match command(line) {
            "M104" | "M109" => degrees().into_iter().for_each(|d| self.own.set(tool, d)),
            "M140" | "M190" => degrees().into_iter().for_each(|d| self.own.set(OwnHeat::BED, d)),
            "M141" | "M191" => degrees().into_iter().for_each(|d| self.own.set(OwnHeat::CHAMBER, d)),
            code => self.tool = code.strip_prefix('T').and_then(|t| t.parse().ok()).filter(|t| *t < 16).unwrap_or(self.tool),
        }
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
            "M106" | "M107" => self.by_hand(line),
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
