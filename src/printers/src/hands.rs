//! What a person does to a printer by hand: move the head, blow, tune a running print, type a line. Here are the rules for it, the same for every
//! printer; the families only know the orders.
//!
//! **What must stay true:** nothing is moved while the printer works. The plate and the nozzle only come closer when the printer has found its
//! height, and never beyond it. What a typed line would do is said before it is sent.

use crate::error::{Error, Kind, Result};
use crate::model::{Action, Can, Family, State};
use serde_json::{Value, json};

/// **The one switch:** `false` takes moving, heating, feeding, tuning the height and typing out of "Device", in the app and on the web page. What is
/// left: state, camera, light, fans, speed and flow of a print, files to look at, the contents of slots, and "Move by hand" as it was in 0.16.
pub const BY_HAND: bool = true;

/// Is this control there? `all`: [`BY_HAND`]. Klipper and boards on the cable could be moved before there was "Device", and still can.
pub fn there(can: Can, family: Family, all: bool) -> bool {
    use Can::*;
    match can {
        _ if all => true,
        Nozzle | Bed | Chamber | Load | Reread | Dry | Line | Offset | Flow | Advance | Limits | Emergency => false,
        Move => matches!(family, Family::Moonraker | Family::Usb),
        _ => true,
    }
}

/// Where the head is. Everything in millimeters; less of Z means that nozzle and plate come closer, whichever of them moves.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Axes {
    /// `None`: it does not say, or what it says means nothing right now.
    pub at: Option<[f64; 3]>,
    /// Which axes have found their start. `None`: it does not say.
    pub homed: Option<[bool; 3]>,
    /// How far each one goes.
    pub range: Option<[(f64, f64); 3]>,
    /// Finding the height may warm the nozzle.
    pub home_heats: bool,
    /// It does not say where it is, but stops at its own ends: our order switches that on.
    pub guarded: bool,
}

impl Axes {
    pub fn json(&self) -> Value {
        let round = |v: f64| (v * 100.0).round() / 100.0;
        json!({
            "at": self.at.map(|at| at.map(round)),
            "homed": self.homed,
            "range": self.range.map(|r| r.map(|(low, high)| [round(low), round(high)])),
            "home_heats": self.home_heats,
        })
    }
}

/// A fan that can be set.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fan {
    /// For the order.
    pub id: String,
    /// `part`, `side`, `case`, or what its owner calls it.
    pub name: String,
    pub percent: Option<u8>,
}

/// What can be changed while it prints. `None`: this printer does not say it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tune {
    /// Percent.
    pub flow: Option<u16>,
    /// Millimeters; less brings the nozzle closer to the plate.
    pub offset: Option<f64>,
    pub advance: Option<f64>,
    /// mm/s² and mm/s
    pub acceleration: Option<f64>,
    pub velocity: Option<f64>,
}

impl Tune {
    pub fn json(&self) -> Value {
        json!({"flow": self.flow, "offset": self.offset, "advance": self.advance, "acceleration": self.acceleration, "velocity": self.velocity})
    }
}

/// The most of one step. Nobody can see what is in the way from far away.
pub const STEP: f64 = 50.0;
/// The most the height is changed at once while something is printed.
pub const NUDGE: f64 = 0.1;
/// And the most of all nudges together: away from the plate, and closer to it. A first layer is 0.2 mm high.
pub const OFFSET: f64 = 2.0;
pub const CLOSER: f64 = 0.5;
/// What a heater may be told when the printer doesn't say its own limit: nozzle, bed, chamber.
pub const HOT: [f64; 3] = [400.0, 150.0, 100.0];

pub fn busy() -> Error {
    Error::new(Kind::Busy).say("While the printer works nothing is moved by hand.").hint("Pause or wait until the print is done.")
}

/// Whoever wants another temperature for a print that runs slices it with one.
pub fn sliced_heat() -> Error {
    Error::new(Kind::Busy).say("While something is printed the heat stays as it was sliced.").hint("Speed, fans and flow can be changed.")
}

