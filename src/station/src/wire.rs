//! What page and station say to each other.
//!
//! A message is one binary WebSocket message: a byte that names its sort, then its content. After pairing or opening, all
//! is [`SEALED`]; inside, the first byte says whether it is text ([`TEXT`], or [`MORE`] when it goes on) or a piece of the
//! file ([`FILE`]). Texts are JSON: a [`Request`] from the page, a [`Reply`] or [`News`] from the station.

use crate::crypt::{Id, Key};
use crate::joining::{Place, Refill, Want, Word};
use serde::{Deserialize, Serialize};
use std::fmt;

/// Where a station listens if nothing else is said.
pub const PORT: u16 = 47_800;
/// Which browsers let a web page talk to devices in the person's network. For the page and the app, in the same words.
pub const BROWSERS: &str = "Works in Chrome and Edge, version 147 or newer, on computers and on Android. Firefox, Safari and every browser on an iPhone or iPad do not allow it yet.";
/// The WebSocket subprotocol. A change that old pages do not understand gets a new number.
pub const PROTOCOL: &str = "print-station.1";

// before the session is open
pub const PAIR: u8 = 1;
pub const PROOF: u8 = 2;
pub const OPEN: u8 = 3;
pub const SEALED: u8 = 4;
/// Only from the station, in the open: a [`Refusal`] and the end of the connection.
pub const REFUSED: u8 = 5;

// inside a sealed message
pub const TEXT: u8 = 0;
pub const FILE: u8 = 1;
pub const MORE: u8 = 2;

/// No WebSocket message is longer.
pub const LONGEST: usize = 1 + 65_535;
/// No text is longer, put together.
pub const LONGEST_TEXT: usize = 1 << 20;
/// How much of a file may be on its way without a word from the station.
pub const WINDOW: u64 = 4 << 20;

/// Host and port of a typed address. Only what can be in a home network: a private address, a name that ends in `.local`,
/// or this computer. Nothing else ever gets a connection.
pub fn place(address: &str) -> Result<(String, u16), Trouble> {
    place_or(address, PORT)
}

/// The same, with `usual` as the port when none was typed.
pub fn place_or(address: &str, usual: u16) -> Result<(String, u16), Trouble> {
    let wrong = || Trouble::new("address", "This is no address in your network.", "The station shows it, for example 192.168.1.20");
    let text = address.trim().trim_end_matches('/');
    let text = text.strip_prefix("http://").or_else(|| text.strip_prefix("ws://")).unwrap_or(text);
    let (host, port) = match text.strip_prefix('[').and_then(|t| t.split_once(']')) {
        Some((host, rest)) => (host, rest.strip_prefix(':')),
        None if text.matches(':').count() > 1 => (text, None),
        None => text.split_once(':').map_or((text, None), |(h, p)| (h, Some(p))),
    };
    let port = port.map_or(Ok(usual), |p| p.parse().ok().filter(|p| *p != 0).ok_or_else(wrong))?;
    if let Ok(ip) = host.parse::<std::net::IpAddr>() {
        return if is_home(ip) { Ok((if ip.is_ipv6() { format!("[{ip}]") } else { ip.to_string() }, port)) } else { Err(wrong()) };
    }
    let name = host.trim_end_matches('.').to_ascii_lowercase();
    let label = |l: &str| !l.is_empty() && l.len() < 64 && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    let good = name == "localhost" || name.ends_with(".local") && name.len() < 254 && name.split('.').all(label);
    if good { Ok((name, port)) } else { Err(wrong()) }
}

pub use crate::spoolman::is_home;

/// What a browser calls a page: `https://example.org/app/` is `https://example.org`, written exactly as browsers write it, so
/// that the door only has to compare. `None`: not the address of a page, or one without encryption that is not on this
/// computer itself.
pub fn origin(page: &str) -> Option<String> {
    let (scheme, rest) = page.trim().split_once("://")?;
    let (scheme, host) = (scheme.to_ascii_lowercase(), rest.split(['/', '?', '#']).next()?.to_ascii_lowercase());
    let (name, port) = match host.split_once(':') {
        Some((name, port)) => (name, Some(port.parse::<u16>().ok().filter(|_| port.bytes().all(|b| b.is_ascii_digit()))?)),
        None => (host.as_str(), None),
    };
    let fine = name.split('.').all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'));
    let usual = match scheme.as_str() {
        "https" => 443,
        "http" if name == "localhost" => 80,
        _ => return None,
    };
    let port = port.filter(|p| *p != usual).map(|p| format!(":{p}")).unwrap_or_default();
    fine.then(|| format!("{scheme}://{name}{port}"))
}

/// What the picture code on the station says: the page, and behind the `#`, which no server ever gets to see, where the
/// station is and the code.
pub fn invitation(page: &str, address: &str, code: &str) -> String {
    format!("{}#station={address}&code={code}", page.split('#').next().unwrap_or_default())
}

