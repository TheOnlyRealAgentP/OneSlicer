//! Finding printers in the local network. Only runs when a person asked for it, and ends by itself.

pub mod dns;
pub mod mdns;
pub mod probe;
pub mod udp;

use crate::family::bambu;
use crate::json::{self, Look};
use crate::model::{Family, Need};
use crate::net::Net;
use crate::net::stop::Stop;
use crate::net::url::host_text;
use mdns::Notes;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddrV4, UdpSocket};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

/// Where questions to everybody go and where announcements come in. Tests put their own places here.
#[derive(Clone, Debug)]
pub struct Places {
    pub mdns: SocketAddrV4,
    /// Addresses that reach everybody. Empty: all networks of this device.
    pub everybody: Vec<Ipv4Addr>,
    /// Bambu Lab printers announce themselves here every few seconds.
    pub bambu: u16,
    pub elegoo_cc: u16,
    pub elegoo_cc2: u16,
    pub flashforge: u16,
    pub flashforge_group: SocketAddrV4,
}

impl Default for Places {
    fn default() -> Self {
        Self {
            mdns: SocketAddrV4::new(mdns::GROUP, mdns::PORT),
            everybody: Vec::new(),
            bambu: 2021,
            elegoo_cc: 3000,
            elegoo_cc2: 52700,
            flashforge: 48899,
            flashforge_group: SocketAddrV4::new(Ipv4Addr::new(225, 0, 0, 9), 19000),
        }
    }
}

/// A printer that answered.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub family: Family,
    pub name: String,
    pub model: String,
    pub serial: String,
    /// The way a person would type it.
    pub address: String,
    pub firmware: String,
    /// What has to be done at the printer first, if anything.
    pub note: String,
}

impl Found {
    fn new(family: Family, address: impl Into<String>) -> Self {
        Self {
            family,
            name: String::new(),
            model: String::new(),
            serial: String::new(),
            address: address.into(),
            firmware: String::new(),
            note: String::new(),
        }
    }

    /// The same printer has the same key, whatever its address is today.
    pub fn key(&self) -> String {
        let what = if self.serial.is_empty() { &self.address } else { &self.serial };
        format!("{}:{}", self.family.name(), what.to_lowercase())
    }

    pub fn json(&self) -> Value {
        let mut out = self.family.json();
        for (key, value) in [
            ("id", &self.key()),
            ("name", if self.name.is_empty() { &self.model } else { &self.name }),
            ("model", &self.model),
            ("serial", &self.serial),
            ("address", &self.address),
            ("firmware", &self.firmware),
            ("note", &self.note),
        ] {
            out[key] = json!(value);
        }
        // what is known does not have to be typed in
        if !self.serial.is_empty() {
            for list in ["needs", "may_need"] {
                let rest: Vec<Value> = out.list(list).iter().filter(|n| n.as_str() != Some(Need::Serial.name())).cloned().collect();
                out[list] = Value::Array(rest);
            }
        }
        out
    }
}

fn address(ip: IpAddr, port: u16, usual: u16) -> String {
    let host = host_text(&ip.to_string());
    if port == usual || port == 0 { host } else { format!("{host}:{port}") }
}

const KINDS: [&str; 6] = [
    "_octoprint._tcp.local",
    "_moonraker._tcp.local",
    "_prusalink._tcp.local",
    "_http._tcp.local",
    // Creality printers only show up in the list of all services
    "_services._dns-sd._udp.local",
    "_duet_discovery._tcp.local",
];

