//! Repetier-Server, a program that looks after one or more printers. It is asked every few seconds.

use super::{Link, LocalFile, Sent, Uploader, plain_letter, safe_name, wrong_sort};
use crate::camera::Camera;
use crate::error::{Error, Kind, Result};
use crate::json::Look;
use crate::model::{Action, CameraKind, Can, Heat, Info, Job, Options, State, Status, Target};
use crate::net::Net;
use crate::net::http::{Feed, Http, Login};
use crate::net::url::{self, query};
use serde_json::{Value, json};
use std::time::Duration;

const PORT: u16 = 3344;

pub struct Repetier {
    http: Http,
    /// The short name of the printer in addresses.
    slug: String,
    info: Info,
    status: Status,
    cameras: bool,
}

impl Repetier {
    pub fn open(target: &Target, net: &Net) -> Result<Self> {
        let mut place = target.address.clone();
        place.port = Some(place.port.unwrap_or_else(|| target.port("repetier", PORT)));
        let mut http = Http::new(net.clone(), place, Login::Header("X-Api-Key", target.login.key.clone()));
        let reply = http.get("/printer/info").unsigned().send()?;
        if let Some(place) = &reply.moved {
            http.place = place.clone();
        }
        let facts = reply.good().and_then(|r| r.json()).unwrap_or(Value::Null);
        if !facts.raw("software").is_some_and(|s| s.contains("Repetier")) {
            return Err(Error::new(Kind::WrongPrinter).say("Repetier-Server does not answer at this address."));
        }
        let web = http.place.text();
        let mut out = Self { http, slug: String::new(), info: Info { web, ..Info::default() }, status: Status::default(), cameras: false };
        let list = out.list()?;
        let one = choose(&list, &target.unit)?;
        out.slug = one.raw("slug").unwrap_or_default().to_owned();
        out.info.name = one.text("name").unwrap_or_else(|| out.slug.clone());
        out.info.model = "Repetier-Server".into();
        out.info.firmware = facts.text("version").unwrap_or_default();
        // not every key may read the settings
        if let Ok(config) = out.call("getPrinterConfig", json!({})) {
            out.cameras = !config.list("webcams").is_empty();
        }
        out.ask()?;
        Ok(out)
    }

    fn call(&self, what: &str, data: Value) -> Result<Value> {
        let path = format!("/printer/api/{}?{}", url::encode(&self.slug), query(&[("a", what), ("data", &data.to_string())]));
        let answer = self.http.get(&path).send()?.good()?.json()?;
        match answer.text("error") {
            Some(words) => Err(refusal(words)),
            None => Ok(answer),
        }
    }

    /// All printers with what they are doing.
    fn list(&self) -> Result<Vec<Value>> {
        let answer = self.call("listPrinter", json!({}))?;
        let list = if answer.is_array() { answer.list("") } else { answer.list("data") };
        Ok(list.to_vec())
    }

    fn ask(&mut self) -> Result<()> {
        let list = self.list()?;
        let one = choose(&list, &self.slug)?.clone();
        let states = self.call("stateList", json!({}))?;
        let details = states.key(&self.slug).clone();
        self.status = status(&one, &details);
        if self.cameras {
            self.status.camera = CameraKind::Pictures;
        }
        Ok(())
    }
}

fn refusal(words: String) -> Error {
    let lower = words.to_lowercase();
    if lower.contains("authorization") || lower.contains("permission") || lower.contains("api key") {
        return Error::new(Kind::Secret)
            .say("Repetier-Server did not accept the API key.")
            .hint("In Repetier-Server open the menu, Connectivity: the key is shown there.")
            .detail(words);
    }
    Error::new(Kind::Refused).detail(words)
}

fn choose<'a>(list: &'a [Value], wanted: &str) -> Result<&'a Value> {
    let fits = |p: &&Value| p.raw("slug") == Some(wanted) || p.raw("name") == Some(wanted);
    if wanted.is_empty() && list.len() == 1 {
        return Ok(&list[0]);
    }
    list.iter().find(fits).filter(|_| !wanted.is_empty()).ok_or_else(|| {
        let names: Vec<Value> = list.iter().take(100).map(|p| json!({"unit": p.raw("slug"), "name": p.text("name")})).collect();
        Error::new(Kind::Argument)
            .say("Repetier-Server looks after several printers.")
            .hint("Choose the one you want.")
            .extra(json!({"units": names}))
    })
}

