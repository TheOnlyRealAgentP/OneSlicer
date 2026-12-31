//! Printers a web page reaches by itself, without a station: those that speak plain HTTP and can be told to answer a page of
//! another address.
//!
//! - Klipper with Moonraker, after our page was added to `cors_domains` in `moonraker.conf`
//! - OctoPrint, after "Allow Cross Origin Resource Sharing" was switched on in its settings; needs its API key
//!
//! Neither does so by itself, and that is right: any page could use the printer otherwise. PrusaLink cannot be told, Bambu
//! Lab printers do not speak HTTP, and Creality has published nothing about it. For them there is the station.
//!
//! Here is what is asked and how the answers read, without any network; `web` does the asking.

use crate::wire::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sort {
    Klipper,
    #[serde(rename = "octoprint")]
    OctoPrint,
}

/// Where such a printer is. With a key it can be used by whoever has this, so it stays in the browser's own storage.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Door {
    pub sort: Sort,
    pub host: String,
    pub port: u16,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub key: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub method: &'static str,
    pub path: String,
    pub body: Option<Value>,
}

fn get(path: &str) -> Ask {
    Ask { method: "GET", path: path.into(), body: None }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Pause,
    Resume,
    Stop,
}

impl Sort {
    pub const ALL: [Sort; 2] = [Sort::Klipper, Sort::OctoPrint];

