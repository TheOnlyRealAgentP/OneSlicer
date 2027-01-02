//! The page "Device": which groups of controls a printer has, what each of them says while it is closed, and one sentence about what is missing. The
//! same words in the app and on the web page, so this needs nothing but the state of a printer as `Status::json` writes it.

use serde_json::{Value, json};

/// How much the person wants to see.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mode {
    Easy,
    Intermediate,
    Pro,
}

impl Mode {
    pub fn from_name(name: &str) -> Self {
        match name {
            "easy" => Self::Easy,
            "pro" => Self::Pro,
            _ => Self::Intermediate,
        }
    }
}

/// One group of controls.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub id: &'static str,
    pub title: &'static str,
    /// How things are, in words; read out with the title while the group is closed.
    pub line: String,
    /// It fits the moment and is open unless the person has closed it.
    pub open: bool,
    /// Why nothing in it can be used right now.
    pub off: Option<&'static str>,
    /// What one should know before using it.
    pub note: Option<String>,
}

impl Group {
    fn json(&self) -> Value {
        json!({"id": self.id, "title": self.title, "line": self.line, "open": self.open, "off": self.off, "note": self.note})
    }
}

const WORKS: &str = "While the printer works nothing is moved by hand.";
const SLICED: &str = "While something is printed the heat stays as it was sliced.";
const BUSY: &str = "While the printer works nothing is heated by hand.";
/// Said before anybody needs it.
const NO_STOP: &str = "OneSlicer can't stop this printer at once. In an emergency switch it off at the printer.";

/// 45 s, 10 min, 1 h 30 min
fn time(seconds: u64) -> String {
    let minutes = seconds.div_ceil(60);
    match (minutes / 60, minutes % 60) {
        _ if seconds < 90 => format!("{seconds} s"),
        (0, minutes) => format!("{minutes} min"),
        (hours, 0) => format!("{hours} h"),
        (hours, minutes) => format!("{hours} h {minutes} min"),
    }
}

/// The real safety: what the printer itself does when nobody uses it. OneSlicer may be gone, and a phone falls asleep.
pub fn own_off(status: &Value) -> String {
    match status["own_off"].as_u64() {
        Some(0) => "This printer does not switch its heat off by itself, as far as we know. Switch it off before you leave.".into(),
        Some(seconds) => format!("The printer itself switches its heat off after {} without work. That holds without OneSlicer, too.", time(seconds)),
        None => "OneSlicer can't see whether this printer switches its heat off by itself. Switch it off before you leave.".into(),
    }
}

/// Asked once before a heater goes on without a print.
fn ask_heat(status: &Value) -> String {
    let minutes = status["heat_off"].as_f64().unwrap_or(30.0);
    let ours = if minutes > 0.0 {
        let long = time((minutes * 60.0).ceil() as u64);
        format!("OneSlicer switches it off again when nobody touches anything for {long}, as long as it is connected to the printer.")
    } else {
        "OneSlicer does not switch it off again.".into()
    };
    format!("Heat without a print? {ours} {}", own_off(status))
}

/// A number for people: 215, 0.04, never 215.000.
fn short(value: f64, places: usize) -> String {
    let text = format!("{value:.places$}");
    let text = if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.') } else { &text };
    if text == "-0" { "0".into() } else { text.replace('-', "\u{2212}") }
}

fn can(status: &Value, what: &str) -> bool {
    status["can"].as_array().is_some_and(|l| l.iter().any(|c| c == what))
}

fn has_job(status: &Value) -> bool {
    matches!(status["state"].as_str(), Some("preparing" | "printing" | "pausing" | "paused" | "resuming" | "stopping"))
}

/// Somebody is at work with it: "the plate is empty" has to be said again afterwards. Finding its start leaves the plate as it is.
pub fn in_use(status: &Value) -> bool {
    has_job(status) || status["state"] == "busy" && status["stage"] != "Homing"
}

fn first_big(text: &str) -> String {
    let mut all = text.chars();
    all.next().map(|c| c.to_uppercase().chain(all).collect()).unwrap_or_default()
}

