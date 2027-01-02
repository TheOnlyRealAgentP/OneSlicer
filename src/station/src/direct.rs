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

use crate::mesh::Mesh;
use crate::objects;
use crate::spoolman;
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
            Sort::Klipper => {
                vec![get("/printer/info"), get("/printer/objects/query?print_stats&virtual_sdcard&display_status&webhooks&exclude_object")]
            }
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

    /// The question for the parts of the running print. OctoPrint has them only with a plugin.
    pub fn parts(self) -> Option<Ask> {
        (self == Sort::Klipper).then(|| get("/printer/objects/query?exclude_object&toolhead=axis_minimum,axis_maximum"))
    }

    /// The order to leave out these parts, whose names came from the printer.
    pub fn skip(self, names: &[String]) -> Option<Ask> {
        let script = (self == Sort::Klipper).then(|| objects::orders(names)).flatten()?;
        Some(Ask { method: "POST", path: "/printer/gcode/script".into(), body: Some(json!({"script": script})) })
    }

    /// How high the plate is.
    pub fn mesh(self) -> Option<Ask> {
        (self == Sort::Klipper).then(|| get("/printer/objects/query?bed_mesh&toolhead=axis_minimum,axis_maximum"))
    }

    /// Whether the printer reports to a Spoolman by itself, and for which spool. Only some have that.
    pub fn reports(self) -> Option<Ask> {
        (self == Sort::Klipper).then(|| get("/server/spoolman/status"))
    }

    /// From here on it prints from this spool of its Spoolman; `None`: from none.
    pub fn choose_spool(self, number: Option<i64>) -> Ask {
        Ask { method: "POST", path: "/server/spoolman/spool_id".into(), body: Some(json!({"spool_id": number})) }
    }

    /// A question to the Spoolman behind the printer.
    pub fn spoolman(self, ask: &spoolman::Ask) -> Ask {
        Ask { method: "POST", path: "/server/spoolman/proxy".into(), body: Some(spoolman::through(ask)) }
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
        let own = &at(1)["result"]["status"]["exclude_object"];
        let parts = (self == Sort::Klipper && own.is_object() && matches!(state, "printing" | "paused")).then(|| parts_now(own));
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
            // with two parts or more that are still being printed
            can: ["start", "pause", "stop"]
                .into_iter()
                .chain(parts.as_ref().filter(|p| p.count.unwrap_or(0) >= p.skipped.len() + 2).map(|_| "skip"))
                // whether it has measured is only known after asking
                .chain((self == Sort::Klipper).then_some("mesh"))
                .map(Into::into)
                .collect(),
            slots: Vec::new(),
            units: Vec::new(),
            refill: None,
            timelapse: None,
            firmware: String::new(),
            camera: None,
            light: None,
            hands: None,
            // whoever may use the printer directly may also stop it
            mine: runs,
            parts,
            reports: None,
        }
    }
}

fn parts_now(own: &Value) -> PartsNow {
    PartsNow {
        count: own["objects"].as_array().map(Vec::len),
        skipped: objects::names_in(&own["excluded_objects"]),
        now: own["current_object"].as_str().map(str::to_owned),
    }
}

/// The answer to [`Sort::parts`].
pub fn read_parts(answer: &Value) -> (Plate, PartsNow) {
    let status = &answer["result"]["status"];
    let own = &status["exclude_object"];
    let parts = objects::klipper(own["objects"].as_array().map_or(&[], Vec::as_slice));
    let area = objects::view(&parts, objects::area(&status["toolhead"]));
    let trouble = parts.is_empty().then(|| {
        Trouble::new(
            "not_found",
            "This print file does not name its parts.",
            "Switch on \"Exclude objects\" in the print settings (Others) before you slice the next one.",
        )
    });
    (Plate { printer: "direct".into(), parts: parts.into_iter().map(Into::into).collect(), area, trouble }, parts_now(own))
}

/// The answer to [`Sort::mesh`]: the measurement with this name or the one that is used, and the plate.
pub fn read_mesh(answer: &Value, name: Option<&str>) -> Result<(Mesh, Option<[f64; 4]>), Trouble> {
    let status = &answer["result"]["status"];
    let own = &status["bed_mesh"];
    if !own.is_object() {
        return Err(Trouble::new(
            "unsupported",
            "This printer does not measure its plate.",
            "Klipper needs a section [bed_mesh] and a probe for it.",
        ));
    }
    let mesh = Mesh::klipper(own, name).ok_or_else(|| {
        Trouble::new(
            "not_found",
            "The plate has not been measured yet.",
            "Start it at the printer or its web page: BED_MESH_CALIBRATE. Many printers do it before each print.",
        )
    })?;
    Ok((mesh, objects::area(&status["toolhead"]).map(|a| a.map(f64::from))))
}

/// The answer to [`Sort::reports`]: the spool, and whether the printer reaches its Spoolman. `None`: it knows of none.
pub fn read_reports(answer: &Value) -> Option<(Option<i64>, bool)> {
    let answer = &answer["result"];
    answer["spoolman_connected"].as_bool().map(|there| (answer["spool_id"].as_i64(), there))
}