    /// Where it usually listens.
    pub fn ports(self) -> &'static [u16] {
        match self {
            Sort::Klipper => &[7125, 80],
            Sort::OctoPrint => &[80, 5000],
        }
    }

    /// What has to be done so that it answers the page `origin`.
    pub fn how_to_allow(self, origin: &str) -> String {
        match self {
            Sort::Klipper => format!("Add {origin} to cors_domains, under [authorization] in moonraker.conf, and restart Moonraker."),
            Sort::OctoPrint => {
                "Switch on \"Allow Cross Origin Resource Sharing\" in OctoPrint's settings, under API, and restart it.".into()
            }
        }
    }

    /// The questions whose answers together make a [`Printer`].
    pub fn questions(self) -> Vec<Ask> {
        match self {
            Sort::Klipper => vec![get("/printer/info"), get("/printer/objects/query?print_stats&virtual_sdcard&display_status&webhooks")],
            Sort::OctoPrint => vec![get("/api/settings"), get("/api/printer?exclude=temperature,sd"), get("/api/job")],
        }
    }

    pub fn act(self, act: Act) -> Ask {
        let post = |path: &str, body: Option<Value>| Ask { method: "POST", path: path.into(), body };
        match (self, act) {
            (Sort::Klipper, Act::Pause) => post("/printer/print/pause", None),
            (Sort::Klipper, Act::Resume) => post("/printer/print/resume", None),
            (Sort::Klipper, Act::Stop) => post("/printer/print/cancel", None),
            (Sort::OctoPrint, Act::Pause) => post("/api/job", Some(json!({"command": "pause", "action": "pause"}))),
            (Sort::OctoPrint, Act::Resume) => post("/api/job", Some(json!({"command": "pause", "action": "resume"}))),
            (Sort::OctoPrint, Act::Stop) => post("/api/job", Some(json!({"command": "cancel"}))),
        }
    }

    /// Path and fields of the form a print file is sent with; the file itself is the field `file`.
    pub fn upload(self, start: bool) -> (&'static str, Vec<(&'static str, &'static str)>) {
        let print = if start { "true" } else { "false" };
        match self {
            Sort::Klipper => ("/server/files/upload", vec![("root", "gcodes"), ("print", print)]),
            Sort::OctoPrint => ("/api/files/local", vec![("print", print)]),
        }
    }

    /// Whether the printer says that it has started. `None`: this answer is none.
    pub fn started(self, answer: &Value) -> Option<bool> {
        match self {
            Sort::Klipper => {
                let answer = if answer["result"].is_object() { &answer["result"] } else { answer };
                // a queued print begins by itself as soon as it can
                answer["item"].is_object().then(|| answer["print_started"] == json!(true) || answer["print_queued"] == json!(true))
            }
            Sort::OctoPrint => (answer["done"] == json!(true)).then(|| answer["effectivePrint"] == json!(true)),
        }
    }

    /// `answers` in the order of [`Sort::questions`]. An answer that did not come is null.
    pub fn read(self, answers: &[Value]) -> Printer {
        let at = |i: usize| answers.get(i).unwrap_or(&Value::Null);
        let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
        let (name, state, stage, file, share, left) = match self {
            Sort::Klipper => {
                let (info, now) = (&at(0)["result"], &at(1)["result"]["status"]);
                let print = &now["print_stats"];
                let ready = info["state"] == json!("ready");
                let state = match print["state"].as_str().unwrap_or_default() {
                    _ if !ready => "attention",
                    "standby" => "idle",
                    "printing" => "printing",
                    "paused" => "paused",
                    "complete" => "finished",
                    "cancelled" => "stopped",
                    "error" => "failed",
                    _ => "unknown",
                };
                let share = now["virtual_sdcard"]["progress"].as_f64().or_else(|| now["display_status"]["progress"].as_f64());
                let spent = print["print_duration"].as_f64().unwrap_or(0.0);
                // the printer does not say how long it will take; from a tenth on what is done tells enough
                let left = share.filter(|s| *s > 0.1 && spent > 0.0).map(|s| spent / s - spent);
                (
                    text(&info["hostname"]),
                    state,
                    if ready { String::new() } else { text(&info["state_message"]).lines().next().unwrap_or_default().into() },
                    text(&print["filename"]),
                    share,
                    left,
                )
            }
            Sort::OctoPrint => {
                let (settings, printer, job) = (at(0), at(1), at(2));
                let flag = |name: &str| printer["state"]["flags"][name] == json!(true);
                let done = job["progress"]["completion"].as_f64();
                let state = if printer["state"].is_null() {
                    "attention"
                } else if flag("cancelling") {
                    "stopping"
                } else if flag("pausing") {
                    "pausing"
                } else if flag("paused") {
                    "paused"
                } else if flag("printing") {
                    "printing"
                } else if flag("error") || flag("closedOrError") {
                    "attention"
                } else if done.is_some_and(|d| d >= 100.0) {
                    "finished"
                } else {
                    "idle"
                };
                let stage = if state == "attention" { "OctoPrint is not connected to the printer." } else { "" };
                (
                    text(&settings["appearance"]["name"]),
                    state,
                    stage.into(),
                    text(&job["job"]["file"]["name"]),
                    done.map(|d| d / 100.0),
                    job["progress"]["printTimeLeft"].as_f64(),
                )
            }
        };
        let runs = matches!(state, "printing" | "pausing" | "paused" | "stopping");
        let name = Some(tidy(&name, 40))
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| if self == Sort::Klipper { "Klipper" } else { "OctoPrint" }.into());
        Printer {
            id: "direct".into(),
            name,
            model: String::new(),
            family: if self == Sort::Klipper { "moonraker" } else { "octoprint" }.into(),
            takes: Takes::Gcode,
            online: true,
            state: state.into(),
            stage: tidy(&stage, 160),
            job: runs.then(|| Running {
                name: tidy(file.rsplit('/').next().unwrap_or_default(), 80),
                percent: share.map(|s| (s.clamp(0.0, 1.0) * 1000.0).round() / 10.0),
                layer: None,
                layers: None,
                left: left.filter(|l| l.is_finite() && *l >= 0.0).map(|l| l as u64),
            }),
            trouble: Vec::new(),
            can: ["start", "pause", "stop"].map(Into::into).to_vec(),
            slots: Vec::new(),
            // whoever may use the printer directly may also stop it
            mine: runs,
        }
    }
}