/// Address and code out of the part of the page's own address behind the `#`.
pub fn read_invitation(fragment: &str) -> Option<(String, String)> {
    let part =
        |name: &str| fragment.trim_start_matches('#').split('&').find_map(|p| p.strip_prefix(name)?.strip_prefix('=')).map(str::to_owned);
    let (address, code) = (part("station")?, part("code")?);
    (place(&address).is_ok() && code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit())).then_some((address, code))
}

/// What a paired browser keeps, in its own storage. Whoever has this can print, so it goes nowhere else.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pass {
    /// What the person typed or what the picture code said: `192.168.1.20` or `192.168.1.20:47801`. Routers give out new
    /// addresses now and then: the person may change this, and the pairing stays good.
    pub address: String,
    /// the station's name, for the person
    pub station: String,
    pub id: Id,
    pub key: Key,
}

/// Why a conversation did not begin.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    /// The station shows no code right now, or it has run out.
    NoCode,
    /// Not the code on the station's screen.
    WrongCode,
    /// Too many wrong tries: a new code is needed.
    TooManyTries,
    /// The station does not know this browser, or it was removed.
    Unknown,
    /// Too many browsers at once.
    Full,
    /// The page is newer or older than the station.
    Version,
}

impl Refusal {
    pub fn text(self) -> (&'static str, &'static str) {
        match self {
            Self::NoCode => ("The station shows no code.", "Tap \"Connect the web page\" on the station, then type the new code here."),
            Self::WrongCode => ("That is not the code.", "Look at the station's screen and type it again."),
            Self::TooManyTries => ("Too many wrong tries.", "Tap \"Connect the web page\" on the station for a new code."),
            Self::Unknown => ("The station does not know this web page.", "It may have been removed there. Connect it again."),
            Self::Full => ("The station is busy with other devices.", "Close the page elsewhere, or try again in a minute."),
            Self::Version => ("Page and station do not fit together.", "Update the program on the station and load this page again."),
        }
    }
}

/// Something that did not work, for the person. Never holds an address, a code or a key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trouble {
    /// for the program: `busy`, `not_found`, `file`, `wrong_printer`, `too_large`, `refused`, `gone`, ...
    pub kind: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hint: String,
}

impl Trouble {
    pub fn new(kind: &str, text: impl Into<String>, hint: impl Into<String>) -> Self {
        Self { kind: kind.into(), text: text.into(), hint: hint.into() }
    }
}

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}{}", self.text, if self.hint.is_empty() { "" } else { " " }, self.hint)
    }
}
impl std::error::Error for Trouble {}

impl From<Refusal> for Trouble {
    fn from(r: Refusal) -> Self {
        let (text, hint) = r.text();
        let kind = serde_json::to_value(r).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default();
        Self::new(&kind, text, hint)
    }
}

/// What a printer wants to be fed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Takes {
    #[serde(rename = "gcode")]
    Gcode,
    /// a sliced project, `.gcode.3mf` (Bambu Lab)
    #[serde(rename = "gcode.3mf")]
    Project,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Printer {
    /// only for talking about it with this station
    pub id: String,
    pub name: String,
    /// as the maker writes it: `K2 Plus`, `A1`; empty when the printer does not say
    #[serde(default)]
    pub model: String,
    /// the version of its software, as it tells it: `1.1.8.2`; empty when it does not
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub firmware: String,
    /// `bambu`, `creality`, `moonraker`, ...
    pub family: String,
    pub takes: Takes,
    /// the station has a connection to it
    pub online: bool,
    /// `idle preparing printing pausing paused resuming stopping finished stopped failed busy attention unknown`
    pub state: String,
    /// more about the state, in words
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub stage: String,
    /// of the running print
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job: Option<Running>,
    /// what is wrong, in words
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trouble: Vec<String>,
    /// `start pause stop skip level_bed timelapse slots fill`
    #[serde(default)]
    pub can: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub slots: Vec<Slot>,
    /// the filament units these slots are in
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub units: Vec<UnitNow>,
    /// it goes on with another spool of the same material when one runs out; `None`: it does not say
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refill: Option<bool>,
    /// it films its prints, as it is set at the printer; `None`: it does not say
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timelapse: Option<bool>,
    /// how its camera is watched: `webrtc` by this page itself after [`Request::Camera`], any other word only by the app. `None`: it
    /// has none, or the station is from before the cameras and must not be asked
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera: Option<String>,
    /// its light; only told while the station shows the cameras
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light: Option<bool>,
    /// What can be done to it by hand and how things are: the state as `desk::page` reads it. Only while the station allows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hands: Option<serde_json::Value>,
    /// this browser started the running print, so it may pause and stop it
    #[serde(default)]
    pub mine: bool,
    /// what is known about the single parts of the running print
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parts: Option<PartsNow>,
    /// it reports what it uses to a Spoolman by itself: to this spool
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reports: Option<SpoolNumber>,
}

