//! What all printers have in common, whoever made them.

use crate::json::{self, Look};
use crate::secret::Secret;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// The ways to talk to printers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Family {
    Bambu,
    Creality,
    CrealityBox,
    Moonraker,
    OctoPrint,
    PrusaLink,
    Duet,
    Repetier,
    ElegooCc,
    ElegooCc2,
    Flashforge,
    Mks,
    Esp3d,
}

/// What a person has to type in to sign in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    /// Eight letters and digits from the printer's screen, or a check code.
    Code,
    Serial,
    /// A key made on the web page of the printer.
    Key,
    User,
    Password,
}

impl Need {
    pub fn name(self) -> &'static str {
        match self {
            Need::Code => "code",
            Need::Serial => "serial",
            Need::Key => "key",
            Need::User => "user",
            Need::Password => "password",
        }
    }
}

impl Family {
    #[cfg(feature = "later")]
    pub const ALL: &'static [Family] = &[
        Family::Bambu,
        Family::Creality,
        Family::CrealityBox,
        Family::Moonraker,
        Family::OctoPrint,
        Family::PrusaLink,
        Family::Duet,
        Family::Repetier,
        Family::ElegooCc,
        Family::ElegooCc2,
        Family::Flashforge,
        Family::Mks,
        Family::Esp3d,
    ];
    #[cfg(not(feature = "later"))]
    pub const ALL: &'static [Family] = &[Family::Creality, Family::Moonraker, Family::Bambu];

    pub fn name(self) -> &'static str {
        match self {
            Family::Bambu => "bambu",
            Family::Creality => "creality",
            Family::CrealityBox => "creality_box",
            Family::Moonraker => "moonraker",
            Family::OctoPrint => "octoprint",
            Family::PrusaLink => "prusalink",
            Family::Duet => "duet",
            Family::Repetier => "repetier",
            Family::ElegooCc => "elegoo_cc",
            Family::ElegooCc2 => "elegoo_cc2",
            Family::Flashforge => "flashforge",
            Family::Mks => "mks",
            Family::Esp3d => "esp3d",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|f| f.name() == name)
    }

    /// For lists on the screen.
    pub fn title(self) -> &'static str {
        match self {
            Family::Bambu => "Bambu Lab (local network)",
            Family::Creality => "Creality K1, K2, Hi, Ender-3 V3",
            Family::CrealityBox => "Creality Wi-Fi box, older Ender and CR printers",
            Family::Moonraker => "Klipper with Moonraker (Mainsail, Fluidd)",
            Family::OctoPrint => "OctoPrint",
            Family::PrusaLink => "Prusa (PrusaLink)",
            Family::Duet => "Duet (RepRapFirmware)",
            Family::Repetier => "Repetier-Server",
            Family::ElegooCc => "Elegoo Centauri Carbon",
            Family::ElegooCc2 => "Elegoo Centauri Carbon 2",
            Family::Flashforge => "Flashforge Adventurer 5M, AD5X, Creator 5",
            Family::Mks => "MKS Wi-Fi",
            Family::Esp3d => "ESP3D",
        }
    }

    /// Where to find what has to be typed in.
    pub fn help(self) -> &'static str {
        match self {
            Family::Bambu => {
                "On the printer open the network settings, switch on LAN Only Mode and then Developer Mode. The access code and the serial number are shown there too."
            }
            Family::Creality => "The address is shown in the printer's network settings. No code is needed.",
            Family::CrealityBox => "The address is shown on the printer or in the settings of your router. No code is needed.",
            Family::Moonraker => {
                "Only needed if it asks for it: the API key from the settings of Mainsail or Fluidd, or a user name and password."
            }
            Family::OctoPrint => "In OctoPrint open Settings, Application Keys, and make a key. Or press Ask OctoPrint and allow it there.",
            Family::PrusaLink => "On the printer open Settings, Network, PrusaLink: user name (maker) and password are shown there.",
            Family::Duet => "Only needed if the printer has a password.",
            Family::Repetier => "In Repetier-Server open the menu, Connectivity: the API key is shown there.",
            Family::ElegooCc => "The address is shown in the printer's network settings. No code is needed.",
            Family::ElegooCc2 => {
                "On the printer open Settings, Network and switch on LAN Only Mode. The access code is shown there if one is set."
            }
            Family::Flashforge => {
                "On the printer open Settings, Network and switch on LAN Only Mode. Serial number and code are shown there."
            }
            Family::Mks | Family::Esp3d => "The address is shown on the printer or in the settings of your router.",
        }
    }

    /// Fields that cannot stay empty, then those that can.
    pub fn needs(self) -> (&'static [Need], &'static [Need]) {
        match self {
            Family::Bambu => (&[Need::Code], &[Need::Serial]),
            Family::Creality | Family::CrealityBox | Family::ElegooCc | Family::Mks | Family::Esp3d => (&[], &[]),
            Family::Moonraker => (&[], &[Need::Key, Need::User, Need::Password]),
            Family::OctoPrint => (&[Need::Key], &[]),
            Family::PrusaLink => (&[Need::Password], &[Need::User]),
            Family::Duet => (&[], &[Need::Password]),
            Family::Repetier => (&[Need::Key], &[]),
            Family::ElegooCc2 => (&[], &[Need::Code, Need::Serial]),
            Family::Flashforge => (&[Need::Serial, Need::Code], &[]),
        }
    }

    /// Which family a printer of OrcaSlicer's `host_type` belongs to. Others have no way over the local network here.
    pub fn from_host_type(host_type: &str) -> Option<Self> {
        let family = match host_type {
            "crealityprint" => Family::Creality,
            "moonraker" => Family::Moonraker,
            "octoprint" => Family::OctoPrint,
            "prusalink" => Family::PrusaLink,
            "duet" => Family::Duet,
            "repetier" => Family::Repetier,
            "elegoolink" => Family::ElegooCc,
            "flashforge" => Family::Flashforge,
            "mks" => Family::Mks,
            "esp3d" => Family::Esp3d,
            _ => return None,
        };
        Self::ALL.contains(&family).then_some(family)
    }

    pub fn json(self) -> Value {
        let (must, may) = self.needs();
        let names = |list: &[Need]| list.iter().map(|n| n.name()).collect::<Vec<_>>();
        json!({"family": self.name(), "title": self.title(), "help": self.help(), "needs": names(must), "may_need": names(may)})
    }
}

