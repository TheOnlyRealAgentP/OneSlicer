//! Prusa printers with PrusaLink: MK4, MK3.9, XL, MINI, CORE One directly, MK3 with a small computer. Asked every few seconds.

use super::{Link, LocalFile, Sent, Uploader, plain_letter, safe_name, split_name, wrong_sort};
use crate::camera::Camera;
use crate::error::{Error, Kind, Result};
use crate::json::Look;
use crate::model::{Action, CameraKind, Can, Heat, Info, Job, Options, Problem, State, Status, Storage, Target, UnitNow};
use crate::net::Net;
use crate::net::http::{Feed, Http, Login, Reply};
use crate::net::url::{self, Place};
use serde_json::Value;
use std::time::{Duration, Instant};

pub struct PrusaLink {
    http: Http,
    info: Info,
    status: Status,
    /// Where files go: `/usb` or `/local`.
    store: Store,
    job: Option<i64>,
    units: Vec<UnitNow>,
    looked: Instant,
    camera: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Store {
    path: String,
    facts: Storage,
}

fn login(target: &Target) -> Login {
    let login = &target.login;
    if !login.key.is_empty() {
        return Login::Header("X-Api-Key", login.key.clone());
    }
    let user = if login.user.trim().is_empty() { "maker" } else { login.user.trim() };
    Login::Digest(user.to_owned(), login.password.clone())
}

fn no_entry() -> Error {
    Error::new(Kind::Secret)
        .say("PrusaLink did not accept the user name or password.")
        .hint("The printer shows both under Settings, Network, PrusaLink. The usual user name is maker.")
}

/// The usual errors of PrusaLink in our words; it brings its own text along.
fn refusal(reply: &Reply) -> Error {
    let words = reply.words();
    match reply.status {
        401 | 403 => no_entry().detail(format!("HTTP {}", reply.status)),
        409 => Error::new(Kind::Busy)
            .say("The printer is not ready for this.")
            .hint("If it waits at its screen, confirm there, then try again.")
            .detail(words),
        404 => Error::new(Kind::NotFound).detail(words),
        _ => reply.error(),
    }
}

/// The printer as the firmware numbers it (`printer_model_data.hpp`).
fn model(number: &str) -> Option<&'static str> {
    Some(match number {
        "1.3.0" => "MK3",
        "1.3.1" => "MK3S",
        "1.3.5" => "MK3.5",
        "1.3.6" => "MK3.5S",
        "1.3.9" => "MK3.9",
        "1.3.10" => "MK3.9S",
        "1.4.0" => "MK4",
        "1.4.1" => "MK4S",
        "2.1.0" => "MINI",
        "3.1.0" => "XL",
        "3.1.1" => "XL+",
        "7.1.0" | "7.2.0" => "CORE One",
        "7.10.0" => "CORE One INDX",
        "8.1.0" => "CORE One L",
        "8.10.0" => "CORE One L INDX",
        _ => return None,
    })
}

/// The unit, as far as the printer tells: that an MMU3 is switched on, or that it is one with INDX. Not how many tools it has,
/// and nothing about what is in them.
fn units(model: &str, facts: &Value) -> Vec<UnitNow> {
    if model.ends_with("INDX") {
        vec![UnitNow::new("indx", "INDX", 0)]
    } else if facts.flag("mmu") == Some(true) {
        vec![UnitNow::new("mmu3", "MMU3", 5)]
    } else {
        Vec::new()
    }
}