/// A filament unit as the printer reports it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct UnitNow {
    /// `id` in the table of `units.rs`
    pub kind: String,
    /// as its slots call it: `CFS 1`
    #[serde(default)]
    pub label: String,
    /// 0: the printer does not say how many
    #[serde(default)]
    pub slots: u8,
    /// `dry`, `a little damp`, `damp`
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub air: String,
    /// percent
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub humidity: Option<u8>,
    #[serde(default)]
    pub drying: bool,
    /// minutes
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dry_left: Option<u32>,
}

/// A spool by its number in Spoolman; none: no spool of Spoolman.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpoolNumber {
    #[serde(default)]
    pub number: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PartsNow {
    /// `None`: not known before the parts were asked for
    #[serde(default)]
    pub count: Option<usize>,
    /// ids of the parts that are left out
    #[serde(default)]
    pub skipped: Vec<String>,
    /// the one being printed right now, if the printer tells
    #[serde(default)]
    pub now: Option<String>,
}

/// One part of the running print, seen from above; y goes toward the back of the plate.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub outlines: Vec<Vec<[f32; 2]>>,
}

impl From<crate::objects::Part> for Part {
    fn from(p: crate::objects::Part) -> Self {
        Self { id: p.id, name: p.name, outlines: p.outlines }
    }
}

/// All parts of the running print, or why they are not known.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Plate {
    pub printer: String,
    #[serde(default)]
    pub parts: Vec<Part>,
    /// what the picture shows: left, front, right, back
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<[f32; 4]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trouble: Option<Trouble>,
}

impl Printer {
    /// A new print may start.
    pub fn is_free(&self) -> bool {
        self.online && matches!(self.state.as_str(), "idle" | "finished" | "stopped" | "failed" | "unknown")
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Running {
    pub name: String,
    #[serde(default)]
    pub percent: Option<f64>,
    #[serde(default)]
    pub layer: Option<u32>,
    #[serde(default)]
    pub layers: Option<u32>,
    /// seconds
    #[serde(default)]
    pub left: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Slot {
    pub id: String,
    /// `1A`, `A1`
    pub label: String,
    /// `CFS`, `AMS lite`; empty for the spool holder
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub material: String,
    #[serde(default)]
    pub name: String,
    /// `#RRGGBB`
    #[serde(default)]
    pub color: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub percent: Option<f64>,
    /// what is left, for printers that know the weight
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grams: Option<f64>,
    /// all of them, when the filament has several
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub colors: Vec<String>,
    /// the spool holder: feeds only a print with one filament
    #[serde(default)]
    pub external: bool,
    /// or it can take part in a print together with the slots of the boxes
    #[serde(default)]
    pub beside: bool,
    /// `None`: the printer does not say
    #[serde(default)]
    pub filled: Option<bool>,
    /// the spool somebody has put there with [`Request::Fill`], while the printer still says so
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mine: Option<Hung>,
    /// or the one it says nothing of any more: it was switched off, or somebody has put in another
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lost: Option<Hung>,
}

/// A spool of somebody's "My spools", as it was put into a slot.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hung {
    /// its name in the list it came from, which may be that of another browser
    pub spool: String,
    /// brand and name for people
    pub title: String,
    pub name: String,
    pub material: String,
    /// of the spool; what the printer shows is that of the slot
    pub color: String,
    /// the filament setting it is sliced with
    pub preset: String,
}

/// A spool that shall hang in a slot.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spool {
    pub id: String,
    pub brand: String,
    pub name: String,
    pub material: String,
    /// `#RRGGBB`
    pub color: String,
    pub preset: String,
}

/// What shall be done with a slot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fill {
    /// `yes`: the number that came with the question ([`Filled::number`]), once the person has agreed
    Put {
        spool: Spool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        yes: Option<String>,
    },
    /// what the printer said before
    Back,
    /// the same once more, after the printer has forgotten it
    Again,
    /// it stays as the printer says now; comes without an answer
    Leave,
}

/// What came of [`Request::Fill`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Filled {
    /// `ask`: nothing was written yet, and `lines` say why; `done`; `error`
    pub state: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<String>,
    /// what the printer would take instead
    #[serde(skip_serializing_if = "String::is_empty")]
    pub number: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// for the person, when it is done
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// what was there before can be put back
    pub back: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trouble: Option<Trouble>,
}

/// One filament of the project. All of them are named, in their order, used on the plate or not.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Filament {
    pub material: String,
    pub color: String,
    /// the id of the slot it comes from; `None` when the plate does not use it, or the printer has no slots
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<String>,
}