/// How to sign in, as far as known.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Login {
    pub code: Secret,
    pub key: Secret,
    pub user: String,
    pub password: Secret,
    pub serial: String,
}

/// Everything needed to reach one printer.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    /// The name the app gave it. Certificates are remembered under it.
    pub id: String,
    pub family: Family,
    pub address: crate::net::url::Place,
    pub login: Login,
    /// Which printer, for programs that look after several (Repetier-Server).
    pub unit: String,
    /// Other ports than usual (for tests and for people who forward ports): `mqtt`, `ftps`, `ws`, `http`, ...
    pub ports: BTreeMap<String, u16>,
}

impl Target {
    pub fn port(&self, door: &str, usual: u16) -> u16 {
        self.ports.get(door).copied().unwrap_or(usual)
    }

    pub fn secrets(&self) -> crate::secret::Scrubber {
        crate::secret::Scrubber::new(&self.login.user, [&self.login.code, &self.login.key, &self.login.password])
    }
}

/// Who the printer is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    pub name: String,
    pub model: String,
    pub serial: String,
    pub firmware: String,
    /// The web page of the printer, if it has one.
    pub web: String,
}

impl Info {
    pub fn json(&self) -> Value {
        json!({"name": self.name, "model": self.model, "serial": self.serial, "firmware": self.firmware, "web": self.web})
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Unknown,
    /// Ready for a print.
    Idle,
    /// Heating, homing, leveling, checking, before the first layer.
    Preparing,
    Printing,
    Pausing,
    Paused,
    Resuming,
    Stopping,
    /// The last print is done.
    Finished,
    /// The last print was stopped by a person.
    Stopped,
    /// The last print failed, or the printer reports a fault.
    Failed,
    /// Doing something that is not a print: calibrating, loading filament, updating.
    Busy,
    /// Waits for a person at its screen.
    Attention,
    /// The computer at the printer answers, the printer itself does not.
    Offline,
}

impl State {
    pub const ALL: [State; 14] = [
        State::Unknown,
        State::Idle,
        State::Preparing,
        State::Printing,
        State::Pausing,
        State::Paused,
        State::Resuming,
        State::Stopping,
        State::Finished,
        State::Stopped,
        State::Failed,
        State::Busy,
        State::Attention,
        State::Offline,
    ];

