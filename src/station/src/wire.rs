//! What page and station say to each other.
//!
//! A message is one binary WebSocket message: a byte that names its sort, then its content. After pairing or opening, all
//! is [`SEALED`]; inside, the first byte says whether it is text ([`TEXT`], or [`MORE`] when it goes on) or a piece of the
//! file ([`FILE`]). Texts are JSON: a [`Request`] from the page, a [`Reply`] or [`News`] from the station.

use crate::crypt::{Id, Key};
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

/// An address that is only used inside a network, or this computer itself.
pub fn is_home(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(ip) => ip.is_private() || ip.is_loopback() || ip.is_link_local(),
        std::net::IpAddr::V6(ip) => match ip.to_ipv4_mapped() {
            Some(ip) => is_home(ip.into()),
            None => ip.is_loopback() || ip.segments()[0] & 0xfe00 == 0xfc00 || ip.segments()[0] & 0xffc0 == 0xfe80,
        },
    }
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
    /// `start pause stop level_bed timelapse slots`
    #[serde(default)]
    pub can: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub slots: Vec<Slot>,
    /// this browser started the running print, so it may pause and stop it
    #[serde(default)]
    pub mine: bool,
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
    /// the spool holder: feeds only a print with one filament
    #[serde(default)]
    pub external: bool,
    /// `None`: the printer does not say
    #[serde(default)]
    pub filled: Option<bool>,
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
        crate::pick::Offer { material: &s.material, color, loaded: s.filled == Some(true), external: s.external }
    }
    let used = |i: usize| used.get(i).copied().unwrap_or(false);
    let wanted: Vec<_> =
        filaments.iter().enumerate().map(|(i, f)| crate::pick::Wanted { material: &f.material, color: &f.color, used: used(i) }).collect();
    let offers: Vec<_> = slots.iter().map(offer).collect();
    crate::pick::pick(&wanted, &offers).into_iter().map(|place| place.map(|j| slots[j].id.clone())).collect()
}

/// "Creality K2 Plus" is a "K2 Plus". True when one of them is not known.
pub fn fits(sliced: &str, model: &str) -> bool {
    // "Creality K1C_CFS-C" is the K1C with a filament box
    let sliced = sliced.split("_CFS").next().unwrap_or_default().trim().to_lowercase();
    let model = model.trim().to_lowercase();
    // a code such as F021 is no name to compare
    let code = model.len() == 4 && model.starts_with(|c: char| c.is_ascii_alphabetic()) && model[1..].bytes().all(|b| b.is_ascii_digit());
    model.is_empty() || sliced.is_empty() || code || format!(" {sliced}").ends_with(&format!(" {model}"))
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
    /// This browser wants to be forgotten.
    Forget,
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
    /// the end
    Canceled,
    /// the end, see `trouble`
    Failed,
}

impl Stage {
    pub fn is_end(self) -> bool {
        matches!(self, Self::Started | Self::Stored | Self::Canceled | Self::Failed)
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
    fn names_are_one_short_line() {
        assert_eq!(tidy("  Chrome \n on\tWindows\u{202e} \0", 40), "Chrome on Windows");
        assert_eq!(tidy(&"ü".repeat(100), 5), "üüüüü");
    }
}