/// Proposes the slot for each filament: the same material, the nearest color, no slot twice; the spool holder only for a print
/// with one filament. `used` tells which filaments the plate needs. The person sees it and can change it.
pub fn propose(filaments: &[Filament], used: &[bool], slots: &[Slot]) -> Vec<Option<String>> {
    fn offer(s: &Slot) -> crate::pick::Offer<'_> {
        let color = Some(s.color.as_str()).filter(|c| !c.is_empty());
        crate::pick::Offer { material: &s.material, color, loaded: s.filled == Some(true), external: s.external && !s.beside }
    }
    let used = |i: usize| used.get(i).copied().unwrap_or(false);
    let wanted: Vec<_> =
        filaments.iter().enumerate().map(|(i, f)| crate::pick::Wanted { material: &f.material, color: &f.color, used: used(i) }).collect();
    let offers: Vec<_> = slots.iter().map(offer).collect();
    crate::pick::pick(&wanted, &offers).into_iter().map(|place| place.map(|j| slots[j].id.clone())).collect()
}

/// The filament setting for what is in this slot. `known`: name and material of each setting there is.
pub fn preset(slot: &Slot, known: &[(&str, &str)]) -> Option<usize> {
    crate::pick::preset(&slot.material, &slot.name, known)
}

/// The same with settings the person has not switched on; `Err` is the place in `off`.
///
/// A spool that a person has put there counts more than what the printer makes of it, which may only know "Generic PLA".
pub fn preset_of_all(slot: &Slot, on: &[(&str, &str)], off: &[(&str, &str)]) -> Option<std::result::Result<usize, usize>> {
    let Some(mine) = &slot.mine else { return crate::pick::preset_of_all(&slot.material, &slot.name, on, off) };
    let own = |list: &[(&str, &str)]| list.iter().position(|(name, _)| !mine.preset.is_empty() && *name == mine.preset);
    own(on).map(Ok).or_else(|| own(off).map(Err)).or_else(|| crate::pick::preset_of_all(&mine.material, &mine.name, on, off))
}

fn spool_place(s: &Slot) -> Place {
    Place {
        id: s.id.clone(),
        label: s.label.clone(),
        material: s.material.clone(),
        color: Some(s.color.clone()).filter(|c| !c.is_empty()),
        grams: s.grams.or(s.percent.map(|p| p * 10.0)),
        filled: s.filled,
        outside: s.external,
        beside: s.beside,
    }
}

/// What hangs in the slots of the boxes now instead of what was taken over once, slot by slot.
pub fn changed(before: &[Slot], now: &[Slot]) -> Vec<String> {
    let of = |slots: &[Slot]| slots.iter().filter(|s| !s.external).map(spool_place).collect::<Vec<_>>();
    crate::joining::changed(&of(before), &of(now))
}

/// What is said about each filament and the slot it was joined with, in the words of the app. `grams`: what the plate needs of
/// each, as far as it is known.
pub fn check(filaments: &[Filament], used: &[bool], grams: &[f64], printer: &Printer, chosen: &[Option<String>]) -> Vec<Vec<Word>> {
    let wants: Vec<_> = filaments
        .iter()
        .enumerate()
        .map(|(i, f)| Want {
            material: f.material.clone(),
            color: f.color.clone(),
            grams: grams.get(i).copied().unwrap_or(0.0),
            used: used.get(i).copied().unwrap_or(false),
        })
        .collect();
    let places: Vec<_> = printer.slots.iter().map(spool_place).collect();
    let at: Vec<_> = chosen.iter().map(|id| id.as_ref().and_then(|id| places.iter().position(|p| p.id == *id))).collect();
    let refill = match printer.refill {
        Some(true) => Refill::On,
        Some(false) => Refill::Off,
        None => Refill::Unknown,
    };
    crate::joining::check(&wants, &places, &at, refill)
}

/// "Creality K2 Plus" is a "K2 Plus". True when one of them is not known.
pub fn fits(sliced: &str, model: &str) -> bool {
    let (sliced, model) = (sliced.trim(), model.trim());
    // a code such as F021 is no name to compare
    let code = model.len() == 4 && model.starts_with(|c: char| c.is_ascii_alphabetic()) && model[1..].bytes().all(|b| b.is_ascii_digit());
    model.is_empty() || sliced.is_empty() || code || crate::units::is_model(sliced, model)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Order {
    pub printer: String,
    /// `box.gcode` or `box.gcode.3mf`
    pub name: String,
    pub size: u64,
    /// false: only put the file onto the printer
    pub start: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_bed: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timelapse: Option<bool>,
    /// counted from 1, for a project with several plates
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plate: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub filaments: Vec<Filament>,
    /// The person was told that the file was sliced for another model and wants to print it all the same.
    #[serde(default)]
    pub other_model: bool,
    /// Not now: it waits in the station's queue. Only when [`Welcome::queue`] says that there is one.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub later: bool,
    /// From which spool it is printed, for a printer that [`reports`](Printer::reports). Without it the printer goes on with the last one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spool: Option<SpoolNumber>,
}

/// How a print out of the queue is started: `id` is that of the [`Waiting`] one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Start {
    pub id: String,
    pub printer: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_bed: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timelapse: Option<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub filaments: Vec<Filament>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spool: Option<SpoolNumber>,
}