/// Printers among the services that were heard of.
fn from_notes(notes: &Notes) -> Vec<Found> {
    let mut out = Vec::new();
    let mut add = |family: Family, service: &mdns::Service, usual: u16| {
        let mut found = Found::new(family, address(service.ips[0], service.port, usual));
        found.name = json::clean(service.name.first());
        found.firmware = json::clean(service.get("version").unwrap_or_default());
        found.serial = json::clean(service.get("uuid").unwrap_or_default());
        out.push(found);
    };
    for service in notes.services("_octoprint._tcp.local") {
        let prusa = service.name.first().starts_with("PrusaLink");
        add(if prusa { Family::PrusaLink } else { Family::OctoPrint }, &service, 80);
    }
    for service in notes.services("_moonraker._tcp.local") {
        add(Family::Moonraker, &service, 7125);
    }
    for service in notes.services("_prusalink._tcp.local") {
        add(Family::PrusaLink, &service, 80);
    }
    for service in notes.services("_http._tcp.local") {
        let product = service.get("product").unwrap_or_default().to_lowercase();
        if product.starts_with("duet") || product.starts_with("reprapfirmware") {
            add(Family::Duet, &service, 80);
        }
    }
    for (name, ips) in notes.loose.values() {
        let word = name.first().trim_start_matches('_');
        let lower = word.to_lowercase();
        let family = if lower.starts_with("cxswbox") {
            Family::CrealityBox
        } else if lower.starts_with("creality00") {
            // the Sonic Pad; its name goes on with the number of the port
            let port = lower.get(10..14).and_then(|p| p.parse::<u16>().ok()).unwrap_or(7125);
            for ip in ips {
                let mut found = Found::new(Family::Moonraker, address(*ip, port, 7125));
                found.name = "Creality Sonic Pad".into();
                out.push(found);
            }
            continue;
        } else if lower.contains("creality") {
            Family::Creality
        } else {
            continue;
        };
        for ip in ips {
            let mut found = Found::new(family, address(*ip, 0, 0));
            found.name = json::clean(word.trim_end_matches(['-', '_']));
            found.serial = json::clean(word.split_once('-').map_or("", |(_, id)| id));
            out.push(found);
        }
    }
    out
}

/// An announcement of a Bambu Lab printer: headers like HTTP.
pub fn from_bambu(text: &str, from: IpAddr) -> Option<Found> {
    let head = |name: &str| {
        text.lines()
            .take(60)
            .find_map(|line| line.split_once(':').filter(|(key, _)| key.trim().eq_ignore_ascii_case(name)).map(|(_, value)| value.trim()))
    };
    if !head("NT")?.contains("bambulab-com:device:3dprinter") {
        return None;
    }
    let ip = head("Location").and_then(|l| l.parse::<IpAddr>().ok()).unwrap_or(from);
    let mut found = Found::new(Family::Bambu, address(ip, 0, 0));
    found.serial = json::clean(head("USN")?);
    found.name = json::clean(head("DevName.bambu.com").unwrap_or_default());
    let code = head("DevModel.bambu.com").unwrap_or_default();
    found.model = bambu::Model::find(code).map_or_else(|| json::clean(code), |m| m.name.to_owned());
    found.firmware = json::clean(head("DevVersion.bambu.com").unwrap_or_default());
    if head("DevConnect.bambu.com").is_some_and(|c| c != "lan") {
        found.note = "On the printer open the network settings, switch on LAN Only Mode and then Developer Mode.".into();
    }
    (!found.serial.is_empty()).then_some(found)
}

/// The answer of a Centauri Carbon. Resin printers of the maker answer in the same way and are left out.
pub fn from_elegoo_cc(bytes: &[u8], from: IpAddr) -> Option<Found> {
    let value = json::parse(bytes).ok()?;
    let data = value.at("Data");
    let model = data.text("MachineName")?;
    if !model.to_lowercase().contains("centauri") {
        return None;
    }
    let ip = data.raw("MainboardIP").and_then(|ip| ip.parse().ok()).unwrap_or(from);
    let mut found = Found::new(Family::ElegooCc, address(ip, 0, 0));
    found.model = model;
    found.name = data.text("Name").unwrap_or_default();
    found.serial = data.text("MainboardID").unwrap_or_default();
    found.firmware = data.text("FirmwareVersion").unwrap_or_default();
    Some(found)
}

pub fn from_elegoo_cc2(bytes: &[u8], from: IpAddr) -> Option<Found> {
    let value = json::parse(bytes).ok()?;
    let result = value.at("result");
    let mut found = Found::new(Family::ElegooCc2, address(from, 0, 0));
    found.serial = result.text("sn")?;
    found.model = result.text("machine_model").unwrap_or_else(|| "Centauri Carbon 2".into());
    found.name = result.text("host_name").unwrap_or_default();
    if result.int("lan_status") == Some(0) {
        found.note = "On the printer open Settings, Network and switch on LAN Only Mode.".into();
    }
    Some(found)
}