    pub fn name(self) -> &'static str {
        match self {
            State::Unknown => "unknown",
            State::Idle => "idle",
            State::Preparing => "preparing",
            State::Printing => "printing",
            State::Pausing => "pausing",
            State::Paused => "paused",
            State::Resuming => "resuming",
            State::Stopping => "stopping",
            State::Finished => "finished",
            State::Stopped => "stopped",
            State::Failed => "failed",
            State::Busy => "busy",
            State::Attention => "attention",
            State::Offline => "offline",
        }
    }

    /// A print is on the bed and under way.
    pub fn has_job(self) -> bool {
        matches!(
            self,
            State::Preparing | State::Printing | State::Pausing | State::Paused | State::Resuming | State::Stopping | State::Attention
        )
    }

    /// A new print can be started.
    pub fn is_free(self) -> bool {
        matches!(self, State::Idle | State::Finished | State::Stopped | State::Failed | State::Unknown)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Heat {
    pub now: Option<f64>,
    pub target: Option<f64>,
    pub max: Option<f64>,
}

impl Heat {
    pub fn new(now: Option<f64>, target: Option<f64>, max: Option<f64>) -> Self {
        // printers report nonsense for sensors that are not there
        let sane = |t: Option<f64>| t.filter(|t| (-60.0..=1000.0).contains(t));
        Self { now: sane(now), target: sane(target), max: sane(max).filter(|m| *m > 0.0) }
    }

    pub fn known(self) -> Option<Self> {
        (self.now.is_some() || self.target.is_some()).then_some(self)
    }

    fn json(&self) -> Value {
        let mut out = Map::new();
        for (key, value) in [("now", self.now), ("target", self.target), ("max", self.max)] {
            if let Some(value) = value {
                out.insert(key.into(), json!(tenth(value)));
            }
        }
        Value::Object(out)
    }
}

fn tenth(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Job {
    /// For people: without folders and endings.
    pub name: String,
    /// As the printer calls it.
    pub file: String,
    pub percent: Option<f64>,
    pub layer: Option<u32>,
    pub layers: Option<u32>,
    pub elapsed: Option<u64>,
    pub left: Option<u64>,
}

impl Job {
    /// From the path the printer uses.
    pub fn of(file: &str) -> Self {
        Self { name: short_name(file), file: json::clean(file), ..Self::default() }
    }

    fn json(&self) -> Value {
        let mut out = json!({"name": self.name, "file": self.file});
        if let Some(percent) = self.percent {
            out["percent"] = json!(tenth(percent.clamp(0.0, 100.0)));
        }
        for (key, value) in
            [("layer", self.layer.map(u64::from)), ("layers", self.layers.map(u64::from)), ("elapsed", self.elapsed), ("left", self.left)]
        {
            if let Some(value) = value {
                out[key] = json!(value);
            }
        }
        out
    }
}

/// `/usr/data/gcodes/a b.gcode.3mf` becomes `a b`.
pub fn short_name(path: &str) -> String {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let mut out = name;
    loop {
        let lower = out.to_ascii_lowercase();
        match [".gcode", ".gco", ".g", ".3mf", ".bgcode", ".bgc", ".gx", ".ufp"].iter().find(|end| lower.ends_with(**end)) {
            Some(end) if out.len() > end.len() => out = &out[..out.len() - end.len()],
            _ => return json::clean(out),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filled {
    #[default]
    Unknown,
    Empty,
    Loaded,
}

/// One place for filament: a slot of an AMS, CFS or the like, a tool, or the spool at the back.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Slot {
    /// For the start options; means nothing to people.
    pub id: String,
    /// What is written at it or shown on the printer's screen, such as `A1`.
    pub label: String,
    /// The box it is in, such as `AMS lite`.
    pub unit: String,
    pub filled: Filled,
    pub material: String,
    pub name: String,
    pub brand: String,
    pub colors: Vec<String>,
    pub percent: Option<u8>,
    pub temps: Option<(u16, u16)>,
    /// In use right now.
    pub active: bool,
    /// Not in a box: the spool feeds the printer directly.
    pub external: bool,
}

impl Slot {
    fn json(&self) -> Value {
        let mut out = json!({
            "id": self.id,
            "label": self.label,
            "unit": self.unit,
            "filled": match self.filled { Filled::Unknown => Value::Null, Filled::Empty => json!(false), Filled::Loaded => json!(true) },
            "material": self.material,
            "name": self.name,
            "brand": self.brand,
            "colors": self.colors,
            "active": self.active,
            "external": self.external,
        });
        if let Some(percent) = self.percent {
            out["percent"] = json!(percent.min(100));
        }
        if let Some((min, max)) = self.temps {
            out["temps"] = json!([min, max]);
        }
        out
    }
}

/// Something the person should know about.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Problem {
    /// The number the maker of the printer gave it.
    pub code: String,
    pub text: String,
    /// Where to read more.
    pub link: String,
    /// The print goes on in spite of it.
    pub mild: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Storage {
    pub free: Option<u64>,
    pub total: Option<u64>,
    /// There is no card or stick, or it is broken or locked.
    pub missing: bool,
}

/// What can be done with this printer from here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Can {
    Upload,
    Start,
    Pause,
    Stop,
    Nozzle,
    Bed,
    Chamber,
    Light,
    Speed,
    ClearProblem,
    /// Start options.
    PickSlots,
    LevelBed,
    Timelapse,
    CheckFlow,
    CheckVibration,
    CheckFirstLayer,
    PlateType,
}

impl Can {
    pub fn name(self) -> &'static str {
        match self {
            Can::Upload => "upload",
            Can::Start => "start",
            Can::Pause => "pause",
            Can::Stop => "stop",
            Can::Nozzle => "nozzle",
            Can::Bed => "bed",
            Can::Chamber => "chamber",
            Can::Light => "light",
            Can::Speed => "speed",
            Can::ClearProblem => "clear_problem",
            Can::PickSlots => "slots",
            Can::LevelBed => "level_bed",
            Can::Timelapse => "timelapse",
            Can::CheckFlow => "check_flow",
            Can::CheckVibration => "check_vibration",
            Can::CheckFirstLayer => "check_first_layer",
            Can::PlateType => "plate_type",
        }
    }
}

/// How the pictures of the camera come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CameraKind {
    #[default]
    None,
    /// A stream of JPEG pictures that this library can fetch.
    Pictures,
    /// Single pictures that this library can fetch.
    Snapshots,
    /// An address for a video player.
    Rtsp,
    /// Needs a WebRTC player; this library passes the greetings on.
    WebRtc,
}

impl CameraKind {
    pub fn name(self) -> &'static str {
        match self {
            CameraKind::None => "none",
            CameraKind::Pictures => "pictures",
            CameraKind::Snapshots => "snapshots",
            CameraKind::Rtsp => "rtsp",
            CameraKind::WebRtc => "webrtc",
        }
    }
}

/// Everything known about what the printer is doing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    pub state: State,
    /// More exact than the state, in plain words, such as `Heating the bed`.
    pub stage: String,
    pub job: Option<Job>,
    pub nozzles: Vec<Heat>,
    pub bed: Option<Heat>,
    pub chamber: Option<Heat>,
    pub slots: Vec<Slot>,
    pub problems: Vec<Problem>,
    pub storage: Option<Storage>,
    pub light: Option<bool>,
    pub speed: Option<u16>,
    pub camera: CameraKind,
    pub can: Vec<Can>,
}