/// A print file that waits on the station.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Waiting {
    pub id: String,
    pub name: String,
    /// for which printer; none: for any that takes it
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub printer: Option<String>,
    pub takes: Takes,
    /// what it was sliced for
    #[serde(default)]
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<u64>,
    #[serde(default)]
    pub grams: f64,
    /// all filaments of the project, and which of them the plate needs
    #[serde(default)]
    pub filaments: Vec<Filament>,
    #[serde(default)]
    pub used: Vec<bool>,
    /// it starts by itself then, in seconds since 1970
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<i64>,
    /// why it did not start
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trouble: Option<Trouble>,
    /// it is on its way to the printer
    #[serde(default)]
    pub going: bool,
    /// this browser put it there: only then it may start, move or remove it
    #[serde(default)]
    pub mine: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Queue {
    pub waiting: Vec<Waiting>,
    /// the station's owner allows starts at a set time
    #[serde(default)]
    pub times: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Request {
    /// Who is there, and which printers. News of them follows by itself.
    Hello,
    Print(Order),
    /// Forgets a file that is on its way. A print that runs is stopped with `Stop`.
    Cancel {
        job: u64,
    },
    Pause {
        printer: String,
    },
    Resume {
        printer: String,
    },
    Stop {
        printer: String,
    },
    /// What is on the plate; comes as [`News::Plate`]. Only when the printer `can` skip, and only for this browser's print.
    Parts {
        printer: String,
    },
    /// Leaves these parts out while the rest goes on. What the printer says to it comes as [`News::Skipped`].
    Skip {
        printer: String,
        parts: Vec<String>,
    },
    /// What waits. From then on [`News::Queue`] tells every change.
    Queue,
    /// Starts one that waits. Only after the person has said that the plate is empty.
    Start(Start),
    /// `to` counts from 0 in the whole queue.
    Move {
        id: String,
        to: usize,
    },
    Remove {
        id: String,
    },
    /// It starts by itself then; without `at` it does not any more. Only after the person has said that the plate is empty and
    /// stays so.
    Time {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<i64>,
        /// the printer and the slots that were chosen for it
        #[serde(default, skip_serializing_if = "Option::is_none")]
        with: Option<Start>,
    },
    /// What lies on the printer; comes as [`News::Records`]. Only while the station lets web pages control the printers: the names are somebody's own.
    Records {
        printer: String,
    },
    /// How high the plate is; comes as [`News::Mesh`]. Only when the printer `can` tell. `name`: a saved measurement.
    Mesh {
        printer: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
    },
    /// The greeting of this page's player for the camera of the printer (WebRTC); the answer comes as [`News::Camera`]. The pictures then
    /// go from the printer straight to the browser. Only when somebody has switched the cameras on at the station.
    Camera {
        printer: String,
        sdp: String,
    },
    /// The light in the printer, for its camera.
    Light {
        printer: String,
        on: bool,
    },
    /// Something a person does to the printer by hand: `order` is `{"action": …}` as `printers.act` takes it, or `cool`, `touch` or `clock`. The
    /// answer comes as [`News::Hand`]. Only for a printer that tells [`Printer::hands`].
    ///
    /// `at`: how late it is for the page, in milliseconds, by two clocks: its running time and the time of day. `clock` only tells that; what comes much
    /// later than that lets expect was on its way for too long, and is not carried out.
    Hand {
        printer: String,
        order: serde_json::Value,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<[f64; 2]>,
    },
    /// Which spool hangs in a slot; the answer comes as [`News::Filled`]. Only when the printer `can` `fill`: an older station ends the
    /// connection.
    Fill {
        printer: String,
        slot: String,
        what: Fill,
    },
    /// The prints this browser has started, and how they went. From then on [`News::Print`] tells every change.
    Prints,
    /// Tells the station's Spoolman what is owed and asks for its list; everything comes as [`News::Spools`]. Only when
    /// [`Welcome::spools`] says that there is one.
    Spools {
        #[serde(default)]
        owed: Vec<Owed>,
        /// The page was loaded again: what it was told and did not confirm is told once more.
        #[serde(default)]
        fresh: bool,
    },
    /// The page has written down what [`Spools::Told`] said.
    Heard {
        spool: String,
        grams: f64,
    },
    /// This browser wants to be forgotten.
    Forget,
}

/// What a spool was used and Spoolman does not know yet; less than nothing was given back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Owed {
    /// the page's name for the spool, and its number in Spoolman
    pub spool: String,
    pub spoolman: i64,
    pub grams: f64,
    /// somebody weighed it or typed what is left
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set: Option<bool>,
    /// when it was written into Spoolman: a number alone may be given again
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub registered: Option<String>,
}

impl From<Owed> for crate::spoolman::Owed {
    fn from(o: Owed) -> Self {
        Self { spool: o.spool, number: o.spoolman, grams: o.grams, set: o.set, registered: o.registered }
    }
}