/// The status in common words, from the list of printers and the details of this one.
fn status(one: &Value, details: &Value) -> Status {
    let mut out = Status::default();
    let name = one.raw("job").filter(|j| !j.is_empty() && *j != "none").unwrap_or_default();
    let percent = one.num("done");
    out.state = if one.flag("online") != Some(true) {
        State::Offline
    } else if name.is_empty() {
        State::Idle
    } else if one.flag("paused") == Some(true) {
        State::Paused
    } else if percent.unwrap_or(0.0) <= 0.0 {
        State::Preparing
    } else {
        State::Printing
    };
    if !name.is_empty() && out.state.has_job() {
        let mut job = Job::of(name);
        job.percent = percent;
        let done = one.num("printedTimeComp").filter(|t| *t >= 0.0);
        job.elapsed = done.map(|t| t as u64);
        job.left = one.num("printTime").zip(done).map(|(all, done)| (all - done).max(0.0) as u64);
        let count = |v: Option<i64>| v.and_then(|l| u32::try_from(l).ok()).filter(|l| *l > 0);
        job.layer = count(details.int("layer"));
        job.layers = count(one.int("ofLayer"));
        out.job = Some(job);
    }
    let heat = |v: &Value| Heat::new(v.num("tempRead"), v.num("tempSet"), None).known();
    out.nozzles = details.list("extruder").iter().take(16).filter_map(heat).collect();
    out.bed = details.list("heatedBeds").first().and_then(heat);
    out.chamber = details.list("heatedChambers").first().and_then(heat);
    out.speed = details.int("speedMultiply").and_then(|s| u16::try_from(s).ok()).filter(|s| *s > 0);
    out.can = vec![Can::Upload];
    if out.state != State::Offline {
        out.can.extend([Can::Start, Can::Pause, Can::Stop, Can::Nozzle, Can::Speed]);
        if out.bed.is_some() {
            out.can.push(Can::Bed);
        }
        if out.chamber.is_some() {
            out.can.push(Can::Chamber);
        }
    }
    out
}

impl Link for Repetier {
    fn info(&self) -> &Info {
        &self.info
    }

    fn status(&self) -> &Status {
        &self.status
    }

    fn step(&mut self) -> Result<Duration> {
        self.ask()?;
        Ok(self.http.net.limits.poll)
    }

    fn act(&mut self, action: &Action) -> Result<()> {
        let degrees = |d: f64| d.round() as i64;
        match action {
            Action::Pause => self.call("send", json!({"cmd": "@pause"}))?,
            Action::Resume => self.call("continueJob", json!({}))?,
            Action::Stop => self.call("stopJob", json!({}))?,
            Action::Start { file, .. } => {
                let models = self.call("listModels", json!({"group": "*"}))?;
                let same = |m: &&Value| m.raw("name").is_some_and(|n| n == file || n == crate::model::short_name(file));
                let id = models.list("data").iter().filter(same).filter_map(|m| m.int("id")).max();
                let id = id.ok_or_else(|| Error::new(Kind::NotFound))?;
                self.call("copyModel", json!({"id": id, "autostart": true}))?
            }
            Action::Nozzle { index, degrees: d } => {
                self.call("setExtruderTemperature", json!({"temperature": degrees(*d), "extruder": index}))?
            }
            Action::Bed { degrees: d } => self.call("setBedTemperature", json!({"temperature": degrees(*d), "bedId": 0}))?,
            Action::Chamber { degrees: d } => self.call("setChamberTemperature", json!({"temperature": degrees(*d), "chamberId": 0}))?,
            Action::Speed { percent } => self.call("setSpeedMultiply", json!({"speed": percent}))?,
            Action::Refresh => Value::Null,
            Action::Light { .. }
            | Action::ClearProblem
            | Action::Skip { .. }
            | Action::Spool { .. }
            | Action::Refill { .. }
            | Action::Load { .. }
            | Action::Unload
            | Action::Reread { .. }
            | Action::Dry { .. }
            | Action::Fill { .. }
            | Action::Fan { .. }
            | Action::Flow { .. }
            | Action::Offset { .. }
            | Action::Advance { .. }
            | Action::Limits { .. }
            | Action::Emergency
            | Action::Line { .. }
            | Action::Move { .. }
            | Action::Home { .. } => return Err(super::unsupported()),
        };
        self.ask()
    }