/// While something is printed only those lines go out that cannot disturb it, and those that pause or end it.
pub fn beside_a_print(text: &str, state: State) -> Result<()> {
    if !state.has_job() || text.lines().all(beside) {
        return Ok(());
    }
    Err(Error::new(Kind::Busy).say("This line could disturb the print that runs.").hint("Wait until it is done."))
}

fn home_first() -> Error {
    Error::new(Kind::Refused).say("The printer doesn't know where this axis is.").hint("Press Home first.")
}

/// Moves, heats or feeds: whoever orders that looks at the printer now, and a while later it would come as a surprise.
pub fn startles(action: &Action) -> bool {
    match action {
        Action::Nozzle { degrees, .. } | Action::Bed { degrees } | Action::Chamber { degrees } => *degrees > 0.0,
        Action::Move { .. } | Action::Home { .. } | Action::Offset { .. } | Action::Load { .. } | Action::Unload | Action::Reread { .. } | Action::Line { .. } => true,
        Action::Dry { on, .. } => *on,
        _ => false,
    }
}

/// Goes out only when nothing else uses the printer. What is tuned belongs to a print, and a line that only asks disturbs nobody.
pub fn needs_it_alone(action: &Action) -> bool {
    match action {
        Action::Line { text } => !effects(text).is_empty(),
        Action::Offset { .. } => false,
        Action::Nozzle { .. } | Action::Bed { .. } | Action::Chamber { .. } => true,
        other => startles(other),
    }
}

/// No hotter than the heater stands, as far as anybody knows.
pub fn hot(degrees: f64, max: Option<f64>, usual: f64) -> Result<()> {
    if !degrees.is_finite() || degrees < 0.0 {
        return Err(Error::new(Kind::Argument).detail("how hot?"));
    }
    if degrees > max.filter(|m| *m > 0.0).unwrap_or(usual) {
        return Err(Error::new(Kind::Argument).say("That is hotter than this printer may get.").hint("Choose a lower temperature."));
    }
    Ok(())
}

/// A heater may be switched off when nothing is printed or moved: what moves now may be somebody's print.
pub fn may_cool(state: State) -> Result<()> {
    if state.has_job() && state != State::Attention {
        return Err(sliced_heat());
    }
    if state == State::Attention { Ok(()) } else { free(state) }
}

/// Could this line heat something?
pub fn may_heat(text: &str) -> bool {
    effects(text).iter().any(|e| matches!(e, Effect::Heats | Effect::Unknown))
}

/// Is this line an emergency stop? It must not wait behind the others then.
pub fn is_emergency(text: &str) -> bool {
    text.lines().filter_map(parts).any(|(_, word, number)| (word.starts_with('M') && number == Some(1120)) || word == "EMERGENCY_STOP")
}

/// Nothing is done with its hands while it works, or while nobody knows what it does.
pub fn free(state: State) -> Result<()> {
    let free = !state.has_job() && !matches!(state, State::Busy | State::Unknown | State::Offline | State::Attention);
    if free {
        return Ok(());
    }
    Err(match state {
        State::Busy => Error::new(Kind::Busy)
            .say("The printer is busy with something right now.")
            .hint("Wait until it stands still. It may be a print from its card or from another program."),
        State::Unknown | State::Offline => Error::new(Kind::Busy).say("The printer doesn't say what it is doing right now.").hint("Nothing is done by hand until it does."),
        _ => busy(),
    })
}