/// What Spoolman says, one after the other; `Done` or `Trouble` is the last.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Spools {
    /// it knows these grams now
    Told {
        spool: String,
        grams: f64,
    },
    /// there is no such spool any more
    Gone {
        spool: String,
        grams: f64,
    },
    Refused {
        spool: String,
        trouble: Trouble,
    },
    /// a part of the list, as Spoolman writes it, archived ones too
    List(Vec<serde_json::Value>),
    Done {
        currency: String,
    },
    Trouble(Trouble),
}

/// A print this browser has started on a printer of the station.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Print {
    /// 32 hex digits, the same everywhere
    pub mark: String,
    /// seconds since 1970
    pub at: i64,
    pub name: String,
    /// `station` or `queue`
    pub how: String,
    /// the printer's name, and what it is
    pub printer: String,
    #[serde(default)]
    pub model: String,
    /// `printing`, then `good failed stopped unknown`
    pub state: String,
    /// how far it was, 0 to 1
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<f64>,
    /// names of the parts that were left out, and how far the print was then
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skipped: Vec<(String, Option<f64>)>,
    /// `moonraker` or `station`: that one tells Spoolman what was used, so the page must not
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reported_by: String,
    /// out of the print file: `seconds`, `nozzle`, `parts`, `filaments`
    #[serde(default)]
    pub facts: serde_json::Value,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Asked {
    pub n: u64,
    #[serde(flatten)]
    pub what: Request,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Welcome {
    /// the station's name
    pub name: String,
    pub printers: Vec<Printer>,
    /// this browser's jobs of the last hour, for a page that was loaded again
    #[serde(default)]
    pub jobs: Vec<Job>,
    /// the largest file it takes, in bytes
    pub largest: u64,
    /// the station keeps a queue
    #[serde(default)]
    pub queue: bool,
    /// it can tell about this browser's prints
    #[serde(default)]
    pub prints: bool,
    /// it knows where the person's Spoolman is
    #[serde(default)]
    pub spools: bool,
    /// OneSlicer's own version there, `0.17.0`. Empty: it is 0.16 or older, and knows nothing of [`Printer::hands`].
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub version: String,
}

/// Where a file is on its way from the page to the plate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    /// from the page to the station; `percent` counts
    Taking,
    /// the station looks at the file
    Checking,
    /// somebody has to tap "Print" on the station
    Asking,
    /// from the station to the printer; `percent` counts
    Sending,
    /// the printer has it and is told to start
    Starting,
    /// the end: it prints
    Started,
    /// the end: the file is on the printer
    Stored,
    /// the end: it waits in the queue
    Queued,
    /// the end
    Canceled,
    /// the end, see `trouble`
    Failed,
}

impl Stage {
    pub fn is_end(self) -> bool {
        matches!(self, Self::Started | Self::Stored | Self::Queued | Self::Canceled | Self::Failed)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Job {
    pub job: u64,
    pub printer: String,
    pub name: String,
    pub stage: Stage,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub percent: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trouble: Option<Trouble>,
}

/// The answer to the request with the same number.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Welcome(Welcome),
    /// the file may come
    Job(Job),
    Queue(Queue),
    Prints(Vec<Print>),
    Done,
    No(Trouble),
}

/// What the station says by itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum News {
    /// all of them, whenever something has changed, at most once a second
    Printers(Vec<Printer>),
    Job(Job),
    /// so much of the file has arrived
    Taken {
        job: u64,
        bytes: u64,
    },
    /// the answer to [`Request::Parts`]
    Plate(Plate),
    /// the printer's word to [`Request::Skip`]
    Skipped {
        printer: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        trouble: Option<Trouble>,
    },
    /// something in the queue has changed
    Queue(Queue),
    Print(Print),
    Spools(Spools),
    /// the answer to [`Request::Records`]: `files`, `prints` and `films`, each the newest first or null
    Records {
        printer: String,
        records: serde_json::Value,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        trouble: Option<Trouble>,
    },
    /// the answer to [`Request::Mesh`]: what [`crate::mesh::Mesh`] reads, and the plate
    Mesh {
        printer: String,
        #[serde(default)]
        mesh: serde_json::Value,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        area: Option<[f64; 4]>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        trouble: Option<Trouble>,
    },
    /// the answer to [`Request::Camera`]
    Camera {
        printer: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        sdp: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        trouble: Option<Trouble>,
    },
    /// the printer's word to [`Request::Hand`]
    Hand {
        printer: String,
        action: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        trouble: Option<Trouble>,
    },
    /// the answer to [`Request::Fill`]
    Filled {
        printer: String,
        slot: String,
        is: Filled,
    },
    /// the station is being switched off
    Bye,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Reply {
    To { n: u64, is: Outcome },
    News(News),
}

/// A name a person gave or a browser made up: one short line.
pub fn tidy(text: &str, most: usize) -> String {
    let clean: String = text.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).filter(|c| !c.is_control() && !hidden(*c)).collect();
    let words: Vec<_> = clean.split(' ').filter(|w| !w.is_empty()).collect();
    words.join(" ").chars().take(most).collect::<String>().trim().to_owned()
}