    fn uploader(&self, net: Net) -> Result<Box<dyn Uploader>> {
        Ok(Box::new(Sender { http: Http::new(net, self.http.place.clone(), self.http.login.clone()), slug: self.slug.clone() }))
    }

    fn camera(&mut self, net: Net) -> Result<Camera> {
        if !self.cameras {
            return Err(super::no_camera());
        }
        let http = Http::new(net, self.http.place.clone(), self.http.login.clone());
        Ok(Camera::Stream { http, path: format!("/printer/cammjpg/{}?cam=0", url::encode(&self.slug)) })
    }
}

struct Sender {
    http: Http,
    slug: String,
}

impl Uploader for Sender {
    fn name(&self, wanted: &str) -> String {
        safe_name(wanted, plain_letter, 120)
    }

    fn send(&mut self, file: &mut LocalFile, name: &str, start: Option<&Options>, told: &mut dyn FnMut(u64)) -> Result<Sent> {
        if name.ends_with(".3mf") {
            return Err(wrong_sort("Repetier-Server needs a .gcode file."));
        }
        let size = file.size;
        let feed = Feed { before: Vec::new(), file: &mut file.file, from: 0, size, after: Vec::new(), told };
        let stem = crate::model::short_name(name);
        let (place, fields) = match start {
            Some(_) => ("job", vec![("a", "upload"), ("name", stem.as_str()), ("autostart", "true")]),
            None => ("model", vec![("a", "upload"), ("name", stem.as_str())]),
        };
        let path = format!("/printer/{place}/{}", url::encode(&self.slug));
        let reply = self.http.post(&path).wait(self.http.net.limits.digest).multipart(&fields, "filename", name, feed).send()?.good()?;
        if let Some(words) = reply.json().ok().and_then(|v| v.text("error")) {
            return Err(refusal(words));
        }
        Ok(Sent { file: name.to_owned(), started: start.is_some() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_print() {
        let one = json!({"active": true, "done": 12.5, "job": "box", "name": "Mine", "slug": "Mine", "online": 1, "paused": false, "printTime": 1000.0, "printedTimeComp": 125.0, "ofLayer": 50});
        let details = json!({"activeExtruder": 0, "extruder": [{"error": 0, "output": 0, "tempRead": 201.2, "tempSet": 200}], "heatedBeds": [{"tempRead": 60, "tempSet": 60}], "heatedChambers": [], "layer": 4, "speedMultiply": 90});
        let s = status(&one, &details);
        let job = s.job.unwrap();
        assert_eq!(
            (s.state, job.name.as_str(), job.percent, job.left, job.elapsed, job.layer, job.layers),
            (State::Printing, "box", Some(12.5), Some(875), Some(125), Some(4), Some(50))
        );
        assert_eq!((s.nozzles[0].now, s.bed.unwrap().target, s.speed), (Some(201.2), Some(60.0), Some(90)));
        let state = |change: Value| {
            let mut one = one.clone();
            crate::json::merge(&mut one, change);
            status(&one, &Value::Null).state
        };
        assert_eq!(state(json!({"paused": true})), State::Paused);
        assert_eq!(state(json!({"online": 0})), State::Offline);
        assert_eq!(state(json!({"job": "none"})), State::Idle);
    }

    #[test]
    fn which_printer() {
        let list = [json!({"slug": "a", "name": "First"}), json!({"slug": "b", "name": "Second"})];
        assert_eq!(choose(&list, "b").unwrap()["name"], "Second");
        assert_eq!(choose(&list, "First").unwrap()["slug"], "a");
        assert_eq!(choose(&list[..1], "").unwrap()["slug"], "a");
        let error = choose(&list, "").unwrap_err();
        assert_eq!((error.kind, error.extra["units"][1]["unit"].as_str()), (Kind::Argument, Some("b")));
        assert!(choose(&[], "").is_err());
        assert_eq!(refusal("Authorization required".into()).kind, Kind::Secret);
    }
}