impl Status {
    pub fn json(&self) -> Value {
        let heat = |h: &Option<Heat>| h.as_ref().map_or(Value::Null, Heat::json);
        json!({
            "state": self.state.name(),
            "stage": self.stage,
            "job": self.job.as_ref().map_or(Value::Null, Job::json),
            "nozzles": self.nozzles.iter().map(Heat::json).collect::<Vec<_>>(),
            "bed": heat(&self.bed),
            "chamber": heat(&self.chamber),
            "slots": self.slots.iter().map(Slot::json).collect::<Vec<_>>(),
            "problems": self.problems.iter().map(|p| json!({"code": p.code, "text": p.text, "link": p.link, "mild": p.mild})).collect::<Vec<_>>(),
            "storage": self.storage.map_or(Value::Null, |s| json!({"free": s.free, "total": s.total, "missing": s.missing})),
            "light": self.light,
            "speed": self.speed,
            "camera": self.camera.name(),
            "can": self.can.iter().map(|c| c.name()).collect::<Vec<_>>(),
        })
    }

    pub fn able(&self, can: Can) -> bool {
        self.can.contains(&can)
    }
}

/// One filament of the sliced project, in the order the file counts them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filament {
    pub material: String,
    pub color: String,
    /// The id of the [`Slot`] to take it from; `None` when the print does not need it or the printer may choose.
    pub slot: Option<String>,
}