impl PrusaLink {
    pub fn open(target: &Target, net: &Net) -> Result<Self> {
        if target.login.password.is_empty() && target.login.key.is_empty() {
            return Err(Error::new(Kind::Secret).say("The password for PrusaLink is missing.").hint(target.family.help()));
        }
        let mut http = Http::new(net.clone(), target.address.clone(), login(target));
        let reply = http.get("/api/version").send()?;
        if let Some(place) = &reply.moved {
            http.place = place.clone();
        }
        if !reply.ok() {
            return Err(refusal(&reply));
        }
        let version = reply.json().map_err(|_| Error::new(Kind::WrongPrinter).say("PrusaLink does not answer at this address."))?;
        let info = http.get("/api/v1/info").send()?;
        let facts = match info.status {
            404 => {
                return Err(Error::new(Kind::Unsupported)
                    .say("The software of the printer is too old.")
                    .hint("Update the firmware of the printer or PrusaLink."));
            }
            200..=299 => info.json().unwrap_or(Value::Null),
            _ => return Err(refusal(&info)),
        };
        let name =
            facts.text("name").or_else(|| facts.text("hostname")).or_else(|| version.text("hostname")).unwrap_or_else(|| "Prusa".into());
        let info = Info {
            name,
            model: version.raw("printer").and_then(model).unwrap_or("Prusa").into(),
            serial: facts.text("serial").unwrap_or_default(),
            firmware: version.text("firmware").or_else(|| version.text("server")).unwrap_or_default(),
            web: http.place.text(),
        };
        let mut out = Self {
            http,
            units: units(&info.model, &facts),
            info,
            status: Status::default(),
            store: Store::default(),
            job: None,
            looked: Instant::now(),
            camera: facts.flag("active_camera") == Some(true),
        };
        out.storage()?;
        out.ask()?;
        Ok(out)
    }

    fn storage(&mut self) -> Result<()> {
        self.looked = Instant::now();
        let reply = self.http.get("/api/v1/storage").send()?;
        if reply.ok() {
            self.store = store(&reply.json()?);
        }
        Ok(())
    }

    fn ask(&mut self) -> Result<()> {
        let reply = self.http.get("/api/v1/status").send()?;
        if !reply.ok() {
            return Err(refusal(&reply));
        }
        let state = reply.json()?;
        let job = self.http.get("/api/v1/job").send()?;
        let job = if job.ok() && !job.body.is_empty() { job.json()? } else { Value::Null };
        self.job = job.int("id").or_else(|| state.int("job.id"));
        self.status = status(&state, &job);
        self.status.units = self.units.clone();
        if self.status.state == State::Attention && !self.units.is_empty() {
            // it compares material and nozzle of every filament with its slots, and asks when something does not fit
            self.status.problems[0].text =
                "The printer waits for you at its screen. If it shows its list of filaments, check it and tap Print there.".into();
        }
        self.status.storage = Some(self.store.facts);
        if self.camera {
            self.status.camera = CameraKind::Snapshots;
        }
        Ok(())
    }

    fn job_order(&mut self, method: &'static str, what: &str) -> Result<()> {
        let id = self.job.ok_or_else(|| Error::new(Kind::Refused).say("There is no print to do this with."))?;
        let reply = self.http.request(method, &format!("/api/v1/job/{id}{what}")).send()?;
        if reply.ok() { Ok(()) } else { Err(refusal(&reply)) }
    }
}

/// The first place that takes files.
fn store(list: &Value) -> Store {
    let mut out = Store { path: "/usb".into(), facts: Storage { missing: true, ..Storage::default() } };
    for one in list.list("storage_list") {
        let locked = one.flag("read_only").or_else(|| one.flag("ro")) == Some(true);
        let size = |key: &str| one.int(key).and_then(|b| u64::try_from(b).ok());
        let Some(path) = one.raw("path").filter(|p| p.starts_with('/')) else { continue };
        if one.flag("available") != Some(false) && !locked {
            return Store {
                path: path.trim_end_matches('/').to_owned(),
                facts: Storage { free: size("free_space"), total: size("total_space"), missing: false },
            };
        }
    }
    if list.list("storage_list").is_empty() {
        // nothing is known, so nothing is claimed
        out.facts.missing = false;
    }
    out
}

