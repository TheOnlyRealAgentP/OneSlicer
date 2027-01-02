//! Heat that was switched on from here and has nothing to print goes off again when nobody touches anything for a while. It works while the
//! connection is there, and the app has to say so.
//!
//! **What must stay true:** every heater that gets hot because of an order from here is watched, also when the answer came too late or never. The
//! heat of a print is never touched, whoever started it, and heat that somebody else has set is theirs. The order to cool is repeated until the
//! printer says that it is off, and when that doesn't help a person is told.

use crate::hands::free;
use crate::model::{Action, Heat, State, Status};
use std::collections::BTreeMap;
use std::time::{Duration, Instant, SystemTime};

/// Minutes, until the person wants another number.
pub const USUAL: f64 = 30.0;
/// A number a person may choose. 0: it stays on.
pub const MOST: f64 = 240.0;
/// An order that was taken shows up within this time, and one of which nobody knows whether it arrived within that: Klipper may still be homing.
const SOON: Duration = Duration::from_secs(15);
const LATER: Duration = Duration::from_secs(180);
/// Between two orders to cool, and after so many of them without success a person is told.
const AGAIN: Duration = Duration::from_secs(6);
const PATIENCE: u32 = 3;
/// So many earlier numbers of a heater are kept.
const MANY: usize = 2;
/// A connection that breaks comes back within this time, as a rule; only then a person is told that nobody can switch it off from here.
const GONE: Duration = Duration::from_secs(60);

/// A point in time that also counts while the device sleeps: one of the two clocks stands still then.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    steady: Instant,
    clock: SystemTime,
}

impl Moment {
    pub fn now() -> Self {
        Self { steady: Instant::now(), clock: SystemTime::now() }
    }

    /// The longer one of the two: too early is harmless here, too late is not.
    pub fn since(&self, before: &Self) -> Duration {
        let clock = self.clock.duration_since(before.clock).unwrap_or_default();
        self.steady.saturating_duration_since(before.steady).max(clock)
    }