/// How far `axis` may go of the `mm` that are wished: less at its end. `own`: how much room the slicer knows of, if it does; the smaller one counts.
pub fn step(axes: &Axes, state: State, axis: char, mm: f64, own: Option<[(f64, f64); 3]>) -> Result<f64> {
    free(state)?;
    if !mm.is_finite() || mm == 0.0 || mm.abs() > STEP {
        return Err(Error::new(Kind::Argument).detail("how far?"));
    }
    let i = "XYZ".find(axis).ok_or_else(|| Error::new(Kind::Argument).detail("which axis?"))?;
    let closer = i == 2 && mm < 0.0;
    let away = i == 2 && mm > 0.0;
    match axes.homed.map(|h| h[i]) {
        // nozzle and plate may always go apart: after a print that went wrong that comes first
        Some(false) if away => return Ok(mm),
        Some(false) => return Err(home_first()),
        // it does not say, and a nozzle in the plate is the worst that can happen here
        None if closer => return Err(home_first()),
        _ => {}
    }
    let Some(at) = axes.at.map(|at| at[i]) else {
        let sure = axes.guarded && axes.homed.is_some_and(|h| h[i]);
        return if closer && !sure { Err(home_first()) } else { Ok(mm) };
    };
    let mut ends: Vec<(f64, f64)> = [axes.range, own].into_iter().flatten().map(|r| r[i]).filter(|(low, high)| low < high).collect();
    if i == 2 {
        ends.push((0.0, f64::INFINITY));
    }
    // only the end it goes to counts: from beyond the other one it comes back by as much as was wished
    let to = if mm < 0.0 { ends.iter().map(|e| e.0).fold(at + mm, f64::max) } else { ends.iter().map(|e| e.1).fold(at + mm, f64::min) };
    let room = to - at;
    // beyond an end already: then only the way back is open
    if room * mm <= 0.0 || room.abs() < 0.005 {
        return Err(Error::new(Kind::Refused).say("There is no more room in this direction.").hint(""));
    }
    Ok(room)
}

/// The new height of the nozzle while something is printed: a small step, and never far from where it began.
pub fn nudge(now: f64, mm: f64) -> Result<f64> {
    if !mm.is_finite() || mm == 0.0 || mm.abs() > NUDGE + 1e-9 {
        return Err(Error::new(Kind::Argument).detail("a small step"));
    }
    let new = ((now + mm) * 1000.0).round() / 1000.0;
    // back from too close is always allowed
    if new > OFFSET && mm > 0.0 || new < -CLOSER && mm < 0.0 {
        return Err(Error::new(Kind::Refused)
            .say("That is further than this should go.")
            .hint("Level the plate again, or check what is on it."));
    }
    Ok(new)
}

/// What a line that somebody types would do, as far as it can be told by its words.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Effect {
    /// it stops everything; the printer has to be restarted
    Stops,
    Heats,
    Moves,
    /// it counts its position or its millimeters in another way from then on
    Shifts,
    /// it stays after a restart
    Saves,
    /// it starts, goes on with or ends a print
    Prints,
    /// a macro, or a word nobody knows here
    Unknown,
}

impl Effect {
    pub fn words(self) -> &'static str {
        match self {
            Effect::Stops => "This stops everything at once. The printer has to be restarted afterwards.",
            Effect::Heats => "This heats.",
            Effect::Moves => "This moves the printer. Is the plate empty and nothing in the way?",
            Effect::Shifts => "This changes how the printer counts where it is. The next move can then end in the plate.",
            Effect::Saves => "This changes a setting for good.",
            Effect::Prints => "This starts, goes on with or ends a print.",
            Effect::Unknown => "OneSlicer doesn't know what this does.",
        }
    }
}