/// A name every printer takes.
pub fn file_name(wanted: &str) -> String {
    let stem = [".gcode.3mf", ".gcode"].iter().find_map(|e| wanted.strip_suffix(e)).unwrap_or(wanted);
    let clean: String = stem.chars().map(|c| if c.is_ascii_alphanumeric() || "-_.+()".contains(c) { c } else { '_' }).take(80).collect();
    let clean = clean.trim_matches(['.', '_']);
    format!("{}.gcode", if clean.is_empty() { "print" } else { clean })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn klipper() {
        let info = json!({"result": {"state": "ready", "hostname": "voron", "state_message": "Printer is ready"}});
        let now = |state: &str, share: f64| json!({"result": {"status": {"print_stats": {"state": state, "filename": "sub/box.gcode", "print_duration": 100.0}, "virtual_sdcard": {"progress": share}}}});
        let p = Sort::Klipper.read(&[info.clone(), now("standby", 0.0)]);
        assert_eq!((p.name.as_str(), p.state.as_str(), p.is_free(), p.job), ("voron", "idle", true, None));
        let p = Sort::Klipper.read(&[info.clone(), now("printing", 0.25)]);
        let job = p.job.clone().unwrap();
        assert_eq!((job.name.as_str(), job.percent, job.left, p.mine, p.is_free()), ("box.gcode", Some(25.0), Some(300), true, false));
        assert_eq!(Sort::Klipper.read(&[info, now("printing", 0.01)]).job.unwrap().left, None);
        let p = Sort::Klipper.read(&[json!({"result": {"state": "shutdown", "state_message": "MCU lost\nmore"}}), now("standby", 0.0)]);
        assert_eq!((p.state.as_str(), p.stage.as_str(), p.is_free()), ("attention", "MCU lost", false));
        assert_eq!(Sort::Klipper.started(&json!({"item": {"path": "a"}, "print_started": true})), Some(true));
        assert_eq!(Sort::Klipper.started(&json!({"result": {"item": {"path": "a"}, "print_started": false}})), Some(false));
        assert_eq!(Sort::Klipper.started(&json!({"error": {}})), None);
    }

    #[test]
    fn octoprint() {
        let read = |flags: Value, done: Value| {
            Sort::OctoPrint.read(&[
                json!({"appearance": {"name": "Prusa in the cellar"}}),
                json!({"state": {"flags": flags}}),
                json!({"job": {"file": {"name": "a.gcode"}}, "progress": {"completion": done, "printTimeLeft": 60}}),
            ])
        };
        let p = read(json!({"operational": true, "ready": true}), Value::Null);
        assert_eq!((p.name.as_str(), p.state.as_str(), p.is_free()), ("Prusa in the cellar", "idle", true));
        assert_eq!(read(json!({"ready": true}), json!(100.0)).state, "finished");
        let p = read(json!({"printing": true}), json!(12.34));
        assert_eq!((p.state.as_str(), p.job.unwrap().percent), ("printing", Some(12.3)));
        // not connected: the question about the printer is refused
        assert_eq!(Sort::OctoPrint.read(&[json!({}), Value::Null, json!({})]).state, "attention");
    }

    #[test]
    fn odd_answers_and_names() {
        for sort in Sort::ALL {
            for v in [json!(null), json!([]), json!("x"), json!({"result": 5, "state": [], "progress": {"completion": "a"}})] {
                assert!(!sort.read(&[v.clone(), v.clone(), v.clone()]).mine && sort.started(&v).is_none());
            }
            sort.read(&[]);
        }
        for (wanted, name) in [
            ("My box.gcode", "My_box.gcode"),
            ("../../etc", "etc.gcode"),
            ("", "print.gcode"),
            ("Schlüssel (2).gcode.3mf", "Schl_ssel_(2).gcode"),
        ] {
            assert_eq!(file_name(wanted), name);
        }
    }
}