/// The status in common words.
fn status(state: &Value, job: &Value) -> Status {
    let mut out = Status::default();
    let printer = state.at("printer");
    out.state = match printer.raw("state").unwrap_or_default().to_ascii_uppercase().as_str() {
        "IDLE" | "READY" => State::Idle,
        "BUSY" => State::Busy,
        "PRINTING" => State::Printing,
        "PAUSED" => State::Paused,
        "FINISHED" => State::Finished,
        "STOPPED" => State::Stopped,
        "ERROR" => State::Failed,
        "ATTENTION" => State::Attention,
        _ => State::Unknown,
    };
    let either = |key: &str| job.num(key).or_else(|| state.at("job").num(key));
    let file = job.raw("file.display_name").or_else(|| job.raw("file.name")).unwrap_or_default();
    if job.is_object() || state.at("job").is_object() {
        let mut one = Job::of(file);
        one.percent = either("progress");
        let seconds = |key: &str| either(key).filter(|t| *t >= 0.0).map(|t| t as u64);
        one.elapsed = seconds("time_printing");
        one.left = seconds("time_remaining").filter(|_| out.state.has_job());
        if out.state == State::Printing && one.percent.unwrap_or(0.0) <= 0.0 && one.elapsed.unwrap_or(0) == 0 {
            out.state = State::Preparing;
        }
        out.job = Some(one);
    }
    out.nozzles = Heat::new(printer.num("temp_nozzle"), printer.num("target_nozzle"), None).known().into_iter().collect();
    out.bed = Heat::new(printer.num("temp_bed"), printer.num("target_bed"), None).known();
    out.speed = printer.int("speed").and_then(|s| u16::try_from(s).ok()).filter(|s| *s > 0);
    if out.state == State::Attention {
        out.problems.push(Problem {
            code: "attention".into(),
            text: "The printer waits for you at its screen.".into(),
            ..Problem::default()
        });
    } else if out.state == State::Failed {
        out.problems.push(Problem {
            code: "error".into(),
            text: "The printer reports a problem. Its screen shows more about it.".into(),
            ..Problem::default()
        });
    }
    for part in ["status_printer", "status_connect"] {
        let part_state = printer.at(part);
        if part == "status_printer"
            && part_state.flag("ok") == Some(false)
            && let Some(words) = part_state.text("message")
        {
            out.problems.push(Problem { code: part.into(), text: words, mild: true, ..Problem::default() });
        }
    }
    out.can = vec![Can::Upload, Can::Start, Can::Pause, Can::Stop];
    out
}

impl Link for PrusaLink {
    fn info(&self) -> &Info {
        &self.info
    }

    fn status(&self) -> &Status {
        &self.status
    }

    fn step(&mut self) -> Result<Duration> {
        if self.looked.elapsed() > Duration::from_secs(60) {
            self.storage()?;
        }
        self.ask()?;
        Ok(self.http.net.limits.poll)
    }

    fn act(&mut self, action: &Action) -> Result<()> {
        match action {
            Action::Pause => self.job_order("PUT", "/pause")?,
            Action::Resume => self.job_order("PUT", "/resume")?,
            Action::Stop => self.job_order("DELETE", "")?,
            Action::Start { file, .. } => {
                let reply = self.http.post(&format!("/api/v1/files{}", url::encode_path(&full(&self.store.path, file)))).send()?;
                if !reply.ok() {
                    return Err(refusal(&reply));
                }
            }
            Action::Refresh => self.storage()?,
            _ => return Err(super::unsupported()),
        }
        self.ask()
    }

    fn uploader(&self, net: Net) -> Result<Box<dyn Uploader>> {
        if self.store.facts.missing {
            return Err(Error::new(Kind::Storage).hint("Put a USB stick into the printer."));
        }
        Ok(Box::new(Sender { http: Http::new(net, self.http.place.clone(), self.http.login.clone()), store: self.store.path.clone() }))
    }

    fn camera(&mut self, net: Net) -> Result<Camera> {
        if !self.camera {
            return Err(super::no_camera());
        }
        let http = Http::new(net, Place { ..self.http.place.clone() }, self.http.login.clone());
        // a new picture only comes every ten seconds
        Ok(Camera::Snapshots { http, path: "/api/v1/cameras/snap".into(), every: Duration::from_secs(5) })
    }
}

fn full(store: &str, file: &str) -> String {
    if file.starts_with('/') { file.to_owned() } else { format!("{store}/{file}") }
}

struct Sender {
    http: Http,
    store: String,
}

impl Uploader for Sender {
    fn name(&self, wanted: &str) -> String {
        safe_name(wanted, plain_letter, 90)
    }