    #[cfg(test)]
    fn plus(&self, more: Duration) -> Self {
        Self { steady: self.steady + more, clock: self.clock + more }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Heater {
    Nozzle(usize),
    Bed,
    Chamber,
}

impl Heater {
    /// The order that switches it off.
    pub fn off(self) -> Action {
        match self {
            Self::Nozzle(index) => Action::Nozzle { index, degrees: 0.0 },
            Self::Bed => Action::Bed { degrees: 0.0 },
            Self::Chamber => Action::Chamber { degrees: 0.0 },
        }
    }
}

/// All heaters of a printer and how hot each should be, as it says.
pub fn heaters(status: &Status) -> Vec<(Heater, &Heat)> {
    let nozzles = status.nozzles.iter().enumerate().map(|(i, h)| (Heater::Nozzle(i), h));
    nozzles.chain(status.bed.iter().map(|h| (Heater::Bed, h))).chain(status.chamber.iter().map(|h| (Heater::Chamber, h))).collect()
}

/// What we have ordered of one heater.
#[derive(Clone, Debug)]
struct Wanted {
    /// The numbers that were ordered here, the newest last: one of them is refused, and the one before stays. Empty: the printer chose it, for a
    /// filament or by a typed line, or a person wants it off whoever has set it.
    degrees: Vec<f64>,
    /// The printer has shown it since.
    seen: bool,
    /// What it showed when the order went out. It may still say that for a moment; anything else was set by somebody else.
    before: Option<f64>,
}

#[derive(Debug)]
struct Ours {
    /// When somebody did something last.
    touched: Moment,
    heaters: BTreeMap<Heater, Wanted>,
    /// An order may still show up for so long after its answer, and as long as there is none.
    ordered: Moment,
    grace: Duration,
    asked: bool,
    /// Whatever gets hot in this time is ours as well, except for these: they were on before.
    open: Option<Vec<Heater>>,
    /// Somebody wants it off now.
    off: bool,
    tried: Option<Moment>,
    tries: u32,
    /// The orders of the last try are still on their way.
    running: bool,
    /// Nobody could reach it since then, and whether that was said.
    lost: Option<(Moment, bool)>,
}

#[derive(Debug)]
pub struct Warm {
    minutes: f64,
    printers: BTreeMap<String, Ours>,
}

impl Default for Warm {
    fn default() -> Self {
        Self { minutes: USUAL, printers: BTreeMap::new() }
    }
}

/// Does this order switch on a heater? Filament only moves through a hot nozzle, and some printers leave it hot.
pub fn orders_heat(action: &Action) -> bool {
    match action {
        Action::Load { .. } | Action::Unload => true,
        Action::Nozzle { degrees, .. } | Action::Bed { degrees } | Action::Chamber { degrees } => *degrees > 0.0,
        // whoever types something that nobody knows here may heat with it
        Action::Line { text } => crate::hands::may_heat(text),
        _ => false,
    }
}

impl Warm {
    pub fn minutes(&self) -> f64 {
        self.minutes
    }

    pub fn set(&mut self, minutes: f64) {
        self.minutes = minutes.clamp(0.0, MOST);
    }

    fn ours(&mut self, printer: &str, now: Moment) -> &mut Ours {
        let new = || Ours { touched: now, heaters: BTreeMap::new(), ordered: now, grace: SOON, asked: false, open: None, off: false, tried: None, tries: 0, running: false, lost: None };
        let ours = self.printers.entry(printer.to_owned()).or_insert_with(new);
        (ours.touched, ours.off, ours.tried, ours.tries) = (now, false, None, 0);
        ours
    }

    /// An order that heats goes out now. Before that, because nobody knows whether its answer will come. `status`: what the printer said last.
    pub fn heated(&mut self, printer: &str, action: &Action, status: &Status, now: Moment) {
        let ours = self.ours(printer, now);
        // a macro may go home first, and filament is cut and pulled out before it gets hot
        let long = matches!(action, Action::Line { .. } | Action::Load { .. } | Action::Unload);
        (ours.ordered, ours.grace, ours.asked) = (now, if long { LATER } else { SOON }, true);
        let one = match action {
            Action::Nozzle { index, degrees } => Some((Heater::Nozzle(*index), *degrees)),
            Action::Bed { degrees } => Some((Heater::Bed, *degrees)),
            Action::Chamber { degrees } => Some((Heater::Chamber, *degrees)),
            _ => None,
        };
        match one {
            Some((heater, degrees)) => {
                let before = heaters(status).into_iter().find(|(h, _)| *h == heater).and_then(|(_, h)| h.target);
                let old = ours.heaters.remove(&heater).map(|w| w.degrees).unwrap_or_default();
                let last = old.len().saturating_sub(MANY);
                ours.heaters.insert(heater, Wanted { degrees: old[last..].iter().copied().chain([degrees]).collect(), seen: false, before });
            }
            None => {
                let on = |h: &Heat| h.target.is_some_and(|t| t > 0.0);
                let theirs = heaters(status).into_iter().filter(|(heater, h)| on(h) && !ours.heaters.contains_key(heater)).map(|(heater, _)| heater);
                ours.open = Some(theirs.collect());
            }
        }
    }

    /// How the order went. Only a clear no means that it does not get hot because of it.
    pub fn answered(&mut self, printer: &str, action: &Action, refused: bool, sure: bool, now: Moment) {
        let Some(ours) = self.printers.get_mut(printer) else { return };
        (ours.ordered, ours.asked) = (now, false);
        if refused {
            let mut no = |heater: Heater, degrees: f64| {
                let Some(wanted) = ours.heaters.get_mut(&heater) else { return };
                if let Some(at) = wanted.degrees.iter().rposition(|d| *d == degrees) {
                    wanted.degrees.remove(at);
                    if wanted.degrees.is_empty() {
                        ours.heaters.remove(&heater);
                    }
                }
            };
            match action {
                Action::Nozzle { index, degrees } => no(Heater::Nozzle(*index), *degrees),
                Action::Bed { degrees } => no(Heater::Bed, *degrees),
                Action::Chamber { degrees } => no(Heater::Chamber, *degrees),
                _ => ours.open = None,
            }
            if ours.heaters.is_empty() && ours.open.is_none() {
                self.printers.remove(printer);
            }
        } else if !sure {
            ours.grace = LATER;
        }
    }

    /// Somebody is there and does something with this printer.
    pub fn touch(&mut self, printer: &str, now: Moment) -> bool {
        let Some(ours) = self.printers.get_mut(printer).filter(|o| !o.off) else { return false };
        (ours.touched, ours.tried, ours.tries) = (now, None, 0);
        true
    }

    /// Somebody wants everything off, whoever has switched it on. It is tried until the printer says so.
    /// `tried`: the first order has just gone out.
    pub fn switch_off(&mut self, printer: &str, status: &Status, now: Moment, tried: bool) {
        let all: Vec<Heater> = heaters(status).into_iter().filter(|(_, h)| h.target.is_some_and(|t| t > 0.0)).map(|(heater, _)| heater).collect();
        let ours = self.ours(printer, now);
        for heater in all {
            ours.heaters.insert(heater, Wanted { degrees: Vec::new(), seen: true, before: None });
        }
        (ours.off, ours.tried) = (true, tried.then_some(now));
        if ours.heaters.is_empty() {
            self.forget(printer);
        }
    }

    /// `None`: nothing is watched there. Whether it was told to cool already, and whether a person wanted that.
    pub fn tried(&self, printer: &str) -> Option<(bool, bool)> {
        self.printers.get(printer).map(|o| (o.tries > 0, o.off))
    }

    /// The orders of a try have been answered, or nobody waits for it any more.
    pub fn finished(&mut self, printer: &str) {
        if let Some(ours) = self.printers.get_mut(printer) {
            ours.running = false;
        }
    }

    /// Printers that should be off by now and can't be reached: each is named once, for a person.
    pub fn lost(&mut self, now: Moment, there: impl Fn(&str) -> bool) -> Vec<String> {
        let over: Vec<String> = self.printers.iter().filter(|(p, o)| o.off || self.left(p, now) == Some(Duration::ZERO)).map(|(p, _)| p.clone()).collect();
        let mut out = Vec::new();
        for (printer, ours) in &mut self.printers {
            if there(printer) {
                ours.lost = None;
            } else if over.contains(printer) {
                let (since, said) = ours.lost.get_or_insert((now, false));
                if !*said && now.since(since) >= GONE {
                    *said = true;
                    out.push(printer.clone());
                }
            }
        }
        out
    }

    /// The heaters that are hot because of us, or may still get hot.
    pub fn hot(&self, printer: &str) -> Vec<Heater> {
        let Some(ours) = self.printers.get(printer) else { return Vec::new() };
        let mut out: Vec<Heater> = ours.heaters.keys().copied().collect();
        if let (Some(theirs), true) = (&ours.open, out.is_empty()) {
            out.extend([Heater::Nozzle(0), Heater::Bed].into_iter().filter(|h| !theirs.contains(h)));
        }
        out
    }

    pub fn forget(&mut self, printer: &str) {
        self.printers.remove(printer);
    }

    /// Takes in what the printer says.
    pub fn follow(&mut self, printer: &str, status: &Status, now: Moment) {
        let Some(ours) = self.printers.get_mut(printer) else { return };
        // a print needs its heat and ends with its own orders
        if status.state.has_job() {
            return self.forget(printer);
        }
        let waits = ours.asked || now.since(&ours.ordered) < ours.grace;
        let all = heaters(status);
        if let Some(theirs) = &ours.open {
            for (heater, heat) in &all {
                if let Some(target) = heat.target.filter(|t| *t > 0.0 && waits && !theirs.contains(heater)) {
                    ours.heaters.entry(*heater).or_insert(Wanted { degrees: vec![target], seen: true, before: None });
                }
            }
            if !waits {
                ours.open = None;
            }
        }
        // somebody is at work with it: what it says now may be half of something
        if free(status.state).is_err() {
            return;
        }
        ours.heaters.retain(|heater, wanted| {
            let Some(target) = all.iter().find(|(h, _)| h == heater).and_then(|(_, h)| h.target) else { return true };
            let same = target > 0.0 && (wanted.degrees.is_empty() || wanted.degrees.iter().any(|d| (d - target).abs() < 1.5));
            wanted.seen |= same;
            // Not ours any more: it is off, or somebody has set something else. Before our own order has shown up it may say what was before
            let old = target <= 0.0 || wanted.before.is_none_or(|b| (b - target).abs() < 1.5);
            same || !wanted.seen && waits && old
        });
        if ours.heaters.is_empty() && ours.open.is_none() {
            self.forget(printer);
        }
    }

    /// How long it still stays on. `None`: nobody here watches over it.
    pub fn left(&self, printer: &str, now: Moment) -> Option<Duration> {
        let ours = self.printers.get(printer).filter(|_| self.minutes > 0.0)?;
        Some(Duration::from_secs_f64(self.minutes * 60.0).saturating_sub(now.since(&ours.touched)))
    }

    /// What has to be switched off now, again and again until it is off. `free`: the printer is there and does nothing else; one that works waits.
    /// The last one of each: it was tried often enough, and a person should know.
    pub fn due(&mut self, now: Moment, free: impl Fn(&str) -> bool) -> Vec<(String, Vec<Heater>, bool)> {
        let over: Vec<String> =
            self.printers.iter().filter(|(p, o)| (o.off || self.left(p, now) == Some(Duration::ZERO)) && free(p)).map(|(p, _)| p.clone()).collect();
        let mut out = Vec::new();
        for printer in over {
            let hot = self.hot(&printer);
            let Some(ours) = self.printers.get_mut(&printer) else { continue };
            if hot.is_empty() || ours.running || ours.tried.is_some_and(|t| now.since(&t) < AGAIN) {
                continue;
            }
            (ours.tried, ours.tries, ours.running) = (Some(now), ours.tries + 1, true);
            out.push((printer, hot, ours.tries == PATIENCE));
        }
        out
    }
}

/// The printer is there and nothing is printed or moved: only then a heater is switched off by itself.
pub fn rests(state: State) -> bool {
    free(state).is_ok() || state == State::Attention
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(state: State, nozzle: f64, bed: f64) -> Status {
        let heat = |target: f64| Heat::new(Some(24.0), Some(target), None);
        Status { state, nozzles: vec![heat(nozzle)], bed: Some(heat(bed)), ..Status::default() }
    }

    fn nozzle(degrees: f64) -> Action {
        Action::Nozzle { index: 0, degrees }
    }

    const MINUTE: Duration = Duration::from_secs(60);

    #[test]
    fn off_after_half_an_hour_without_a_touch() {
        let (mut warm, start) = (Warm::default(), Moment::now());
        let at = |minutes: u32| start.plus(MINUTE * minutes);
        warm.heated("a", &nozzle(200.0), &status(State::Idle, 0.0, 0.0), start);
        warm.follow("a", &status(State::Idle, 200.0, 0.0), at(1));
        assert!(warm.due(at(29), |_| true).is_empty());
        assert!(warm.touch("a", at(20)));
        assert!(warm.due(at(49), |_| true).is_empty());
        assert!(warm.due(at(51), |_| false).is_empty(), "it is not there or works: nobody forgets it");
        assert_eq!(warm.due(at(52), |_| true), [("a".to_owned(), vec![Heater::Nozzle(0)], false)]);
        // off: nothing more to do
        warm.follow("a", &status(State::Idle, 0.0, 0.0), at(53));
        assert!(warm.left("a", at(53)).is_none() && warm.due(at(60), |_| true).is_empty());
    }

    #[test]
    fn again_and_again_until_it_is_off() {
        let (mut warm, start) = (Warm::default(), Moment::now());
        let after = |seconds: u64| start.plus(MINUTE * 31 + Duration::from_secs(seconds));
        warm.heated("a", &Action::Bed { degrees: 60.0 }, &status(State::Idle, 0.0, 0.0), start);
        let hot = status(State::Idle, 0.0, 60.0);
        warm.follow("a", &hot, start.plus(MINUTE));
        let tries: Vec<(u64, bool)> = (0..60).filter_map(|s| {
            warm.follow("a", &hot, after(s));
            let due = warm.due(after(s), |_| true).first().map(|d| (s, d.2));
            // its answer takes a while: nothing piles up behind it
            if s % 9 == 8 {
                warm.finished("a");
            }
            due
        }).collect();
        assert_eq!(tries, [(0, false), (9, false), (18, true), (27, false), (36, false), (45, false), (54, false)], "a person is told once");
    }

    #[test]
    fn a_printer_that_is_gone() {
        let (mut warm, start) = (Warm::default(), Moment::now());
        let at = |seconds: u64| start.plus(MINUTE * 30 + Duration::from_secs(seconds));
        warm.heated("a", &Action::Bed { degrees: 60.0 }, &status(State::Idle, 0.0, 0.0), start);
        warm.follow("a", &status(State::Idle, 0.0, 60.0), start.plus(MINUTE));
        assert!(warm.lost(start.plus(MINUTE * 5), |_| false).is_empty(), "there is still time");
        assert!(warm.lost(at(1), |_| false).is_empty() && warm.lost(at(30), |_| true).is_empty() && warm.lost(at(40), |_| false).is_empty());
        assert!(warm.lost(at(90), |_| false).is_empty());
        assert_eq!((warm.lost(at(101), |_| false), warm.lost(at(200), |_| false)), (vec!["a".to_owned()], vec![]), "once");
    }

    #[test]
    fn whose_heat_it_is() {
        let (mut warm, start) = (Warm::default(), Moment::now());
        let at = |seconds: u64| start.plus(Duration::from_secs(seconds));
        let cold = status(State::Idle, 0.0, 0.0);
        warm.heated("a", &nozzle(200.0), &cold, start);
        // the printer still says what was before
        warm.follow("a", &cold, at(3));
        warm.follow("a", &status(State::Idle, 200.0, 0.0), at(5));
        assert_eq!(warm.hot("a"), [Heater::Nozzle(0)]);
        // somebody else heats the bed: not ours, and the nozzle still is
        warm.follow("a", &status(State::Idle, 200.0, 60.0), at(20));
        assert_eq!(warm.hot("a"), [Heater::Nozzle(0)]);
        // and sets the nozzle to something else
        warm.follow("a", &status(State::Idle, 215.0, 60.0), at(30));
        assert!(warm.left("a", at(30)).is_none());
        // before the first one has seen its own number somebody else sets another one
        warm.heated("b", &nozzle(200.0), &cold, start);
        warm.follow("b", &cold, at(1));
        assert!(warm.left("b", at(1)).is_some());
        warm.follow("b", &status(State::Idle, 210.0, 0.0), at(2));
        assert!(warm.left("b", at(2)).is_none(), "210 is theirs");
        // a new number from here: for a moment it still says the old one
        warm.heated("a", &nozzle(200.0), &cold, at(40));
        warm.follow("a", &status(State::Idle, 200.0, 0.0), at(41));
        warm.heated("a", &nozzle(220.0), &status(State::Idle, 200.0, 0.0), at(42));
        warm.follow("a", &status(State::Idle, 200.0, 0.0), at(43));
        warm.follow("a", &status(State::Idle, 220.0, 0.0), at(44));
        assert_eq!(warm.hot("a"), [Heater::Nozzle(0)]);
    }

    #[test]
    fn nobody_knows_whether_it_arrived() {
        let (mut warm, start) = (Warm::default(), Moment::now());
        let at = |seconds: u64| start.plus(Duration::from_secs(seconds));
        let cold = status(State::Idle, 0.0, 0.0);
        warm.heated("a", &nozzle(200.0), &cold, start);
        warm.answered("a", &nozzle(200.0), false, false, start);
        warm.follow("a", &cold, at(100));
        warm.follow("a", &status(State::Idle, 200.0, 0.0), at(120));
        assert_eq!(warm.hot("a"), [Heater::Nozzle(0)], "two minutes later, when Klipper had time for it");
        // a clear no
        warm.heated("b", &nozzle(200.0), &cold, start);
        warm.answered("b", &nozzle(200.0), true, true, start);
        assert!(warm.left("b", at(1)).is_none());
        // a clear no to the next number: the one before is still hot, and still ours
        warm.heated("e", &nozzle(200.0), &cold, start);
        warm.answered("e", &nozzle(200.0), false, true, start);
        warm.follow("e", &status(State::Idle, 200.0, 0.0), at(1));
        warm.heated("e", &nozzle(900.0), &status(State::Idle, 200.0, 0.0), at(2));
        warm.answered("e", &nozzle(900.0), true, false, at(2));
        warm.follow("e", &status(State::Idle, 200.0, 0.0), at(60));
        assert_eq!(warm.hot("e"), [Heater::Nozzle(0)]);
        // one that never came
        warm.heated("c", &nozzle(200.0), &cold, start);
        warm.follow("c", &cold, at(50));
        assert!(warm.left("c", at(50)).is_some(), "its answer is still on its way");
        warm.answered("c", &nozzle(200.0), false, true, at(50));
        warm.follow("c", &cold, at(66));
        assert!(warm.left("c", at(66)).is_none());
        // a macro that goes home first and heats two minutes later
        let line = Action::Line { text: "PREHEAT".into() };
        warm.heated("d", &line, &cold, start);
        warm.answered("d", &line, false, true, at(60));
        warm.follow("d", &cold, at(150));
        warm.follow("d", &status(State::Idle, 0.0, 60.0), at(200));
        assert_eq!(warm.hot("d"), [Heater::Bed]);
    }

    #[test]
    fn what_the_printer_chooses_is_ours_too() {
        let (mut warm, start) = (Warm::default(), Moment::now());
        let at = |seconds: u64| start.plus(Duration::from_secs(seconds));
        // the bed was on already, by somebody else
        let before = status(State::Idle, 0.0, 55.0);
        warm.heated("a", &Action::Load { slot: "1-0".into() }, &before, start);
        warm.follow("a", &status(State::Busy, 220.0, 55.0), at(4));
        warm.follow("a", &status(State::Idle, 220.0, 55.0), at(60));
        assert_eq!(warm.hot("a"), [Heater::Nozzle(0)]);
        warm.answered("a", &Action::Load { slot: "1-0".into() }, false, true, at(60));
        // it may still get hot once more; after a while that is over
        warm.follow("a", &status(State::Idle, 0.0, 55.0), at(70));
        assert!(warm.left("a", at(70)).is_some());
        warm.follow("a", &status(State::Idle, 0.0, 55.0), at(250));
        assert!(warm.hot("a").is_empty() && warm.left("a", at(250)).is_none());
        assert!(orders_heat(&Action::Line { text: "M104 S200".into() }) && orders_heat(&Action::Line { text: "MY_MACRO".into() }));
        assert!(!orders_heat(&Action::Line { text: "M105".into() }) && !orders_heat(&Action::Bed { degrees: 0.0 }));
    }

    #[test]
    fn a_print_is_never_cooled() {
        let (mut warm, start) = (Warm::default(), Moment::now());
        warm.heated("a", &nozzle(200.0), &status(State::Idle, 0.0, 0.0), start);
        warm.follow("a", &status(State::Idle, 200.0, 0.0), start.plus(MINUTE));
        // it works with something nobody here knows: not now, but not forgotten either
        warm.follow("a", &status(State::Busy, 200.0, 0.0), start.plus(MINUTE * 40));
        assert!(warm.due(start.plus(MINUTE * 40), |_| rests(State::Busy)).is_empty());
        assert_eq!(warm.hot("a"), [Heater::Nozzle(0)]);
        for state in [State::Printing, State::Paused, State::Preparing] {
            let mut warm = Warm::default();
            warm.heated("a", &nozzle(200.0), &status(State::Idle, 0.0, 0.0), start);
            warm.follow("a", &status(state, 200.0, 0.0), start.plus(MINUTE));
            assert!(warm.hot("a").is_empty() && !rests(state), "{state:?}");
        }
        assert!(!rests(State::Unknown) && !rests(State::Offline) && rests(State::Finished) && rests(State::Failed));
    }

    #[test]
    fn somebody_wants_it_off() {
        let (mut warm, start) = (Warm::default(), Moment::now());
        warm.set(0.0);
        let hot = status(State::Idle, 200.0, 60.0);
        warm.switch_off("a", &hot, start, true);
        assert!(warm.due(start.plus(Duration::from_secs(1)), |_| true).is_empty(), "the first order has just gone out");
        let again = warm.due(start.plus(Duration::from_secs(11)), |_| true);
        assert_eq!(again, [("a".to_owned(), vec![Heater::Nozzle(0), Heater::Bed], false)], "also when nothing goes off by itself");
        assert!(!warm.touch("a", start.plus(Duration::from_secs(12))), "a touch does not keep it on");
        warm.follow("a", &status(State::Idle, 0.0, 0.0), start.plus(Duration::from_secs(13)));
        assert!(warm.hot("a").is_empty());
        // one that works right now: as soon as it is still
        warm.switch_off("b", &hot, start, false);
        assert!(warm.due(start, |_| false).is_empty());
        assert_eq!(warm.due(start.plus(MINUTE), |_| true).len(), 1);
        // everything was off already
        warm.switch_off("c", &status(State::Idle, 0.0, 0.0), start, true);
        assert!(warm.tried("c").is_none());
    }

    #[test]
    fn the_time_goes_on_while_the_device_sleeps() {
        let start = Moment::now();
        // only the clock on the wall went on
        let woken = Moment { steady: start.steady + Duration::from_secs(5), clock: start.clock + MINUTE * 45 };
        assert_eq!(woken.since(&start), MINUTE * 45);
        // it was set back meanwhile
        let back = Moment { steady: start.steady + MINUTE * 31, clock: start.clock - MINUTE * 60 };
        assert_eq!(back.since(&start), MINUTE * 31);
        let mut warm = Warm::default();
        warm.heated("a", &nozzle(200.0), &status(State::Idle, 0.0, 0.0), start);
        warm.follow("a", &status(State::Idle, 200.0, 0.0), start);
        assert_eq!(warm.due(woken, |_| true).len(), 1);
    }

    #[test]
    fn minutes_within_reason() {
        let mut warm = Warm::default();
        warm.set(1e9);
        assert_eq!(warm.minutes(), MOST);
        warm.set(-5.0);
        assert_eq!(warm.minutes(), 0.0);
        warm.heated("a", &nozzle(200.0), &status(State::Idle, 0.0, 0.0), Moment::now());
        assert!(warm.left("a", Moment::now()).is_none() && warm.due(Moment::now().plus(MINUTE * 999), |_| true).is_empty(), "0: it stays on");
    }
}