/// Turns text around or cannot be seen.
fn hidden(c: char) -> bool {
    matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_read_as_written() {
        let order = r##"{"n":3,"do":"print","printer":"p1","name":"box.gcode","size":12,"start":true,"filaments":[{"material":"PLA","color":"#ff0000","slot":"1-0"}]}"##;
        let asked: Asked = serde_json::from_str(order).unwrap();
        assert!(
            matches!(&asked.what, Request::Print(o) if o.size == 12 && o.filaments[0].slot.as_deref() == Some("1-0") && !o.other_model)
        );
        assert_eq!(serde_json::to_string(&asked).unwrap(), order.replace("}]}", "}],\"other_model\":false}"));
        assert_eq!(serde_json::from_str::<Asked>(r#"{"n":1,"do":"hello"}"#).unwrap().what, Request::Hello);
        // a station of 0.16 greets without its version
        let old: Welcome = serde_json::from_str(r#"{"name":"Shed","printers":[],"largest":9}"#).unwrap();
        assert!(old.version.is_empty() && !serde_json::to_string(&old).unwrap().contains("version"));
        for bad in ["", "{}", r#"{"n":1,"do":"format"}"#, r#"{"n":-1,"do":"hello"}"#, r#"{"n":1,"do":"print","printer":"x"}"#] {
            assert!(serde_json::from_str::<Asked>(bad).is_err(), "{bad}");
        }
        let replies = [
            Reply::To { n: 1, is: Outcome::Done },
            Reply::To { n: 2, is: Outcome::No(Refusal::Unknown.into()) },
            Reply::News(News::Taken { job: 1, bytes: 5 }),
            Reply::News(News::Bye),
        ];
        for r in replies {
            assert_eq!(serde_json::from_str::<Reply>(&serde_json::to_string(&r).unwrap()).unwrap(), r);
        }
    }

    #[test]
    fn only_addresses_at_home() {
        let good = |t: &str| place(t).ok().map(|(h, p)| format!("{h}:{p}"));
        assert_eq!(good(" 192.168.1.20 ").as_deref(), Some("192.168.1.20:47800"));
        assert_eq!(good("http://10.0.0.7:80/").as_deref(), Some("10.0.0.7:80"));
        assert_eq!(good("Workshop.local:47801").as_deref(), Some("workshop.local:47801"));
        assert_eq!(good("fe80::1").as_deref(), Some("[fe80::1]:47800"));
        assert_eq!(good("[fd00::1]:5").as_deref(), Some("[fd00::1]:5"));
        assert_eq!(good("localhost").as_deref(), Some("localhost:47800"));
        for bad in [
            "",
            "8.8.8.8",
            "example.com",
            "192.168.1.20:0",
            "192.168.1.20:99999",
            "192.168.1",
            "192.168.1.20@example.com",
            "192.168.1.20/x",
            "a b.local",
            ".local",
            "evil.com/.local",
            "2001:db8::1",
            "::ffff:8.8.8.8",
            "172.32.0.1",
            "0.0.0.0",
            "local",
            "https://192.168.1.20",
        ] {
            assert_eq!(good(bad), None, "{bad}");
        }
    }

    #[test]
    fn origins() {
        for (page, want) in [
            ("https://example.org/app/", "https://example.org"),
            ("https://example.org", "https://example.org"),
            (" HTTPS://Example.ORG:443/App#x ", "https://example.org"),
            ("https://some-one.example.org:8443/?a", "https://some-one.example.org:8443"),
            ("http://localhost:8080/app/", "http://localhost:8080"),
        ] {
            assert_eq!(origin(page).as_deref(), Some(want), "{page}");
        }
        for bad in [
            "",
            "example.org",
            "http://example.org/app/",
            "http://localhost.example.org",
            "https://",
            "https:///app",
            "https://a@example.org",
            "https://*.example.org",
            "https://example..org",
            "https://example.org:x",
            "https://example.org:+443",
            "https://example.org https://other.example",
            "file:///app",
            "null",
        ] {
            assert_eq!(origin(bad), None, "{bad}");
        }
    }

    #[test]
    fn invitations() {
        let link = invitation("https://page.example/app/#old", "192.168.1.20:47801", "012345");
        assert_eq!(link, "https://page.example/app/#station=192.168.1.20:47801&code=012345");
        let fragment = link.split_once('#').unwrap().1;
        assert_eq!(read_invitation(fragment), Some(("192.168.1.20:47801".into(), "012345".into())));
        for bad in [
            "",
            "station=192.168.1.20",
            "station=evil.example&code=123456",
            "station=192.168.1.20&code=12345",
            "station=192.168.1.20&code=12345x",
        ] {
            assert_eq!(read_invitation(bad), None, "{bad}");
        }
    }

    #[test]
    fn models() {
        for (sliced, model) in
            [("Creality K1C_CFS-C", "K1C"), ("Bambu Lab A1 mini", "A1 mini"), ("Creality K2", "F021"), ("K2", "k2"), ("", "A1")]
        {
            assert!(fits(sliced, model), "{sliced} {model}");
        }
        for (sliced, model) in
            [("Bambu Lab A1 mini", "A1"), ("Bambu Lab A1", "A1 mini"), ("Creality K2 Plus", "Plus K2"), ("Creality XK2", "K2")]
        {
            assert!(!fits(sliced, model), "{sliced} {model}");
        }
    }

    #[test]
    fn slots_for_the_filaments() {
        let slot = |id: &str, material: &str, color: &str| Slot {
            id: id.into(),
            material: material.into(),
            color: color.into(),
            external: id == "out",
            filled: Some(!material.is_empty()),
            ..Slot::default()
        };
        let want = |material: &str, color: &str| Filament { material: material.into(), color: color.into(), slot: None };
        let slots = [
            slot("out", "PLA", "#FF0000"),
            slot("1", "PLA", "#0000FF"),
            slot("2", "Hyper PLA", "#EE1010"),
            slot("3", "PETG", "#FF0000"),
            slot("4", "", "#FF0000"),
        ];
        let ids = |f: &[Filament], used: &[bool]| {
            propose(f, used, &slots).into_iter().map(|s| s.unwrap_or("-".into())).collect::<Vec<_>>().join(" ")
        };
        assert_eq!(ids(&[want("PLA", "#FF0000")], &[true]), "out");
        assert_eq!(ids(&[want("PLA", "#FF0000"), want("PLA", "#0000F0")], &[true, true]), "2 1", "the spool holder feeds only one");
        assert_eq!(ids(&[want("PLA", "#FF0000"), want("PLA", "#0000F0")], &[false, true]), "- 1");
        assert_eq!(ids(&[want("ABS", "#FF0000"), want("PETG", "")], &[true, true]), "- 3");
        assert_eq!(ids(&[want("PLA", "")], &[]), "-");
    }

    #[test]
    fn the_spool_in_a_slot_says_which_setting() {
        let mut slot = Slot { material: "PLA".into(), name: "Generic PLA".into(), ..Slot::default() };
        let (on, off) = ([("Generic PLA @K2", "PLA")], [("PolyTerra PLA @K2", "PLA")]);
        assert_eq!(preset_of_all(&slot, &on, &off), Some(Ok(0)));
        slot.mine = Some(Hung { name: "PolyTerra PLA".into(), material: "PLA".into(), preset: "PolyTerra PLA @K2".into(), ..Hung::default() });
        assert_eq!(preset_of_all(&slot, &on, &off), Some(Err(0)));
        assert_eq!(preset_of_all(&slot, &off, &on), Some(Ok(0)));
        // kept with the setting for another printer: then its name counts
        slot.mine.as_mut().unwrap().preset = "PolyTerra PLA @X1C".into();
        assert_eq!(preset_of_all(&slot, &on, &off), Some(Err(0)));
        assert_eq!(preset_of_all(&slot, &on, &[]), Some(Ok(0)));
    }

    #[test]
    fn what_is_said_about_the_slots() {
        let slot = |id: &str, material: &str, color: &str, percent: Option<f64>| Slot {
            id: id.into(),
            label: id.into(),
            material: material.into(),
            color: color.into(),
            percent,
            filled: Some(true),
            ..Slot::default()
        };
        let mut p: Printer = serde_json::from_str(
            r#"{"id":"p1","name":"K2","model":"K2 Plus","family":"creality","takes":"gcode","online":true,"state":"idle"}"#,
        )
        .unwrap();
        p.slots = vec![slot("1A", "PLA", "#FF0000", Some(3.0)), slot("1B", "PETG", "#FF0000", None), slot("1C", "PLA", "#FF0000", None)];
        let red = [Filament { material: "PLA".into(), color: "#FF0000".into(), slot: None }];
        let say = |p: &Printer, slot: Option<&str>| {
            let words = check(&red, &[true], &[40.0], p, &[slot.map(str::to_owned)]);
            words[0].iter().map(|w| w.text.clone()).collect::<Vec<_>>().join(" | ")
        };
        assert_eq!(say(&p, Some("1B")), "Slot 1B has PETG, the plate wants PLA.");
        assert_eq!(say(&p, Some("gone")), "Choose a slot.");
        assert_eq!(say(&p, Some("1A")), "Slot 1A may run out: 40 g needed, about 30 g left. Slot 1C has the same.");
        p.refill = Some(true);
        assert!(say(&p, Some("1A")).ends_with("The printer then goes on with slot 1C, which has the same."));
    }

    #[test]
    fn names_are_one_short_line() {
        assert_eq!(tidy("  Chrome \n on\tWindows\u{202e} \0", 40), "Chrome on Windows");
        assert_eq!(tidy(&"ü".repeat(100), 5), "üüüüü");
    }
}