/// How to print. `None` leaves the choice to the printer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Options {
    pub filaments: Vec<Filament>,
    pub level_bed: Option<bool>,
    pub timelapse: Option<bool>,
    pub check_flow: Option<bool>,
    pub check_vibration: Option<bool>,
    pub check_first_layer: Option<bool>,
    /// The name of the build plate as the printer knows it.
    pub plate_type: Option<String>,
    /// Which plate of a project file, counted from 1.
    pub plate: u32,
}

impl Options {
    pub fn read(value: &Value) -> Self {
        let filaments = value.list("filaments").iter().take(256).map(|f| Filament {
            material: f.text("material").unwrap_or_default(),
            color: f.raw("color").and_then(json::color).unwrap_or_default(),
            slot: f.raw("slot").filter(|s| !s.is_empty()).map(str::to_owned),
        });
        Self {
            filaments: filaments.collect(),
            level_bed: value.flag("level_bed"),
            timelapse: value.flag("timelapse"),
            check_flow: value.flag("check_flow"),
            check_vibration: value.flag("check_vibration"),
            check_first_layer: value.flag("check_first_layer"),
            plate_type: value.text("plate_type"),
            plate: value.int("plate").and_then(|p| u32::try_from(p).ok()).unwrap_or(1).max(1),
        }
    }

    pub fn wants_slots(&self) -> bool {
        self.filaments.iter().any(|f| f.slot.is_some())
    }
}

/// Things to do that take a moment.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Pause,
    Resume,
    Stop,
    /// Starts a file that is on the printer already.
    Start {
        file: String,
        options: Options,
        sent: Option<SentFile>,
    },
    /// Degrees; 0 switches the heater off.
    Nozzle {
        index: usize,
        degrees: f64,
    },
    Bed {
        degrees: f64,
    },
    Chamber {
        degrees: f64,
    },
    Light {
        on: bool,
    },
    /// Percent.
    Speed {
        percent: u16,
    },
    ClearProblem,
    /// Ask for everything again.
    Refresh,
}

/// What is known about a file that was just sent.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SentFile {
    /// The name the person gave it; the printer may know it by another one.
    pub name: String,
    pub size: u64,
}