/// The effects of typed lines, each one once. Nothing: they only ask something.
pub fn effects(text: &str) -> Vec<Effect> {
    let mut out: Vec<Effect> = text.lines().filter_map(effect).collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// The line without what does not count, its first word, and ten times the number in that.
fn parts(line: &str) -> Option<(String, String, Option<i64>)> {
    let line = line.split(';').next().unwrap_or_default().trim().to_uppercase();
    // "N10 G1 X5" and "G1X5" are the same as "G1 X5"
    let line = line
        .strip_prefix('N')
        .and_then(|rest| rest.split_once(' '))
        .filter(|(n, _)| n.bytes().all(|b| b.is_ascii_digit()))
        .map_or(line.as_str(), |(_, l)| l.trim())
        .to_owned();
    let word = line.split_whitespace().next()?.to_owned();
    let digits = word.get(1..).unwrap_or_default();
    let end = digits.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(digits.len());
    let number = digits[..end].parse::<f64>().ok().map(|n| (n * 10.0).round() as i64);
    Some((line, word, number))
}

/// What a running print stands: questions, fans, lights, the values one tunes, a word on the screen; and pausing, going on and ending it. Nothing
/// that only looks harmless, such as a heater switched off, the motors let go, or another way to count.
fn beside(line: &str) -> bool {
    let Some((_, word, number)) = parts(line) else { return true };
    match (word.chars().next(), number) {
        (Some('M'), Some(n)) => matches!(
            n / 10,
            20 | 24 | 25 | 27 | 31 | 73 | 105 | 106 | 107 | 112 | 114 | 115 | 117..=119 | 122 | 150 | 155 | 201 | 203..=205 | 220 | 221 | 300 | 355 | 503 | 524 | 600..=603 | 900
        ),
        (Some('G' | 'T'), Some(_)) => false,
        _ => matches!(
            word.as_str(),
            "STATUS"
                | "HELP"
                | "GET_POSITION"
                | "SET_LED"
                | "SET_FAN_SPEED"
                | "RESPOND"
                | "SET_VELOCITY_LIMIT"
                | "SET_PRESSURE_ADVANCE"
                | "PAUSE"
                | "RESUME"
                | "CANCEL_PRINT"
                | "EMERGENCY_STOP"
                | "RESTART"
                | "FIRMWARE_RESTART"
        ),
    }
}

fn effect(line: &str) -> Option<Effect> {
    let (line, word, number) = parts(line)?;
    let word = word.as_str();
    // Only a clear zero switches a heater off. Everything else may heat: another letter, a number in quotes, a word that stands for one
    let hot = || {
        let clear = |value: &str| value.trim_matches(['"', '\'']).parse::<f64>().is_ok_and(|v| v <= 0.0);
        if !word.starts_with('M') {
            // KEY=VALUE, and the name of the heater is no number
            let values = line.split_whitespace().skip(1).filter(|w| !w.starts_with("HEATER=") && !w.starts_with("SENSOR="));
            return values.map(|w| w.split_once('=').map_or(w, |(_, v)| v)).any(|v| !clear(v));
        }
        // a letter and its number, with spaces or without: "T1S200". T only says which one is meant; I is a number of a list
        let rest: String = line.trim_start_matches('M').trim_start_matches(|c: char| c.is_ascii_digit() || c == '.').split_whitespace().collect();
        let mut starts: Vec<usize> = rest.char_indices().filter(|(_, c)| c.is_ascii_alphabetic()).map(|(i, _)| i).collect();
        let odd = !rest.is_empty() && starts.first() != Some(&0);
        starts.push(rest.len());
        odd || starts.windows(2).map(|w| (&rest[w[0]..=w[0]], &rest[w[0] + 1..w[1]])).any(|(letter, value)| match letter {
            "T" => value.parse::<u32>().is_err(),
            "I" => true,
            _ => !clear(value),
        })
    };
    Some(match (word.chars().next()?, number) {
        ('G', Some(n)) => match n / 10 {
            0..=3 | 5 | 10..=12 | 27..=35 | 38 | 76 | 80 | 425 => Effect::Moves,
            20 | 21 | 90..=92 | 52..=59 => Effect::Shifts,
            _ if matches!(n / 10, 4 | 17..=19) => return None,
            _ => Effect::Unknown,
        },
        ('M', Some(n)) => match n / 10 {
            112 | 410 | 999 => Effect::Stops,
            104 | 109 | 140 | 141 | 190 | 191 => return hot().then_some(Effect::Heats),
            303 => Effect::Heats,
            500 | 502 | 504 => Effect::Saves,
            23 | 24 | 25 | 26 | 30 | 32 | 524 | 600 | 601 | 602 | 603 | 0 | 1 => Effect::Prints,
            48 | 125 | 401 | 402 | 701 | 702 => Effect::Moves,
            82 | 83 | 206 | 428 => Effect::Shifts,
            // questions, fans, lights, percent and the like
            20
            | 27
            | 31
            | 73
            | 105..=108
            | 110
            | 111
            | 113..=119
            | 122
            | 150
            | 155
            | 201..=205
            | 220
            | 221
            | 300
            | 355
            | 400
            | 420
            | 503
            | 900
            | 992..=993 => return None,
            _ => Effect::Unknown,
        },
        ('T', Some(_)) => Effect::Moves,
        _ => match word {
            "EMERGENCY_STOP" | "RESTART" | "FIRMWARE_RESTART" => Effect::Stops,
            "SET_HEATER_TEMPERATURE" | "TEMPERATURE_WAIT" | "PID_CALIBRATE" | "MPC_CALIBRATE" => {
                return (word.ends_with("CALIBRATE") || hot()).then_some(Effect::Heats);
            }
            "SAVE_CONFIG" | "SAVE_VARIABLE" | "BED_MESH_PROFILE" | "Z_OFFSET_APPLY_PROBE" | "Z_OFFSET_APPLY_ENDSTOP" => Effect::Saves,
            "SDCARD_PRINT_FILE" | "SDCARD_RESET_FILE" | "PAUSE" | "RESUME" | "CANCEL_PRINT" | "CLEAR_PAUSE" => Effect::Prints,
            "STATUS"
            | "HELP"
            | "GET_POSITION"
            | "QUERY_ENDSTOPS"
            | "QUERY_PROBE"
            | "QUERY_ADC"
            | "BED_MESH_OUTPUT"
            | "SET_FAN_SPEED"
            | "SET_LED"
            | "SET_PRESSURE_ADVANCE"
            | "SET_VELOCITY_LIMIT"
            | "EXCLUDE_OBJECT" => return None,
            "SET_GCODE_OFFSET" | "SET_KINEMATIC_POSITION" | "RESTORE_GCODE_STATE" => Effect::Shifts,
            "PROBE"
            | "PROBE_ACCURACY"
            | "PROBE_CALIBRATE"
            | "BED_MESH_CALIBRATE"
            | "QUAD_GANTRY_LEVEL"
            | "Z_TILT_ADJUST"
            | "SCREWS_TILT_CALCULATE"
            | "SHAPER_CALIBRATE"
            | "TEST_RESONANCES"
            | "FORCE_MOVE"
            | "MANUAL_STEPPER"
            | "TESTZ" => Effect::Moves,
            _ => Effect::Unknown,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn axes() -> Axes {
        Axes {
            at: Some([100.0, 340.0, 5.0]),
            homed: Some([true; 3]),
            range: Some([(0.0, 350.0), (-4.0, 350.0), (-2.0, 340.0)]),
            home_heats: false,
            guarded: false,
        }
    }

    #[test]
    fn as_far_as_there_is_room() {
        let go = |axis: char, mm: f64| step(&axes(), State::Idle, axis, mm, None);
        assert_eq!(go('X', 10.0).unwrap(), 10.0);
        assert_eq!(go('Y', 10.0).unwrap(), 10.0);
        assert_eq!(go('Y', 50.0).unwrap(), 10.0);
        // the plate comes up to the nozzle and no further, although the axis could go below
        assert_eq!(go('Z', -10.0).unwrap(), -5.0);
        let at = |at: [f64; 3]| Axes { at: Some(at), ..axes() };
        assert_eq!(step(&at([0.0, 0.0, 0.0]), State::Idle, 'Z', -0.1, None).unwrap_err().text, "There is no more room in this direction.");
        // beyond the end: only back
        assert!(step(&at([360.0, 0.0, 0.0]), State::Idle, 'X', 1.0, None).is_err());
        assert_eq!(step(&at([360.0, 0.0, 0.0]), State::Idle, 'X', -50.0, None).unwrap(), -50.0);
        assert_eq!(step(&at([-20.0, 0.0, 0.0]), State::Idle, 'X', 1.0, None).unwrap(), 1.0, "by no more than was wished");
        // the slicer knows a smaller plate
        assert_eq!(step(&axes(), State::Idle, 'X', 50.0, Some([(0.0, 120.0), (0.0, 350.0), (0.0, 300.0)])).unwrap(), 20.0);
        for bad in [0.0, 51.0, f64::NAN, f64::INFINITY] {
            assert_eq!(go('X', bad).unwrap_err().kind, Kind::Argument);
        }
        assert_eq!(go('E', 1.0).unwrap_err().kind, Kind::Argument);
    }

    #[test]
    fn closer_only_when_it_knows_its_height() {
        let unknown = [
            Axes { homed: None, ..axes() },
            Axes { homed: Some([true, true, false]), ..axes() },
            Axes { at: None, ..axes() },
            Axes::default(),
        ];
        for axes in unknown {
            let down = step(&axes, State::Idle, 'Z', -1.0, None).unwrap_err();
            assert!(down.kind == Kind::Refused && down.hint == "Press Home first.", "{axes:?}");
        }
        // one that stops by itself may come closer without numbers, but only when it has found its height
        let guarded = |homed: Option<[bool; 3]>| Axes { homed, guarded: true, ..Axes::default() };
        assert_eq!(step(&guarded(Some([true; 3])), State::Idle, 'Z', -1.0, None).unwrap(), -1.0);
        assert!(step(&guarded(None), State::Idle, 'Z', -1.0, None).is_err());
        assert!(step(&guarded(Some([true, true, false])), State::Idle, 'Z', -1.0, None).is_err());
        // and apart they may always go
        assert_eq!(step(&Axes { homed: Some([false; 3]), ..axes() }, State::Idle, 'Z', 50.0, None).unwrap(), 50.0);
        // away from each other is fine for a printer that says nothing
        assert_eq!(step(&Axes::default(), State::Idle, 'Z', 5.0, None).unwrap(), 5.0);
        assert_eq!(step(&Axes::default(), State::Idle, 'X', 5.0, None).unwrap(), 5.0);
    }

    #[test]
    fn nothing_moves_while_it_works() {
        for (state, fine) in [
            (State::Idle, true),
            (State::Finished, true),
            (State::Stopped, true),
            (State::Failed, true),
            (State::Printing, false),
            (State::Paused, false),
            (State::Busy, false),
            (State::Attention, false),
            (State::Unknown, false),
            (State::Offline, false),
        ] {
            assert_eq!(step(&axes(), state, 'X', 1.0, None).is_ok(), fine, "{state:?}");
        }
    }

    #[test]
    fn small_steps_of_the_height() {
        assert_eq!(nudge(0.0, -0.02).unwrap(), -0.02);
        assert_eq!(nudge(0.1, 0.02).unwrap(), 0.12);
        assert!(nudge(0.0, 0.5).is_err() && nudge(0.0, f64::NAN).is_err() && nudge(0.0, 0.0).is_err());
        // closer ends soon, further later, and back is always open
        assert_eq!(nudge(-0.45, -0.1).unwrap_err().kind, Kind::Refused);
        assert_eq!(nudge(1.95, 0.1).unwrap_err().kind, Kind::Refused);
        assert_eq!((nudge(-0.4, -0.1).unwrap(), nudge(-1.9, 0.1).unwrap(), nudge(2.5, -0.1).unwrap()), (-0.5, -1.8, 2.4));
    }

    #[test]
    fn what_a_line_does() {
        for (text, want) in [
            ("G28", vec![Effect::Moves]),
            ("g1x5 f300", vec![Effect::Moves]),
            ("N10 G1 X5", vec![Effect::Moves]),
            ("T1", vec![Effect::Moves]),
            ("M104 S200", vec![Effect::Heats]),
            ("M104 S0", vec![]),
            ("M140 S0 ; off", vec![]),
            ("M109 R210", vec![Effect::Heats]),
            ("SET_HEATER_TEMPERATURE HEATER=extruder TARGET=200", vec![Effect::Heats]),
            ("SET_HEATER_TEMPERATURE HEATER=extruder TARGET=0", vec![]),
            ("M112", vec![Effect::Stops]),
            ("firmware_restart", vec![Effect::Stops]),
            ("SAVE_CONFIG", vec![Effect::Saves]),
            ("M500", vec![Effect::Saves]),
            ("M24", vec![Effect::Prints]),
            ("CANCEL_PRINT", vec![Effect::Prints]),
            ("M104", vec![]),
            ("M104 S0 T1", vec![]),
            ("M104 T1 S210", vec![Effect::Heats]),
            ("M104S200", vec![Effect::Heats]),
            // without spaces, as both Marlin and Klipper read it (kernel)
            ("M104 T1S200", vec![Effect::Heats]),
            ("M104T0S200", vec![Effect::Heats]),
            ("M109 T0S215", vec![Effect::Heats]),
            ("M140 T0S60", vec![Effect::Heats]),
            ("M104T1S0", vec![]),
            ("M104 T{tool} S0", vec![Effect::Heats]),
            ("M104 \"200\"", vec![Effect::Heats]),
            ("M104 I1", vec![Effect::Heats]),
            ("M140 S{bed}", vec![Effect::Heats]),
            ("M190 S0", vec![]),
            ("SET_HEATER_TEMPERATURE HEATER=extruder TARGET=\"250\"", vec![Effect::Heats]),
            ("SET_HEATER_TEMPERATURE HEATER=\"heater_bed\" TARGET=\"0\"", vec![]),
            ("SET_HEATER_TEMPERATURE HEATER=heater_bed", vec![]),
            ("SET_GCODE_OFFSET Z=-2 MOVE=1", vec![Effect::Shifts]),
            ("G92 Z50", vec![Effect::Shifts]),
            ("G20", vec![Effect::Shifts]),
            ("M83\nG91", vec![Effect::Shifts]),
            ("SET_PIN PIN=heater VALUE=1", vec![Effect::Unknown]),
            ("M105\nM114\nM220 S90", vec![]),
            ("M106 S128", vec![]),
            ("CLEAN_NOZZLE", vec![Effect::Unknown]),
            ("M8200 L I0", vec![Effect::Unknown]),
            ("G29\nM104 S200\nG28", vec![Effect::Heats, Effect::Moves]),
            ("", vec![]),
            ("; only a word", vec![]),
        ] {
            assert_eq!(effects(text), want, "{text}");
        }
        for effect in [Effect::Stops, Effect::Heats, Effect::Moves, Effect::Shifts, Effect::Saves, Effect::Prints, Effect::Unknown] {
            assert!(effect.words().ends_with(['.', '?']));
        }
    }

    #[test]
    fn no_hotter_than_it_stands() {
        assert!(hot(240.0, Some(300.0), HOT[0]).is_ok() && hot(301.0, Some(300.0), HOT[0]).is_err());
        assert!(hot(150.0, None, HOT[1]).is_ok() && hot(151.0, None, HOT[1]).is_err() && hot(151.0, Some(0.0), HOT[1]).is_err());
        assert!(hot(f64::NAN, None, 100.0).is_err() && hot(-1.0, None, 100.0).is_err() && hot(0.0, None, 100.0).is_ok());
    }

    #[test]
    fn one_line_takes_it_all_out() {
        let gone = [Can::Nozzle, Can::Bed, Can::Chamber, Can::Load, Can::Reread, Can::Dry, Can::Line, Can::Offset, Can::Emergency];
        for can in gone {
            assert!(there(can, Family::Creality, true) && !there(can, Family::Creality, false), "{}", can.name());
        }
        for can in [Can::Fans, Can::Light, Can::Fill, Can::Records, Can::Start, Can::Pause, Can::Stop, Can::Speed, Can::Mesh] {
            assert!(there(can, Family::Creality, false), "{}", can.name());
        }
        assert!(there(Can::Move, Family::Moonraker, false) && there(Can::Move, Family::Usb, false) && !there(Can::Move, Family::Creality, false));
    }

    #[test]
    fn who_has_to_be_alone() {
        let line = |text: &str| Action::Line { text: text.into() };
        for (action, want) in [
            (Action::Home { axes: String::new() }, true),
            (Action::Nozzle { index: 0, degrees: 0.0 }, true),
            (Action::Light { on: true }, false),
            (Action::Offset { mm: 0.02 }, false),
            (line("M114"), false),
            (line("G28"), true),
            (line("MY_MACRO"), true),
        ] {
            assert_eq!(needs_it_alone(&action), want, "{action:?}");
        }
        assert!(is_emergency("M112") && is_emergency("N3 m112*5") && is_emergency("G1 X1\nEMERGENCY_STOP") && !is_emergency("M1120") && !is_emergency("M117 M112"));
        assert!(may_cool(State::Idle).is_ok() && may_cool(State::Attention).is_ok() && may_cool(State::Finished).is_ok());
        assert!([State::Printing, State::Paused, State::Busy, State::Unknown, State::Offline].iter().all(|s| may_cool(*s).is_err()));
    }

    #[test]
    fn what_a_running_print_stands() {
        let fine = |text: &str| beside_a_print(text, State::Printing).is_ok();
        for text in ["M105", "M117 hello", "N7 M220 S90", "M106S128", "M25", "PAUSE", "M600", "cancel_print", "M112", "SET_FAN_SPEED FAN=x SPEED=1", "", "; a word"] {
            assert!(fine(text), "{text}");
        }
        for text in [
            "M104 S0", "M109 S0", "M140", "TURN_OFF_HEATERS", "SET_HEATER_TEMPERATURE HEATER=extruder", "M84", "M18", "G92 E0", "G91", "M83", "M108", "M110 N0", "M23 x.g",
            "M26 S0", "M30 x.g", "M32 x.g", "SDCARD_RESET_FILE", "M410", "SET_PIN PIN=power VALUE=0", "T1", "G28", "MY_MACRO", "M117 a\nG1 X1", "M81", "M500",
        ] {
            assert!(!fine(text), "{text}");
            assert!(beside_a_print(text, State::Idle).is_ok(), "{text}");
        }
    }

    proptest! {
        /// Whatever a printer says of itself: never into the plate, never further than wished, never the other way.
        #[test]
        fn never_too_far(at in proptest::array::uniform3(-1e4f64..1e4), low in -500f64..500.0, size in -10f64..500.0, axis in 0usize..3, mm in -60f64..60.0) {
            let axes = Axes { at: Some(at), homed: Some([true; 3]), range: Some([(low, low + size); 3]), home_heats: false, guarded: false };
            if let Ok(way) = step(&axes, State::Idle, ['X', 'Y', 'Z'][axis], mm, None) {
                prop_assert!(way.abs() <= mm.abs() + 1e-9 && way * mm > 0.0);
                if axis == 2 && mm < 0.0 {
                    prop_assert!(at[2] + way >= -1e-9);
                }
                if size > 0.0 && (low..=low + size).contains(&at[axis]) {
                    prop_assert!(at[axis] + way >= low - 1e-9 && at[axis] + way <= low + size + 1e-9);
                }
            }
        }

        #[test]
        fn any_line_is_answered(text in "\\PC{0,40}", word in "[GMT][0-9.]{0,6}[A-Z0-9 .=-]{0,12}") {
            effects(&text);
            effects(&word);
        }
    }
}