/// The answer of a newer Flashforge printer: a packet with fixed places.
pub fn from_flashforge(bytes: &[u8], from: IpAddr) -> Option<Found> {
    // the packets of the older, unsupported printers have 140 bytes
    let text = |at: usize, size: usize| {
        let part = bytes.get(at..bytes.len().min(at + size))?;
        let end = part.iter().position(|b| *b == 0).unwrap_or(part.len());
        Some(json::clean(&String::from_utf8_lossy(&part[..end])))
    };
    let number = |at: usize| bytes.get(at..at + 2).map(|b| u16::from_be_bytes([b[0], b[1]]));
    if bytes.len() < 196 {
        return None;
    }
    let mut found = Found::new(Family::Flashforge, address(from, 0, 0));
    found.name = text(0, 128)?;
    found.serial = text(0x92, 128).filter(|s| !s.is_empty())?;
    found.model = match number(0x88)? {
        0x23 => "Adventurer 5M".into(),
        0x24 => "Adventurer 5M Pro".into(),
        0x26 => "AD5X".into(),
        _ => found.name.clone(),
    };
    if bytes.get(0x90) == Some(&1) {
        found.note = "On the printer open the network settings and switch on LAN-only mode.".into();
    }
    Some(found)
}

/// Collects answers and passes on what is new or better than before.
struct Basket<'a> {
    known: Mutex<BTreeMap<String, Found>>,
    tell: &'a (dyn Fn(&Found) + Sync),
}

const FOUND_MAX: usize = 256;

impl Basket<'_> {
    fn put(&self, found: Found) {
        if !Family::ALL.contains(&found.family) {
            return;
        }
        let mut known = self.known.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        // one printer often answers in several ways; the sort is what makes the difference
        let same =
            known.values().find(|k| k.family == found.family && (k.key() == found.key() || k.address == found.address)).map(Found::key);
        let better = match same.as_ref().and_then(|key| known.get(key)) {
            Some(old) => {
                let mut new = old.clone();
                let fields = [
                    (&mut new.name, &found.name),
                    (&mut new.model, &found.model),
                    (&mut new.serial, &found.serial),
                    (&mut new.firmware, &found.firmware),
                    (&mut new.address, &found.address),
                ];
                for (field, value) in fields {
                    if field.is_empty() || (!value.is_empty() && old.serial == found.serial) {
                        field.clone_from(value);
                    }
                }
                new.note = found.note;
                if new == *old {
                    return;
                }
                new
            }
            None if known.len() >= FOUND_MAX => return,
            None => found,
        };
        if let Some(key) = same {
            known.remove(&key);
        }
        (self.tell)(&better);
        known.insert(better.key(), better);
    }
}

/// Looks around for `time` and tells about every printer as soon as it answers, and again when more is known about it.
pub fn scan(places: &Places, net: &Net, time: Duration, tell: &(dyn Fn(&Found) + Sync)) {
    let basket = Basket { known: Mutex::new(BTreeMap::new()), tell };
    let stop = &net.stop;
    thread::scope(|scope| {
        let basket = &basket;
        scope.spawn(move || {
            let mut asked = Vec::new();
            mdns::search(places, &KINDS, time, stop, |notes| {
                for found in from_notes(notes) {
                    if found.family == Family::Creality && !asked.contains(&found.address) && asked.len() < 32 {
                        // the announcement has no model in it
                        asked.push(found.address.clone());
                        let found = found.clone();
                        scope.spawn(move || {
                            if let Some(model) = crate::family::creality::describe(&found.address, net) {
                                basket.put(Found { model, ..found });
                            }
                        });
                    }
                    basket.put(found);
                }
            });
        });
        scope.spawn(move || listen_for_bambu(places, time, stop, basket));
        // only Elegoo and Flashforge printers have to be asked this way
        if cfg!(feature = "later") {
            scope.spawn(move || ask_everybody(places, time, stop, basket));
        }
    });
}

fn listen_for_bambu(places: &Places, time: Duration, stop: &Stop, basket: &Basket<'_>) {
    let Ok(socket) = mdns::socket(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, places.bambu)) else { return };
    let _ = socket.set_read_timeout(Some(Duration::from_millis(100)));
    let mut packet = [0; 4096];
    let end = Instant::now() + time;
    while Instant::now() < end && !stop.is_stopped() {
        if let Ok((size, from)) = socket.recv_from(&mut packet)
            && let Some(found) = from_bambu(&String::from_utf8_lossy(&packet[..size]), from.ip())
        {
            basket.put(found);
        }
    }
}