/// The answer to [`Sort::spoolman`]: status and body of what Spoolman said.
pub fn read_spoolman(status: u16, answer: &Value) -> (u16, Value) {
    if status == 200 { spoolman::passed(&answer["result"]) } else { (status, json!({"message": answer["error"]["message"]})) }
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
    fn klipper_mesh() {
        let own = json!({"profile_name": "", "mesh_min": [0, 0], "mesh_max": [0, 0], "probed_matrix": [[]], "profiles": {"a": {"points": [[0, 0.1], [0.1, 0.2]], "mesh_params": {"min_x": 5, "max_x": 95, "min_y": 5, "max_y": 95}}}});
        let answer = json!({"result": {"status": {"bed_mesh": own, "toolhead": {"axis_minimum": [0, 0, 0, 0], "axis_maximum": [100, 110, 120, 0]}}}});
        let (mesh, area) = read_mesh(&answer, None).unwrap();
        assert_eq!((mesh.name.as_str(), mesh.loaded, area), ("a", false, Some([0.0, 0.0, 100.0, 110.0])));
        assert_eq!(read_mesh(&json!({"result": {"status": {}}}), None).unwrap_err().kind, "unsupported");
        assert_eq!(read_mesh(&answer, Some("b")).unwrap_err().kind, "not_found");
    }

    #[test]
    fn klipper_spools() {
        assert_eq!(
            read_reports(&json!({"result": {"spoolman_connected": true, "pending_reports": [], "spool_id": 3}})),
            Some((Some(3), true))
        );
        assert_eq!(read_reports(&json!({"result": {"spoolman_connected": false, "spool_id": null}})), Some((None, false)));
        assert_eq!(read_reports(&json!({"error": {"code": 404, "message": "Not Found"}})), None);
        assert!(Sort::OctoPrint.reports().is_none());
        assert_eq!(Sort::Klipper.choose_spool(None).body, Some(json!({"spool_id": null})));
        let ask = Sort::Klipper.spoolman(&spoolman::Round::new(vec![], vec![]).next().unwrap());
        assert_eq!(ask.body, Some(json!({"use_v2_response": true, "request_method": "GET", "path": "/v1/info"})));
        assert_eq!(read_spoolman(200, &json!({"result": {"response": {"version": "1"}, "error": null}})), (200, json!({"version": "1"})));
        assert_eq!(read_spoolman(404, &json!({"error": {"code": 404, "message": "Not Found"}})), (404, json!({"message": "Not Found"})));
    }

    #[test]
    fn klipper_parts() {
        let own = json!({"objects": [{"name": "CLIP_ID_0_COPY_0", "polygon": [[1, 1], [2, 1], [2, 2]]}, {"name": "CLIP_ID_0_COPY_1"}], "excluded_objects": ["CLIP_ID_0_COPY_1"], "current_object": null});
        let head = json!({"axis_minimum": [0, 0, 0, 0], "axis_maximum": [200, 210, 220, 0]});
        let (plate, now) = read_parts(&json!({"result": {"status": {"exclude_object": own, "toolhead": head}}}));
        assert_eq!((plate.parts[1].name.as_str(), plate.area, plate.trouble), ("Clip (2)", Some([0.0, 0.0, 66.666664, 70.0]), None));
        assert_eq!((now.count, now.skipped.as_slice(), now.now), (Some(2), &["CLIP_ID_0_COPY_1".to_owned()][..], None));
        let (none, _) = read_parts(&json!({"result": {"status": {"exclude_object": {"objects": [], "excluded_objects": []}}}}));
        assert_eq!(none.trouble.unwrap().text, "This print file does not name its parts.");
        let order = Sort::Klipper.skip(&["CLIP_ID_0_COPY_1".into()]).unwrap();
        assert_eq!(
            (order.path.as_str(), order.body),
            ("/printer/gcode/script", Some(json!({"script": "EXCLUDE_OBJECT NAME=CLIP_ID_0_COPY_1"})))
        );
        assert!(Sort::OctoPrint.parts().is_none() && Sort::OctoPrint.skip(&["A".into()]).is_none());
        // the state says whether there is something to choose from
        let now = |state: &str, own: Value| {
            let status = json!({"print_stats": {"state": state}, "exclude_object": own});
            Sort::Klipper.read(&[json!({"result": {"state": "ready"}}), json!({"result": {"status": status}})])
        };
        let own = json!({"objects": [{"name": "A"}, {"name": "B"}, {"name": "C"}], "excluded_objects": ["A"], "current_object": "B"});
        let p = now("printing", own.clone());
        assert!(p.can.contains(&"skip".to_owned()));
        assert_eq!(p.parts.unwrap(), PartsNow { count: Some(3), skipped: vec!["A".into()], now: Some("B".into()) });
        let last = json!({"objects": [{"name": "A"}, {"name": "B"}], "excluded_objects": ["A"], "current_object": "B"});
        assert!(!now("printing", last).can.contains(&"skip".to_owned()));
        assert!(!now("standby", own).can.contains(&"skip".to_owned()) && !now("printing", Value::Null).can.contains(&"skip".to_owned()));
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