fn moving(status: &Value) -> Option<Group> {
    let axes = &status["axes"];
    if axes.is_null() && !can(status, "move") {
        return None;
    }
    let works = has_job(status) || status["state"] == "busy" || !can(status, "move");
    let homed: Vec<bool> = axes["homed"].as_array().into_iter().flatten().map(|h| h == true).collect();
    let at: Vec<f64> = axes["at"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
    let line = if status["stage"] == "Homing" {
        "Homing".to_owned()
    } else if homed.contains(&false) {
        "Press Home first".into()
    } else if let [x, y, z] = at.as_slice() {
        format!("X {}, Y {}, Z {} mm", short(*x, 1), short(*y, 1), short(*z, 2))
    } else {
        "It doesn't say where it is".into()
    };
    Some(Group { id: "move", title: "Move", line, open: false, off: works.then_some(WORKS), note: None })
}

fn heating(status: &Value) -> Option<Group> {
    if !["nozzle", "bed", "chamber"].iter().any(|h| can(status, h)) {
        return None;
    }
    let target = |h: &Value| h["target"].as_f64().filter(|t| *t > 0.0);
    let nozzles = status["nozzles"].as_array().map_or(&[][..], Vec::as_slice);
    let mut on: Vec<String> = Vec::new();
    for (i, nozzle) in nozzles.iter().enumerate() {
        let name = if nozzles.len() > 1 { format!("nozzle {}", i + 1) } else { "nozzle".into() };
        on.extend(target(nozzle).map(|t| format!("{name} {} °C", short(t, 0))));
    }
    for name in ["bed", "chamber"] {
        on.extend(target(&status[name]).map(|t| format!("{name} {} °C", short(t, 0))));
    }
    let mut line = if on.is_empty() { "Off".to_owned() } else { first_big(&on.join(", ")) };
    // a print needs its heat; without one it is said how long it stays
    let warm = status["warm"].as_u64().filter(|_| !has_job(status) && !on.is_empty());
    if let Some(left) = warm {
        line += &if left > 0 { format!(". Goes off in {} min without a touch", left.div_ceil(60)) } else { ". Goes off as soon as the printer stands still".into() };
    }
    let prints = has_job(status);
    let off = if prints { Some(SLICED) } else { Some(BUSY).filter(|_| status["state"] == "busy") };
    // somebody has heated at its screen, or with another program
    let foreign = !on.is_empty() && warm.is_none() && status["heat_off"].as_f64().is_none_or(|m| m > 0.0);
    let whose = if foreign { "This was not switched on from here, so OneSlicer doesn't switch it off. " } else { "" };
    Some(Group { id: "heat", title: "Heat", line, open: !prints && !on.is_empty(), off, note: (!prints).then(|| format!("{whose}{}", own_off(status))) })
}

/// What is in the nozzle, and the slots that can be fed. Each of them needs a word of the person, every time: it heats, and filament comes out.
fn feeding(status: &Value) -> Option<Group> {
    let called = |s: &Value| {
        let what = [&s["name"], &s["material"]].into_iter().find_map(|w| w.as_str().filter(|w| !w.is_empty()));
        [s["label"].as_str(), what].into_iter().flatten().collect::<Vec<_>>().join(", ")
    };
    let active = status["slots"].as_array().into_iter().flatten().find(|s| s["active"] == true);
    let stage = status["stage"].as_str().filter(|s| s.ends_with("oading filament"));
    // while it works the order is not there, but what is loaded still is
    if !can(status, "load") && !can(status, "dry") && active.is_none() && stage.is_none() {
        return None;
    }
    let line = match (stage, active) {
        (Some(stage), _) => stage.to_owned(),
        (None, Some(slot)) => format!("Loaded: {}", called(slot)),
        (None, None) => "Nothing is loaded".into(),
    };
    let works = has_job(status) || !can(status, "load");
    Some(Group { id: "feed", title: "Load and unload", line, open: false, off: works.then_some("While the printer works no filament is moved."), note: None })
}

/// The units that dry when they are told to, each with what it would do and what is asked before. Its time ends by itself.
fn drying(status: &Value) -> Vec<Value> {
    let units = status["units"].as_array().into_iter().flatten().filter(|_| can(status, "dry"));
    let one = |unit: &Value| {
        let (kind, label) = (unit["kind"].as_str()?, unit["label"].as_str()?);
        let mine = || status["slots"].as_array().into_iter().flatten().filter(|s| s["unit"] == label);
        let hang = mine().filter(|s| s["filled"] != false).map(|s| s["material"].as_str().unwrap_or_default());
        let on = unit["drying"] == true;
        let plan = crate::dry::plan(kind, hang);
        if !on && plan.is_none() {
            return None;
        }
        let line = match (on, unit["dry_left"].as_u64(), &plan) {
            (true, Some(minutes), _) => format!("Dries, {} left", time(minutes * 60)),
            (true, ..) => "Dries".into(),
            (_, _, Some(p)) => format!("{} °C for {} h", p.degrees, p.hours),
            _ => String::new(),
        };
        let ask = plan.filter(|_| !on).map(|p| {
            let why = if p.for_the.is_empty() { "one of the filaments is not known here, so it stays gentle".into() } else { format!("{} doesn't stand more", p.for_the) };
            format!("Dry what hangs in {label}? It warms to {} °C for {} hours and stops by itself: {why}. An AMS needs its own power supply for this.", p.degrees, p.hours)
        });
        let works = has_job(status) || status["state"] == "busy";
        Some(json!({"unit": label, "on": on, "line": line, "ask": ask, "off": (!on && (works || mine().any(|s| s["active"] == true))).then_some("Only while nothing is printed or loaded.")}))
    };
    units.filter_map(one).collect()
}

/// Asked before each of the three.
fn ask_feed(status: &Value) -> Value {
    json!({
        "load": format!("Load this filament? The nozzle gets hot, and some filament may come out of it. Keep your hands away. {}", own_off(status)),
        "unload": format!("Unload the filament? The nozzle gets hot for it. Keep your hands away. {}", own_off(status)),
        "reread": "Read the tag of this spool again? The filament unit moves the spool a little.",
    })
}

fn fans(status: &Value) -> Option<Group> {
    let fans = status["fans"].as_array().filter(|f| !f.is_empty() && can(status, "fans"))?;
    let one = |f: &Value| {
        let turns = match f["percent"].as_u64() {
            None => "not known".to_owned(),
            Some(0) => "off".into(),
            Some(p) => format!("{p} %"),
        };
        format!("{} {turns}", f["name"].as_str().unwrap_or_default())
    };
    let all_off = fans.iter().all(|f| f["percent"] == 0);
    let line = if all_off { "Off".into() } else { first_big(&fans.iter().map(one).collect::<Vec<_>>().join(", ")) };
    Some(Group { id: "fans", title: "Fans", line, open: false, off: None, note: None })
}

fn tuning(status: &Value) -> Option<Group> {
    if !["speed", "flow", "offset", "advance", "limits"].iter().any(|w| can(status, w)) {
        return None;
    }
    let tune = &status["tune"];
    let percent = |v: &Value, name: &str| v.as_u64().filter(|p| *p != 100).map(|p| format!("{name} {p} %"));
    let height = tune["offset"].as_f64().filter(|o| *o != 0.0).map(|o| format!("height {} mm", short(o, 3)));
    let changed: Vec<String> = [percent(&status["speed"], "speed"), percent(&tune["flow"], "flow"), height].into_iter().flatten().collect();
    let line = if changed.is_empty() { "As sliced".into() } else { first_big(&changed.join(", ")) };
    let prints = has_job(status);
    Some(Group { id: "tune", title: "Tune", line, open: prints, off: (!prints).then_some("This is for a print that runs."), note: None })
}

/// The groups of one printer, in their order. `family`: as `printers.list` names it.
pub fn groups(status: &Value, mode: Mode) -> Vec<Group> {
    let mut out = Vec::new();
    // see `hands::BY_HAND`
    if status["by_hand"] == false {
        out.extend(fans(status).filter(|_| mode >= Mode::Intermediate));
        return out;
    }
    if mode >= Mode::Intermediate {
        out.extend(tuning(status).filter(|_| mode == Mode::Pro));
        out.extend([feeding(status), moving(status), heating(status), fans(status)].into_iter().flatten());
    }
    if mode == Mode::Pro && can(status, "line") {
        let line = "Type an order yourself".to_owned();
        out.push(Group { id: "line", title: "Console", line, open: false, off: None, note: None });
    }
    out
}

/// What the page shows: the groups, and one sentence about those that this printer does not have.
pub fn page(status: &Value, mode: Mode, family: &str) -> Value {
    let groups = groups(status, mode);
    let wanted = [("move", "moving"), ("heat", "heating"), ("fans", "fans")];
    let missing: Vec<&str> = wanted.iter().filter(|(id, _)| !groups.iter().any(|g| g.id == *id)).map(|(_, word)| *word).collect();
    // nothing is said about a printer that is not there, and not in a mode that does not show them anyway
    let quiet = mode == Mode::Easy || missing.is_empty() || status["by_hand"] == false || matches!(status["state"].as_str(), None | Some("offline" | "unknown"));
    let sentence = (!quiet).then(|| {
        let list = match missing.as_slice() {
            [all @ .., last] if !all.is_empty() => format!("{} and {last}", all.join(", ")),
            other => other.concat(),
        };
        let whose = match family {
            "prusalink" => "your Prusa only takes this at its own screen.",
            "bambu" => "this only works in Developer Mode.",
            _ => "this printer doesn't take it from here.",
        };
        format!("{}: {whose}", first_big(&list))
    });
    // a heater from here, or any without a print: one button for all of them, in every mode
    let heats = status["nozzles"].as_array().into_iter().flatten().chain([&status["bed"], &status["chamber"]]);
    let cool = can(status, "nozzle") && !has_job(status) && heats.into_iter().any(|h| h["target"].as_f64().is_some_and(|t| t > 0.0));
    let hands = mode >= Mode::Intermediate && status["by_hand"] != false && ["move", "nozzle", "bed", "chamber", "load"].iter().any(|what| can(status, what));
    let no_stop = (hands && !can(status, "emergency")).then_some(NO_STOP);
    json!({"no_stop": no_stop, "in_use": in_use(status), "groups": groups.iter().map(Group::json).collect::<Vec<_>>(), "missing": sentence, "cool": cool, "ask_heat": ask_heat(status), "ask_feed": ask_feed(status), "dry": drying(status)})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(more: Value) -> Value {
        let mut all = json!({
            "state": "idle", "stage": "", "nozzles": [{"now": 24.0, "target": 0.0}], "bed": {"now": 24.0, "target": 0.0}, "chamber": null, "speed": 100,
            "axes": {"at": [215.0, 345.5, 183.0], "homed": [true, true, true], "range": null, "home_heats": true},
            "fans": [{"id": "P0", "name": "part", "percent": 0}, {"id": "P2", "name": "side", "percent": 0}],
            "tune": {"flow": 100, "offset": 0.0, "advance": 0.04, "acceleration": 5000.0, "velocity": 800.0}, "warm": null,
            "can": ["nozzle", "bed", "speed", "move", "fans", "flow", "offset", "line"]
        });
        for (key, value) in more.as_object().unwrap() {
            all[key] = value.clone();
        }
        all
    }

    fn line(status: &Value, id: &str) -> String {
        groups(status, Mode::Pro).iter().find(|g| g.id == id).map_or("-".into(), |g| g.line.clone())
    }

    #[test]
    fn with_the_hands_off() {
        let all = status(json!({"by_hand": false, "can": ["speed", "move", "fans"]}));
        for mode in [Mode::Easy, Mode::Intermediate, Mode::Pro] {
            let page = page(&all, mode, "creality");
            let ids: Vec<&Value> = page["groups"].as_array().unwrap().iter().map(|g| &g["id"]).collect();
            assert!(ids.iter().all(|id| **id == "fans") && ids.len() == usize::from(mode != Mode::Easy), "{ids:?}");
            assert!(page["missing"].is_null() && page["no_stop"].is_null() && page["cool"] == false, "{page}");
        }
    }

    /// A printer that can't be stopped from here says so as long as nobody needs it.
    #[test]
    fn whoever_cannot_be_stopped_says_it() {
        let with = |can: Value| page(&status(json!({"can": can})), Mode::Intermediate, "creality")["no_stop"].clone();
        assert_eq!(with(json!(["nozzle", "move"])), NO_STOP);
        assert!(with(json!(["nozzle", "move", "emergency"])).is_null() && with(json!([])).is_null());
        assert!(page(&status(json!({})), Mode::Easy, "creality")["no_stop"].is_null(), "nothing is done by hand there");
    }

    #[test]
    fn who_leaves_something_on_the_plate() {
        let used = |state: &str, stage: &str| in_use(&json!({"state": state, "stage": stage}));
        assert!(used("printing", "") && used("paused", "") && used("busy", "Printing from its card") && used("busy", ""));
        assert!(!used("busy", "Homing") && !used("idle", "") && !used("finished", ""));
    }

    #[test]
    fn whose_heat_it_is() {
        let note = |more: Value| groups(&status(more), Mode::Intermediate).iter().find(|g| g.id == "heat").unwrap().clone();
        let hot = json!([{"now": 190.0, "target": 200.0}]);
        let foreign = note(json!({"nozzles": hot, "warm": null, "heat_off": 30}));
        assert!(foreign.note.unwrap().starts_with("This was not switched on from here"));
        for more in [json!({"nozzles": hot, "warm": 900, "heat_off": 30}), json!({"nozzles": hot, "warm": null, "heat_off": 0}), json!({"heat_off": 30})] {
            assert!(!note(more).note.unwrap().contains("not switched on from here"));
        }
        let late = note(json!({"nozzles": hot, "warm": 0, "heat_off": 30, "state": "busy"}));
        assert_eq!((late.line.as_str(), late.off), ("Nozzle 200 °C. Goes off as soon as the printer stands still", Some(BUSY)));
    }

    #[test]
    fn what_each_mode_shows() {
        let ids = |mode: Mode| groups(&status(json!({})), mode).iter().map(|g| g.id).collect::<Vec<_>>();
        assert!(ids(Mode::Easy).is_empty());
        assert_eq!(ids(Mode::Intermediate), ["move", "heat", "fans"]);
        assert_eq!(ids(Mode::Pro), ["tune", "move", "heat", "fans", "line"]);
        assert_eq!((Mode::from_name("easy"), Mode::from_name("pro"), Mode::from_name("?")), (Mode::Easy, Mode::Pro, Mode::Intermediate));
    }

    #[test]
    fn each_group_in_words() {
        let calm = status(json!({}));
        assert_eq!(line(&calm, "move"), "X 215, Y 345.5, Z 183 mm");
        assert_eq!((line(&calm, "heat"), line(&calm, "fans"), line(&calm, "tune")), ("Off".into(), "Off".into(), "As sliced".into()));
        assert_eq!(line(&status(json!({"stage": "Homing", "state": "busy"})), "move"), "Homing");
        assert_eq!(line(&status(json!({"axes": {"at": [1.0, 2.0, 3.0], "homed": [true, true, false]}})), "move"), "Press Home first");
        assert_eq!(line(&status(json!({"axes": {"at": null, "homed": null}})), "move"), "It doesn't say where it is");
        let warm = status(json!({"nozzles": [{"now": 219.9, "target": 220.0}], "bed": {"now": 60.0, "target": 60.0}, "warm": 1441}));
        assert_eq!(line(&warm, "heat"), "Nozzle 220 °C, bed 60 °C. Goes off in 25 min without a touch");
        // somebody else's heat is only named
        assert_eq!(line(&status(json!({"nozzles": [{"target": 200.0}, {"target": 0.0}]})), "heat"), "Nozzle 1 200 °C");
        let blown = json!([{"id": "P0", "name": "part", "percent": 40}, {"id": "P2", "name": "side", "percent": 0}, {"id": "x", "name": "nevermore", "percent": null}]);
        assert_eq!(line(&status(json!({"fans": blown})), "fans"), "Part 40 %, side off, nevermore not known");
        let tuned = status(json!({"state": "printing", "speed": 90, "tune": {"flow": 100, "offset": -0.04}}));
        assert_eq!(line(&tuned, "tune"), "Speed 90 %, height \u{2212}0.04 mm");
    }

    #[test]
    fn what_fits_the_moment_is_open() {
        let of = |status: &Value, id: &str| groups(status, Mode::Pro).into_iter().find(|g| g.id == id).unwrap();
        let prints = status(json!({"state": "printing", "nozzles": [{"target": 220.0}], "warm": null}));
        assert!(of(&prints, "tune").open && !of(&prints, "heat").open);
        assert_eq!((of(&prints, "move").off, of(&prints, "tune").off), (Some(WORKS), None));
        assert!(!line(&prints, "heat").contains("Goes off"), "the print ends its heat itself");
        let calm = status(json!({}));
        assert!(!of(&calm, "tune").open && of(&calm, "tune").off.is_some() && of(&calm, "move").off.is_none());
        assert!(of(&status(json!({"bed": {"target": 60.0}})), "heat").open);
    }

    #[test]
    fn one_sentence_for_what_is_missing() {
        let bare = |can: Value| status(json!({"can": can, "axes": null, "fans": []}));
        let said = |status: &Value, mode: Mode, family: &str| page(status, mode, family)["missing"].as_str().map(str::to_owned);
        assert_eq!(
            said(&bare(json!(["start"])), Mode::Pro, "prusalink").unwrap(),
            "Moving, heating and fans: your Prusa only takes this at its own screen."
        );
        assert_eq!(
            said(&bare(json!(["nozzle"])), Mode::Intermediate, "octoprint").unwrap(),
            "Moving and fans: this printer doesn't take it from here."
        );
        assert_eq!(said(&bare(json!([])), Mode::Easy, "prusalink"), None);
        assert_eq!(said(&status(json!({})), Mode::Pro, "creality"), None);
        assert_eq!(said(&status(json!({"state": "offline", "can": []})), Mode::Pro, "moonraker"), None);
        assert_eq!(said(&json!({}), Mode::Pro, "moonraker"), None);
    }

    #[test]
    fn heat_off_in_every_mode() {
        let warm = json!({"bed": {"target": 60.0}});
        assert_eq!(page(&status(warm.clone()), Mode::Easy, "creality")["cool"], true);
        assert_eq!(page(&status(json!({})), Mode::Easy, "creality")["cool"], false);
        let mut prints = warm;
        prints["state"] = json!("paused");
        assert_eq!(page(&status(prints), Mode::Pro, "creality")["cool"], false, "not under a print");
    }

    #[test]
    fn what_is_loaded() {
        let slots = |active: usize| {
            let one = |i: usize, name: &str| json!({"id": format!("1-{i}"), "label": format!("1{}", ['A', 'B'][i]), "name": name, "material": "PLA", "active": i == active});
            json!([one(0, "Panchroma PLA Matte"), one(1, "")])
        };
        let of = |more: Value| groups(&status(more), Mode::Intermediate).into_iter().find(|g| g.id == "feed");
        assert_eq!(of(json!({})), None, "a printer without slots");
        let can = json!(["load", "reread", "slots", "nozzle"]);
        let line = |more: Value| of(more).unwrap().line;
        assert_eq!(line(json!({"slots": slots(0), "can": can})), "Loaded: 1A, Panchroma PLA Matte");
        assert_eq!(line(json!({"slots": slots(1), "can": can})), "Loaded: 1B, PLA");
        assert_eq!(line(json!({"slots": slots(9), "can": can})), "Nothing is loaded");
        let feeds = of(json!({"slots": slots(9), "state": "busy", "stage": "Unloading filament", "can": ["slots"]})).unwrap();
        assert_eq!((feeds.line.as_str(), feeds.off.is_some()), ("Unloading filament", true));
        assert!(of(json!({"slots": slots(0), "state": "paused", "can": can})).unwrap().off.is_some(), "not in the middle of a print");
        assert!(groups(&status(json!({"slots": slots(0), "can": can})), Mode::Easy).is_empty());
        let asked = page(&status(json!({"own_off": 0})), Mode::Pro, "")["ask_feed"].clone();
        assert!(asked["load"].as_str().unwrap().contains("does not switch its heat off by itself") && asked["reread"].is_string());
    }

    #[test]
    fn what_dries() {
        let units = |on: bool| json!([{"kind": "ams_2_pro", "label": "AMS 2 Pro A", "drying": on, "dry_left": if on { json!(125) } else { Value::Null }}, {"kind": "ams", "label": "AMS B", "drying": false}]);
        let slots = |active: bool| json!([{"unit": "AMS 2 Pro A", "material": "PETG", "filled": true, "active": active}, {"unit": "AMS 2 Pro A", "material": "ABS", "filled": true}, {"unit": "AMS B", "material": "PLA"}]);
        let of = |more: Value| page(&status(more), Mode::Pro, "bambu")["dry"].clone();
        assert_eq!(of(json!({"units": units(false), "slots": slots(false)})), json!([]), "the order is not there");
        let can = json!(["dry", "load"]);
        let calm = of(json!({"units": units(false), "slots": slots(false), "can": can}));
        assert_eq!((calm.as_array().unwrap().len(), &calm[0]["line"], &calm[0]["off"]), (1, &json!("65 °C for 12 h"), &Value::Null));
        assert!(calm[0]["ask"].as_str().unwrap().contains("PETG doesn't stand more"), "{calm}");
        let dries = of(json!({"units": units(true), "slots": slots(false), "can": can, "state": "printing"}));
        assert_eq!((&dries[0]["line"], &dries[0]["on"], &dries[0]["off"], &dries[0]["ask"]), (&json!("Dries, 2 h 5 min left"), &json!(true), &Value::Null, &Value::Null));
        assert!(of(json!({"units": units(false), "slots": slots(true), "can": can}))[0]["off"].is_string(), "the way out is not free");
    }

    #[test]
    fn heat_before_and_while_it_prints() {
        let heat = |more: Value| groups(&status(more), Mode::Intermediate).into_iter().find(|g| g.id == "heat").unwrap();
        let prints = heat(json!({"state": "printing", "nozzles": [{"target": 220.0}], "own_off": 600}));
        assert_eq!((prints.off, prints.note, prints.line.as_str()), (Some(SLICED), None, "Nozzle 220 °C"));
        let calm = heat(json!({"own_off": 600}));
        assert_eq!(calm.off, None);
        assert_eq!(calm.note.unwrap(), "The printer itself switches its heat off after 10 min without work. That holds without OneSlicer, too.");
        let ask = |more: Value| page(&status(more), Mode::Easy, "moonraker")["ask_heat"].as_str().unwrap().to_owned();
        assert_eq!(
            ask(json!({"heat_off": 45.0, "own_off": 0})),
            "Heat without a print? OneSlicer switches it off again when nobody touches anything for 45 min, as long as it is connected to the printer. \
             This printer does not switch its heat off by itself, as far as we know. Switch it off before you leave."
        );
        let never = ask(json!({"heat_off": 0.0}));
        assert!(never.contains("does not switch it off again") && never.contains("can't see whether"));
        let times = [45, 89, 90, 600, 3541, 3600, 5400, 7199, 7200, 7201, 86_400].map(time);
        assert_eq!(times, ["45 s", "89 s", "2 min", "10 min", "1 h", "1 h", "1 h 30 min", "2 h", "2 h", "2 h 1 min", "24 h"]);
    }

    #[test]
    fn odd_states_are_answered() {
        for odd in [
            json!(null),
            json!([]),
            json!({"can": 5}),
            json!({"can": ["move", "fans", "nozzle"], "axes": 3, "fans": [1, {}], "nozzles": {}}),
        ] {
            page(&odd, Mode::Pro, "");
        }
        assert_eq!([short(0.0, 2), short(-0.0, 2), short(12.5, 1), short(-0.02, 3)], ["0", "0", "12.5", "\u{2212}0.02"]);
    }
}