type Reader = fn(&[u8], IpAddr) -> Option<Found>;

fn ask_everybody(places: &Places, time: Duration, stop: &Stop, basket: &Basket<'_>) {
    let everybody = if places.everybody.is_empty() { mdns::broadcasts() } else { places.everybody.clone() };
    let questions: [(&[u8], u16, Reader); 3] = [
        (b"M99999", places.elegoo_cc, from_elegoo_cc),
        (br#"{"id":0,"method":7000}"#, places.elegoo_cc2, from_elegoo_cc2),
        (b"who", places.flashforge, from_flashforge),
    ];
    let open = |port| {
        mdns::socket(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port)).inspect(|s| drop(s.set_read_timeout(Some(Duration::from_millis(40)))))
    };
    let sockets: Vec<Option<UdpSocket>> = questions.iter().map(|_| open(0).ok()).collect();
    let start = Instant::now();
    let mut rounds = [0, 1000, 3000, 6000].iter().map(|ms| start + Duration::from_millis(*ms)).peekable();
    let mut packet = [0; 4096];
    while start.elapsed() < time && !stop.is_stopped() {
        let ask = rounds.next_if(|at| *at <= Instant::now()).is_some();
        for ((question, port, read), socket) in questions.iter().zip(&sockets) {
            let Some(socket) = socket else { continue };
            if ask {
                for ip in &everybody {
                    let _ = socket.send_to(question, SocketAddrV4::new(*ip, *port));
                }
                if *port == places.flashforge {
                    let _ = socket.send_to(question, places.flashforge_group);
                }
            }
            while let Ok((size, from)) = socket.recv_from(&mut packet) {
                if let Some(found) = read(&packet[..size], from.ip()) {
                    basket.put(found);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::dns::{Data, Name, Record};
    use super::*;
    use proptest::prelude::*;

    const FROM: IpAddr = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 9));

    #[test]
    fn an_announcement_of_an_a1() {
        let text = "NOTIFY * HTTP/1.1\r\nHOST: 239.255.255.250:1990\r\nServer: UPnP/1.0\r\nLocation: 192.0.2.30\r\nNT: urn:bambulab-com:device:3dprinter:1\r\nUSN: 03919A000000000\r\nDevModel.bambu.com: N2S\r\nDevName.bambu.com: My A1\r\nDevConnect.bambu.com: cloud\r\nDevVersion.bambu.com: 01.05.00.00\r\n\r\n";
        let found = from_bambu(text, FROM).unwrap();
        assert_eq!(
            (found.address.as_str(), found.serial.as_str(), found.model.as_str(), found.name.as_str()),
            ("192.0.2.30", "03919A000000000", "A1", "My A1")
        );
        assert!(found.note.contains("Developer Mode"));
        assert!(from_bambu(&text.replace("cloud", "lan"), FROM).unwrap().note.is_empty());
        assert!(from_bambu("NOTIFY * HTTP/1.1\r\nNT: upnp:rootdevice\r\nUSN: x\r\n", FROM).is_none());
        let json = found.json();
        assert_eq!((&json["needs"], &json["may_need"], json["id"].as_str()), (&json!(["code"]), &json!([]), Some("bambu:03919a000000000")));
    }

    #[test]
    fn answers_of_elegoo_printers() {
        let one = |machine: &str| {
            format!(
                r#"{{"Id":"x","Data":{{"Name":"Mine","MachineName":"{machine}","MainboardIP":"192.0.2.4","MainboardID":"abcd","FirmwareVersion":"V1.1.25"}}}}"#
            )
        };
        let found = from_elegoo_cc(one("Centauri Carbon").as_bytes(), FROM).unwrap();
        assert_eq!((found.address.as_str(), found.serial.as_str(), found.firmware.as_str()), ("192.0.2.4", "abcd", "V1.1.25"));
        assert!(from_elegoo_cc(one("ELEGOO Saturn 4 Ultra").as_bytes(), FROM).is_none());
        let two =
            br#"{"id":0,"result":{"host_name":"CC2","machine_model":"Centauri Carbon 2","sn":"CC2ABC","token_status":0,"lan_status":0}}"#;
        let found = from_elegoo_cc2(two, FROM).unwrap();
        assert_eq!((found.serial.as_str(), found.note.contains("LAN Only Mode")), ("CC2ABC", true));
    }

    #[test]
    fn answers_of_flashforge_printers() {
        let mut packet = vec![0; 276];
        packet[..3].copy_from_slice(b"Fox");
        packet[0x88..0x8a].copy_from_slice(&[0, 0x26]);
        packet[0x92..0x98].copy_from_slice(b"SNABCD");
        let found = from_flashforge(&packet, FROM).unwrap();
        assert_eq!((found.name.as_str(), found.model.as_str(), found.serial.as_str(), found.note.as_str()), ("Fox", "AD5X", "SNABCD", ""));
        packet[0x90] = 1;
        assert!(!from_flashforge(&packet, FROM).unwrap().note.is_empty());
        assert!(from_flashforge(&packet[..140], FROM).is_none());
    }

    #[test]
    fn printers_among_the_services() {
        let mut notes = Notes::default();
        let mut add = |kind: &str, name: &str, port: u16, text: &[(&str, &str)]| {
            let full = Name([vec![name.to_owned()], kind.split('.').map(str::to_owned).collect()].concat());
            let text = text.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect();
            let datas = [Data::Srv { port, host: Name::new("h.local") }, Data::Txt(text)];
            notes.add(datas.map(|data| Record { name: full.clone(), data, ttl: 1 }).to_vec(), FROM);
        };
        add("_octoprint._tcp.local", "OctoPrint on pi", 80, &[("version", "1.10.0")]);
        add("_octoprint._tcp.local", "PrusaLink at mk3", 8080, &[]);
        add("_moonraker._tcp.local", "Moonraker @ voron", 7125, &[("uuid", "u1")]);
        add("_http._tcp.local", "duet", 80, &[("product", "DuetWiFi"), ("version", "3.5")]);
        add("_http._tcp.local", "Some web page", 80, &[]);
        for name in ["_Creality-ABC._udp.local", "_creality007126xx._udp.local", "_CXSWBox-12._udp.local", "_ipp._tcp.local"] {
            notes.add(vec![Record { name: Name::new("_services._dns-sd._udp.local"), data: Data::Ptr(Name::new(name)), ttl: 1 }], FROM);
        }
        // services without an A record are at the address that answered
        let ip = Record { name: Name::new("h.local"), data: Data::A(Ipv4Addr::new(192, 0, 2, 7)), ttl: 1 };
        notes.add(vec![ip], FROM);
        let mut found: Vec<_> = from_notes(&notes).into_iter().map(|f| (f.family.name(), f.address)).collect();
        found.sort();
        let want = [
            ("creality", "192.0.2.9"),
            ("creality_box", "192.0.2.9"),
            ("duet", "192.0.2.7"),
            ("moonraker", "192.0.2.7"),
            ("moonraker", "192.0.2.9:7126"),
            ("octoprint", "192.0.2.7"),
            ("prusalink", "192.0.2.7:8080"),
        ];
        assert_eq!(found, want.map(|(f, a)| (f, a.to_owned())));
    }

    #[test]
    fn a_printer_is_told_once_and_again_when_better() {
        let told = Mutex::new(Vec::new());
        let tell = |f: &Found| told.lock().unwrap().push(f.clone());
        let basket = Basket { known: Mutex::default(), tell: &tell };
        let mut found = Found::new(Family::Creality, "192.0.2.1");
        basket.put(found.clone());
        basket.put(found.clone());
        found.model = "K1C".into();
        basket.put(found.clone());
        basket.put(Found::new(Family::Creality, "192.0.2.1"));
        basket.put(Found::new(Family::Moonraker, "192.0.2.1"));
        let told = told.into_inner().unwrap();
        assert_eq!(
            told.iter().map(|f| (f.family.name(), f.model.as_str())).collect::<Vec<_>>(),
            [("creality", ""), ("creality", "K1C"), ("moonraker", "")]
        );
    }

    proptest! {
        #[test]
        fn any_answer_is_handled(bytes in proptest::collection::vec(any::<u8>(), 0..400), text in "(NT:|USN:|urn:bambulab-com:device:3dprinter|Location:|DevModel.bambu.com:|\r\n|:|[a-z0-9.]{1,9}){0,20}") {
            from_bambu(&text, FROM);
            from_elegoo_cc(&bytes, FROM);
            from_elegoo_cc2(&bytes, FROM);
            from_flashforge(&bytes, FROM);
        }
    }
}