    fn send(&mut self, file: &mut LocalFile, name: &str, start: Option<&Options>, told: &mut dyn FnMut(u64)) -> Result<Sent> {
        if !matches!(split_name(name).1, ".gcode" | ".bgcode" | ".gco" | ".g") {
            return Err(wrong_sort("Prusa printers need a .gcode or .bgcode file."));
        }
        let path = full(&self.store, name);
        // a first small question, so that the file itself is sent with the right sign-in at once
        let hello = self.http.get("/api/version").send()?;
        if !hello.ok() {
            return Err(refusal(&hello));
        }
        let size = file.size;
        let feed = Feed { before: Vec::new(), file: &mut file.file, from: 0, size, after: Vec::new(), told };
        let mut request = self
            .http
            .request("PUT", &format!("/api/v1/files{}", url::encode_path(&path)))
            .header("Content-Type", "application/octet-stream")
            .header("Overwrite", "?1")
            .wait(self.http.net.limits.digest);
        if start.is_some() {
            request = request.header("Print-After-Upload", "?1");
        }
        let reply = request.file(feed).send()?;
        if !reply.ok() {
            let words = reply.words().to_lowercase();
            if reply.status == 409 && (words.contains("exist") || words.contains("printed") || words.contains("name")) {
                return Err(Error::new(Kind::Busy).say("The printer is using a file with this name.").detail(reply.words()));
            }
            return Err(refusal(&reply));
        }
        Ok(Sent { file: path, started: start.is_some() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_print() {
        let state = json!({
            "job": {"id": 420, "progress": 42.0, "time_remaining": 520, "time_printing": 526},
            "storage": {"path": "/usb/", "name": "usb", "read_only": false},
            "printer": {"state": "PRINTING", "temp_bed": 70.0, "target_bed": 70.0, "temp_nozzle": 208.0, "target_nozzle": 210.0, "axis_z": 1.8, "flow": 100, "speed": 95, "fan_hotend": 3099}
        });
        let job = json!({"id": 420, "state": "PRINTING", "progress": 42.0, "time_remaining": 520, "time_printing": 526, "file": {"name": "EXAM~1.BGC", "display_name": "example.bgcode", "path": "/usb", "size": 1}});
        let s = status(&state, &job);
        let one = s.job.unwrap();
        assert_eq!(
            (s.state, one.name.as_str(), one.percent, one.left, one.elapsed, s.speed),
            (State::Printing, "example", Some(42.0), Some(520), Some(526), Some(95))
        );
        assert_eq!(s.nozzles[0].target, Some(210.0));
        let s = status(&json!({"printer": {"state": "ATTENTION"}}), &Value::Null);
        assert_eq!((s.state, s.job, s.problems.len()), (State::Attention, None, 1));
        assert_eq!(status(&json!({}), &json!([])).state, State::Unknown);
    }

    #[test]
    fn what_it_tells_about_its_unit() {
        let of = |number: &str, facts: Value| {
            units(model(number).unwrap_or("Prusa"), &facts).iter().map(|u| (u.kind, u.slots)).collect::<Vec<_>>()
        };
        assert_eq!(of("7.10.0", json!({"mmu": false})), [("indx", 0)]);
        assert_eq!(of("1.4.1", json!({"mmu": true})), [("mmu3", 5)]);
        assert!(of("1.4.1", json!({"mmu": false})).is_empty() && of("3.1.0", json!({})).is_empty() && of("9.9.9", json!([])).is_empty());
        assert_eq!((model("8.10.0"), model("1.3.10"), model("")), (Some("CORE One L INDX"), Some("MK3.9S"), None));
    }

    #[test]
    fn places_for_files() {
        let list = json!({"storage_list": [
            {"path": "/sdcard", "name": "SD Card", "available": true, "read_only": true, "free_space": 5},
            {"path": "/usb/", "name": "usb", "available": true, "ro": false, "free_space": 1000, "total_space": 2000}
        ]});
        assert_eq!(store(&list), Store { path: "/usb".into(), facts: Storage { free: Some(1000), total: Some(2000), missing: false } });
        assert!(store(&json!({"storage_list": [{"path": "/usb", "available": false}]})).facts.missing);
        assert!(!store(&json!({})).facts.missing);
        assert_eq!((full("/usb", "a.gcode"), full("/usb", "/local/a.gcode")), ("/usb/a.gcode".into(), "/local/a.gcode".into()));
    }
}
