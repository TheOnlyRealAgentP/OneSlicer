//! Finds out what sort of printer is at one address a person typed in.

use super::{Found, udp};
use crate::error::{Error, Kind, Result};
use crate::family::bambu;
use crate::json::{self, Look};
use crate::model::Family;
use crate::net::http::{Http, Login};
use crate::net::tls::Trust;
use crate::net::url::Place;
use crate::net::{Limits, Net};
use serde_json::Value;
use std::collections::BTreeMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

/// Other doors than usual, by the names used in [`crate::model::Target::ports`], for tests.
pub type Doors = BTreeMap<String, u16>;

struct Asker<'a> {
    net: Net,
    place: &'a Place,
    doors: &'a Doors,
}

type Question = fn(&Asker<'_>) -> Option<Found>;

/// Everything that answers in a way we know, best guess first.
pub fn probe(net: &Net, place: &Place, doors: &Doors) -> Result<Vec<Found>> {
    let limits = Limits {
        connect: Duration::from_millis(2500).min(net.limits.connect),
        reply: Duration::from_secs(4).min(net.limits.reply),
        ..net.limits
    };
    // a look at the door must not teach us to trust anybody
    let asker = Asker { net: Net { trust: Trust::in_memory(), limits, ..net.clone() }, place, doors };
    // fails early and clearly for names that do not exist
    asker.net.resolve(&place.host, 80)?;
    let mut questions: Vec<Question> = vec![|a| a.creality(), |a| a.moonraker(), |a| a.bambu(), |a| a.octoprint_or_prusa()];
    if cfg!(feature = "later") {
        let more: [Question; 7] = [
            |a| a.duet(),
            |a| a.repetier(),
            |a| a.elegoo_cc(),
            |a| a.elegoo_cc2(),
            |a| a.flashforge(),
            |a| a.creality_box(),
            |a| a.esp3d(),
        ];
        questions.extend(more);
    }
    let found = Mutex::new(Vec::new());
    thread::scope(|scope| {
        for (rank, question) in questions.iter().enumerate() {
            let (asker, found) = (&asker, &found);
            scope.spawn(move || {
                // some of the answers belong to families that are not finished
                if let Some(one) = question(asker).filter(|one| Family::ALL.contains(&one.family)) {
                    found.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push((rank, one));
                }
            });
        }
    });
    net.stop.check()?;
    let mut found = found.into_inner().unwrap_or_else(std::sync::PoisonError::into_inner);
    found.sort_by_key(|(rank, _)| *rank);
    if found.is_empty() {
        return Err(Error::new(Kind::Unreachable)
            .say("No printer that this app knows answers at this address.")
            .hint("Check that the printer is switched on and that the address is right. If it is, choose the kind of printer yourself."));
    }
    Ok(found.into_iter().map(|(_, one)| one).collect())
}

impl Asker<'_> {
    fn port(&self, door: &str, usual: u16) -> u16 {
        self.doors.get(door).copied().unwrap_or(usual)
    }

    fn found(&self, family: Family) -> Found {
        Found::new(family, self.place.host_text())
    }

    fn page(&self, tls: bool, port: u16, path: &str) -> Option<(u16, crate::net::http::Reply)> {
        let place = Place { tls, host: self.place.host.clone(), port: Some(port), path: String::new() };
        let reply = Http::new(self.net.clone(), place, Login::None).get(path).max(1 << 20).send().ok()?;
        Some((reply.status, reply))
    }

    fn json(&self, port: u16, path: &str) -> Option<Value> {
        self.page(false, port, path).filter(|(status, _)| *status == 200)?.1.json().ok()
    }

    /// The doors of a web page: the one that was typed in, else the usual ones.
    fn web(&self, more: u16) -> Vec<u16> {
        match self.place.port {
            Some(port) => vec![port],
            None => vec![self.port("http", 80), more],
        }
    }

    fn ip(&self) -> IpAddr {
        let first = self.net.resolve(&self.place.host, 1).ok().and_then(|l| l.into_iter().next());
        first.map_or(IpAddr::from([0, 0, 0, 0]), |a| a.ip())
    }

    fn bambu(&self) -> Option<Found> {
        let conn = self.net.tls(&self.place.host, self.port("mqtt", 8883), None).ok()?;
        let serial = conn.certificate()?.name.to_uppercase();
        let looks_real = (12..=20).contains(&serial.len()) && serial.bytes().all(|b| b.is_ascii_alphanumeric());
        if !looks_real {
            return None;
        }
        let model = bambu::Model::by_serial(&serial).map(|m| m.name.to_owned()).unwrap_or_default();
        Some(Found { serial, model, ..self.found(Family::Bambu) })
    }

    fn creality(&self) -> Option<Found> {
        for (tls, port) in [(false, self.port("http", 80)), (true, self.port("https", 443))] {
            let facts = self.page(tls, port, "/info").filter(|(status, _)| *status == 200).and_then(|(_, reply)| reply.json().ok());
            if let Some(model) = facts.as_ref().and_then(|f| f.text("model")) {
                let model = crate::family::creality::model_name(&model);
                let serial = facts.and_then(|f| f.text("mac")).unwrap_or_default();
                return Some(Found { model, serial, ..self.found(Family::Creality) });
            }
        }
        None
    }

    fn moonraker(&self) -> Option<Found> {
        let ports = match self.place.port {
            Some(port) => vec![port],
            None => vec![self.port("moonraker", 7125), self.port("fluidd", 4408), self.port("http", 80)],
        };
        for port in ports {
            let Some((status, reply)) = self.page(self.place.tls, port, "/server/info") else { continue };
            let answer = reply.json().unwrap_or(Value::Null);
            let locked = status == 401 && answer.at("error").is_object();
            if locked || answer.at("result").has("klippy_state") {
                let mut found = self.found(Family::Moonraker);
                if port != 7125 {
                    found.address = Place { port: Some(port), path: String::new(), ..self.place.clone() }.text();
                }
                found.firmware = answer.text("result.moonraker_version").unwrap_or_default();
                return Some(found);
            }
        }
        None
    }

    fn octoprint_or_prusa(&self) -> Option<Found> {
        for port in self.web(self.port("octoprint", 5000)) {
            let Some((status, reply)) = self.page(self.place.tls, port, "/api/version") else { continue };
            let text = reply.json().ok().and_then(|v| v.text("text")).unwrap_or_default();
            let digest = reply.header("WWW-Authenticate").is_some_and(|w| w.to_lowercase().starts_with("digest"));
            let family = if text.starts_with("PrusaLink") || (status == 401 && digest) {
                Family::PrusaLink
            } else if text.contains("Moonraker") {
                // it answers here, too, but there is a better way to talk to it
                return None;
            } else if text.starts_with("OctoPrint") || (status == 403 && self.is_octoprint(port)) {
                Family::OctoPrint
            } else {
                continue;
            };
            let mut found = self.found(family);
            found.address = Place { port: Some(port), path: String::new(), ..self.place.clone() }.text();
            return Some(found);
        }
        None
    }

    /// Without a key OctoPrint only says no; its login page has its name on it.
    fn is_octoprint(&self, port: u16) -> bool {
        self.page(self.place.tls, port, "/login/").is_some_and(|(_, reply)| reply.text().contains("OctoPrint"))
    }

    fn duet(&self) -> Option<Found> {
        let port = self.place.port.unwrap_or(self.port("http", 80));
        let answer = self.json(port, "/rr_connect?password=reprap");
        if answer.as_ref().is_some_and(|a| a.has("err")) {
            let mut found = self.found(Family::Duet);
            found.model = answer.and_then(|a| a.text("boardType")).unwrap_or_default();
            let _ = self.page(false, port, "/rr_disconnect");
            return Some(found);
        }
        let model = self.json(port, "/machine/status")?;
        model.has("state.status").then(|| self.found(Family::Duet))
    }

    fn repetier(&self) -> Option<Found> {
        let port = self.place.port.unwrap_or(self.port("repetier", 3344));
        let facts = self.json(port, "/printer/info")?;
        let mut found = self.found(Family::Repetier);
        found.name = facts.text("name").unwrap_or_default();
        found.firmware = facts.text("version").unwrap_or_default();
        facts.raw("software").is_some_and(|s| s.contains("Repetier")).then_some(found)
    }

    fn elegoo_cc(&self) -> Option<Found> {
        let answer = udp::ask(&self.net, &self.place.host, self.port("elegoo_cc", 3000), b"M99999", Duration::from_secs(2))?;
        Some(Found { address: self.place.host_text(), ..super::from_elegoo_cc(&answer, self.ip())? })
    }

    fn elegoo_cc2(&self) -> Option<Found> {
        let answer =
            udp::ask(&self.net, &self.place.host, self.port("elegoo_cc2", 52700), br#"{"id":0,"method":7000}"#, Duration::from_secs(2))?;
        Some(Found { address: self.place.host_text(), ..super::from_elegoo_cc2(&answer, self.ip())? })
    }

    fn flashforge(&self) -> Option<Found> {
        let answer = udp::ask(&self.net, &self.place.host, self.port("flashforge", 48899), b"who", Duration::from_secs(2))?;
        Some(Found { address: self.place.host_text(), ..super::from_flashforge(&answer, self.ip())? })
    }

    fn creality_box(&self) -> Option<Found> {
        let facts = self.json(self.port("creality_box", 81), "/protocal.csp?fname=Info&opt=main&function=get")?;
        let model = json::clean(facts.raw("model")?);
        Some(Found { model, ..self.found(Family::CrealityBox) })
    }

    fn esp3d(&self) -> Option<Found> {
        let port = self.place.port.unwrap_or(self.port("http", 80));
        let (status, reply) = self.page(false, port, "/command?plain=%5BESP800%5D")?;
        let text = reply.text();
        (status == 200 && (text.contains("FW version") || text.contains("FWVersion"))).then(|| self.found(Family::Esp3d))
    }
}