impl Action {
    pub fn name(&self) -> &'static str {
        match self {
            Action::Pause => "pause",
            Action::Resume => "resume",
            Action::Stop => "stop",
            Action::Start { .. } => "start",
            Action::Nozzle { .. } => "nozzle",
            Action::Bed { .. } => "bed",
            Action::Chamber { .. } => "chamber",
            Action::Light { .. } => "light",
            Action::Speed { .. } => "speed",
            Action::ClearProblem => "clear_problem",
            Action::Refresh => "refresh",
        }
    }

    pub fn needs(&self) -> Option<Can> {
        Some(match self {
            Action::Pause | Action::Resume => Can::Pause,
            Action::Stop => Can::Stop,
            Action::Start { .. } => Can::Start,
            Action::Nozzle { .. } => Can::Nozzle,
            Action::Bed { .. } => Can::Bed,
            Action::Chamber { .. } => Can::Chamber,
            Action::Light { .. } => Can::Light,
            Action::Speed { .. } => Can::Speed,
            Action::ClearProblem => Can::ClearProblem,
            Action::Refresh => return None,
        })
    }

    /// `{"action": "nozzle", "index": 0, "degrees": 210}` and so on.
    pub fn read(value: &Value) -> crate::Result<Self> {
        let wrong = |why: &str| crate::Error::new(crate::Kind::Argument).detail(why.to_owned());
        let degrees = || {
            let degrees = value.num("degrees").ok_or_else(|| wrong("degrees missing"))?;
            if (0.0..=500.0).contains(&degrees) { Ok(degrees) } else { Err(wrong("degrees out of range")) }
        };
        Ok(match value.raw("action").unwrap_or_default() {
            "pause" => Action::Pause,
            "resume" => Action::Resume,
            "stop" => Action::Stop,
            "start" => {
                let file = value.raw("file").filter(|f| !f.is_empty()).ok_or_else(|| wrong("file missing"))?;
                Action::Start { file: file.to_owned(), options: Options::read(value.at("options")), sent: None }
            }
            "nozzle" => {
                Action::Nozzle { index: value.int("index").and_then(|i| usize::try_from(i).ok()).unwrap_or(0), degrees: degrees()? }
            }
            "bed" => Action::Bed { degrees: degrees()? },
            "chamber" => Action::Chamber { degrees: degrees()? },
            "light" => Action::Light { on: value.flag("on").ok_or_else(|| wrong("on missing"))? },
            "speed" => {
                let percent =
                    value.int("percent").filter(|p| (10..=500).contains(p)).ok_or_else(|| wrong("percent missing or out of range"))?;
                Action::Speed { percent: percent as u16 }
            }
            "clear_problem" => Action::ClearProblem,
            "refresh" => Action::Refresh,
            other => return Err(wrong(&format!("unknown action {}", json::clean_to(other, 40)))),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_unique_and_come_back() {
        for family in Family::ALL.iter().copied() {
            assert_eq!(Family::from_name(family.name()), Some(family));
            assert!(family.help().ends_with('.'));
        }
        let states: std::collections::HashSet<_> = State::ALL.iter().map(|s| s.name()).collect();
        assert_eq!(states.len(), State::ALL.len());
        assert_eq!(Family::from_host_type("crealityprint"), Some(Family::Creality));
        assert_eq!(Family::from_host_type("prusaconnect"), None);
    }

    #[test]
    fn names_of_files() {
        for (path, want) in [
            ("/usr/data/printer_data/gcodes/a b_PLA_1h.gcode", "a b_PLA_1h"),
            ("box.gcode.3mf", "box"),
            ("C:\\x\\y.GCODE", "y"),
            (".gcode", ".gcode"),
            ("", ""),
            ("a.b.c", "a.b.c"),
        ] {
            assert_eq!(short_name(path), want);
        }
    }

    #[test]
    fn heat_without_nonsense() {
        assert_eq!(Heat::new(Some(-273.0), None, Some(0.0)).known(), None);
        assert_eq!(Heat::new(Some(21.26), Some(0.0), None).json(), json!({"now": 21.3, "target": 0.0}));
    }

    #[test]
    fn actions_from_json() {
        assert_eq!(Action::read(&json!({"action": "nozzle", "degrees": "210"})).unwrap(), Action::Nozzle { index: 0, degrees: 210.0 });
        for bad in [
            json!({}),
            json!({"action": "explode"}),
            json!({"action": "bed"}),
            json!({"action": "bed", "degrees": 9000}),
            json!({"action": "start"}),
            json!({"action": "speed", "percent": 5}),
            json!([]),
        ] {
            assert_eq!(Action::read(&bad).unwrap_err().kind, crate::Kind::Argument, "{bad}");
        }
        let start = json!({"action": "start", "file": "a.gcode", "options": {"level_bed": true, "filaments": [{"slot": "0", "color": "ff0000ff"}, {}]}});
        let Action::Start { options, .. } = Action::read(&start).unwrap() else { panic!() };
        assert_eq!((options.level_bed, options.timelapse, options.plate, options.wants_slots()), (Some(true), None, 1, true));
        assert_eq!(options.filaments[0].color, "#FF0000");
        assert_eq!(options.filaments[1], Filament::default());
    }
}
