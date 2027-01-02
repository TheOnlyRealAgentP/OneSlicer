//! A printer with Klipper and Moonraker: the web interface and the WebSocket on one port.

use super::creality::{greet, next, nonsense, say};
use super::http::{self, Reply};
use super::{Bench, Doing, LAYERS, Ports, Standin};
use crate::model::Family;
use serde_json::{Map, Value, json};
use std::io;
use std::net::TcpStream;
use std::time::{Duration, Instant};

pub const KEY: &str = "0123456789abcdef0123456789abcdef";
const PASS: &str = "header.payload.signature-of-the-pass";
const USER: (&str, &str) = ("tester", "open-sesame");

/// What it has to hold its filaments.
#[derive(Clone, Copy, PartialEq)]
enum Kit {
    Plain,
    /// Creality's own Klipper with a CFS
    K2,
    Hare,
    Qidi,
    Afc,
    U1,
}

pub fn start(name: &str, mut ports: Ports) -> io::Result<Standin> {
    let (locked, k2) = (name == "moonraker-key", name == "moonraker-k2");
    let (name, kit) = match name {
        "moonraker-key" => ("moonraker-key", Kit::Plain),
        "moonraker-k2" => ("moonraker-k2", Kit::K2),
        "happy-hare" => ("happy-hare", Kit::Hare),
        "qidi-box" => ("qidi-box", Kit::Qidi),
        "afc" => ("afc", Kit::Afc),
        "snapmaker-u1" => ("snapmaker-u1", Kit::U1),
        _ => ("moonraker", Kit::Plain),
    };
    let bench = Bench::new();
    let port = bench.tcp(ports.next(), move |socket, bench| serve(socket, bench, locked, kit))?;
    let camera = bench.tcp(ports.next(), move |mut socket, bench| {
        if k2 {
            return super::creality::video(&mut socket, bench);
        }
        let mut path = String::new();
        let mut spare = socket.try_clone()?;
        http::serve(&mut spare, bench, |r| {
            path = format!("{}?{}", r.path, r.arg("action").unwrap_or_default());
            assert!(r.header("X-Api-Key").is_none(), "a camera must not see the key");
            Ok(None)
        })?;
        if path == "/webcam/?stream" { http::pictures(&mut socket, bench, "x") } else { Ok(()) }
    })?;
    let mut connect = json!({"ports": {"moonraker": port, "http": port, "camera": camera}});
    if locked {
        connect["key"] = json!(KEY);
    }
    Ok(Standin::new(name, Family::Moonraker, bench, connect))
}

/// Looks at the head of a request without taking it off the line.
pub(super) fn peek_head(socket: &TcpStream) -> io::Result<String> {
    let mut buf = vec![0; 16 * 1024];
    let end = Instant::now() + Duration::from_secs(5);
    loop {
        let count = socket.peek(&mut buf)?;
        let text = String::from_utf8_lossy(&buf[..count]).into_owned();
        if text.contains("\r\n\r\n") || count == 0 || Instant::now() > end {
            return Ok(text);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn serve(mut socket: TcpStream, bench: &Bench, locked: bool, kit: Kit) -> io::Result<()> {
    let head = peek_head(&socket)?;
    if head.to_lowercase().contains("upgrade: websocket") {
        if !head.starts_with("GET /websocket ") {
            return Ok(());
        }
        // the key may come with the greeting
        let known = !locked || head.contains(&format!("X-Api-Key: {KEY}")) || head.contains(&format!("Authorization: Bearer {PASS}"));
        socket.set_read_timeout(Some(Duration::from_millis(15)))?;
        return talk(socket, bench, known && !bench.faults().wrong_secret, kit);
    }
    http::serve(&mut socket, bench, |r| {
        let faults = bench.faults();
        let refuse =
            |code: u16, words: &str| Some(Reply::json(code, &json!({"error": {"code": code, "message": words, "traceback": "no"}})));
        if r.path == "/access/login" && r.method == "POST" {
            let who = r.value()?;
            if who["username"] == USER.0 && who["password"] == USER.1 && !faults.wrong_secret {
                super::lock(&bench.faults).forget_session = false;
                return Ok(Some(Reply::json(
                    200,
                    &json!({"result": {"username": USER.0, "token": PASS, "refresh_token": "r", "action": "user_logged_in"}}),
                )));
            }
            return Ok(refuse(401, "Invalid Password"));
        }
        if kit == Kit::Qidi && r.path == "/server/files/config/officiall_filas_list.cfg" {
            return Ok(Some(Reply::new(
                200,
                "text/plain",
                "[colordict]\n1 = #FF0000\n2 = #00FF00\n[fila1]\nfilament = PLA\n[fila2]\nfilament = PETG\n",
            )));
        }
        let known = r.header("X-Api-Key") == Some(KEY) || r.header("Authorization") == Some(&format!("Bearer {PASS}"));
        // the pass was good for an hour
        if locked && (!known || faults.wrong_secret || faults.forget_session) {
            return Ok(refuse(401, "Unauthorized"));
        }
        match (r.method.as_str(), r.path.as_str()) {
            ("GET", "/server/info") => Ok(Some(Reply::json(200, &json!({"result": server_info(bench)})))),
            ("POST", "/server/files/upload") => {
                if faults.full {
                    return Ok(refuse(507, "No space left on device"));
                }
                let Some(form) = r.form(bench)? else { return Ok(None) };
                let print = form.get("print") == Some("true");
                let sum = form.get("checksum").map(str::to_owned);
                assert_eq!(form.get("root"), Some("gcodes"));
                let Some((field, name, mut file)) = form.file else { return Ok(refuse(400, "no file")) };
                assert_eq!(field, "file");
                if faults.lose_bytes {
                    file.truncate(file.len() / 2);
                }
                let real: String = ring::digest::digest(&ring::digest::SHA256, &file).as_ref().iter().map(|b| format!("{b:02x}")).collect();
                if sum.is_some_and(|sum| sum != real) {
                    return Ok(refuse(422, "File checksum mismatch"));
                }
                let mut machine = bench.machine();
                if machine.doing.has_job() && machine.file == name {
                    return Ok(refuse(403, "File currently in use"));
                }
                machine.files.insert(name.clone(), file);
                let started = print && !faults.refuse_start && machine.start(&name);
                Ok(Some(Reply::json(
                    201,
                    &json!({"item": {"path": name, "root": "gcodes"}, "print_started": started, "print_queued": false, "action": "create_file"}),
                )))
            }
            // the same calls as over the WebSocket
            (method, path) => {
                let mut talk = Talk { bench, kit, known: true, watched: Vec::new(), sent: Map::new() };
                let result = match (method, path) {
                    ("GET", "/printer/info") => talk.call("printer.info", &json!({})),
                    ("GET", "/printer/objects/query") => {
                        let mut all = talk.objects();
                        all.retain(|name, _| r.arg(name).is_some());
                        for (name, value) in &mut all {
                            // "?extruder=target,temperature" wants only these two
                            let fields: Vec<&str> = r.arg(name).unwrap_or_default().split(',').filter(|f| !f.is_empty()).collect();
                            if let Some(value) = value.as_object_mut().filter(|_| !fields.is_empty()) {
                                value.retain(|key, _| fields.contains(&key.as_str()));
                            }
                        }
                        Ok(json!({"eventtime": 1.0, "status": all}))
                    }
                    ("POST", "/printer/print/pause" | "/printer/print/resume" | "/printer/print/cancel") => {
                        talk.call(&path[1..].replace('/', "."), &json!({}))
                    }
                    ("POST", "/printer/emergency_stop") => talk.call("printer.emergency_stop", &json!({})),
                    ("POST", "/printer/gcode/script") => talk.call("printer.gcode.script", &r.value()?),
                    ("GET", "/server/spoolman/status") => talk.call("server.spoolman.status", &json!({})),
                    ("GET", "/server/spoolman/spool_id") => talk.call("server.spoolman.get_spool_id", &json!({})),
                    ("POST", "/server/spoolman/spool_id") => talk.call("server.spoolman.post_spool_id", &r.value()?),
                    ("POST", "/server/spoolman/proxy") => talk.call("server.spoolman.proxy", &r.value()?),
                    _ => Err((404, "Not Found".into())),
                };
                Ok(match result {
                    Ok(result) => Some(Reply::json(200, &json!({"result": result}))),
                    Err((code, words)) => refuse(u16::try_from(code).unwrap_or(500), &words),
                })
            }
        }
    })
}

fn server_info(bench: &Bench) -> Value {
    let components: &[&str] = if bench.machine().shelf.is_some() { &["database", "spoolman"] } else { &["database"] };
    json!({"klippy_connected": true, "klippy_state": if bench.faults().locked { "shutdown" } else { "ready" }, "moonraker_version": "v0.9.3", "components": components})
}

struct Talk<'a> {
    bench: &'a Bench,
    kit: Kit,
    known: bool,
    watched: Vec<String>,
    sent: Map<String, Value>,
}

impl Talk<'_> {
    fn objects(&self) -> Map<String, Value> {
        let machine = self.bench.machine();
        let round = |t: f64| (t * 100.0).round() / 100.0;
        // a print is planned two seconds ahead; after the last move the plan stays where it ended
        let time = machine.since_start().as_secs_f64();
        let left = machine.moves.map_or(0.0, |end| end.saturating_duration_since(Instant::now()).as_secs_f64());
        let planned = time + if machine.foreign { 2.0 } else { left };
        let word = match machine.doing {
            Doing::Idle => "standby",
            Doing::Preparing | Doing::Printing => "printing",
            Doing::Paused => "paused",
            Doing::Stopping | Doing::Stopped => "cancelled",
            Doing::Finished => "complete",
            Doing::Failed => "error",
        };
        let homed: String = "xyz".chars().zip(machine.hands.homed).filter(|(_, h)| *h).map(|(a, _)| a).collect();
        let mut all = json!({
            "webhooks": {"state": if self.bench.faults().locked || machine.hands.dead { "shutdown" } else { "ready" }, "state_message": if machine.hands.dead { "Shutdown due to M112 command" } else { "Printer is ready" }},
            "print_stats": {"state": word, "filename": machine.file, "print_duration": round(machine.spent()), "total_duration": round(machine.spent()), "message": "", "info": {"current_layer": machine.layer(), "total_layer": LAYERS}},
            "virtual_sdcard": {"progress": machine.percent / 100.0},
            "display_status": {"progress": machine.percent / 100.0, "message": null},
            "idle_timeout": {"state": if machine.doing == Doing::Printing || machine.foreign || machine.moves.is_some_and(|end| Instant::now() < end + Duration::from_millis(600)) { "Printing" } else { "Ready" }, "idle_timeout": 600.0},
            "configfile": {"config": {}, "settings": {"idle_timeout": {"timeout": 600.0, "gcode": "\n{% if 'heaters' in printer %}\n   TURN_OFF_HEATERS\n{% endif %}\nM84\n"}}, "warnings": []},
            "gcode_move": {"speed_factor": machine.speed as f64 / 100.0, "extrude_factor": machine.hands.flow / 100.0, "homing_origin": [0.0, 0.0, machine.hands.offset, 0.0],
                "position": [machine.hands.at[0], machine.hands.at[1], machine.hands.at[2], 0.0],
                "gcode_position": [machine.hands.at[0] + if machine.foreign { time * 10.0 } else { 0.0 }, machine.hands.at[1], machine.hands.at[2] - machine.hands.offset, 0.0]},
            "extruder": {"temperature": round(machine.nozzle.0), "target": machine.nozzle.1, "pressure_advance": machine.hands.advance},
            "fan": {"speed": machine.hands.fans.get("fan").copied().unwrap_or(0.0) / 100.0, "rpm": null},
            "fan_generic Aux_fan": {"speed": machine.hands.fans.get("Aux_fan").copied().unwrap_or(0.0) / 100.0, "rpm": null},
            "heater_fan hotend_fan": {"speed": 0.0},
            "output_pin caselight": {"value": f64::from(u8::from(machine.light))},
            "neopixel hotend_state": {"color_data": [[0.0, 0.5, 0.0, 0.0]]},
            "extruder1": {"temperature": 24.0, "target": 0.0},
            "heater_bed": {"temperature": round(machine.bed.0), "target": machine.bed.1},
            "heater_generic chamber": {"temperature": 30.0, "target": 0.0},
            "pause_resume": {"is_paused": machine.doing == Doing::Paused},
            "gcode_macro PAUSE": {},
            "bed_mesh": {"profile_name": "default", "mesh_min": [20.0, 20.0], "mesh_max": [330.0, 320.0], "mesh_matrix": [[]],
                "probed_matrix": [[-0.12, -0.05, 0.0, 0.03], [-0.06, 0.0, 0.02, 0.06], [-0.02, 0.01, 0.05, 0.11], [0.01, 0.04, 0.1, 0.19]],
                "profiles": {"default": {}, "hot": {"points": [[0.0, 0.1], [0.05, 0.4]], "mesh_params": {"min_x": 20.0, "max_x": 330.0, "min_y": 20.0, "max_y": 320.0}}}},
            "exclude_object": {"objects": machine.parts(), "excluded_objects": machine.skipped, "current_object": machine.current()},
            "toolhead": {"print_time": planned, "estimated_print_time": time, "axis_minimum": [0.0, 0.0, -2.0, 0.0], "axis_maximum": [350.0, 350.0, 340.0, 0.0], "position": [round(machine.percent), 0.0, 0.0, 0.0],
                "homed_axes": homed,
                "max_accel": machine.hands.acceleration, "max_velocity": machine.hands.velocity},
            "mmu": {"num_gates": 2, "gate": 0, "filament": "Loaded", "gate_status": [1, 0], "gate_material": ["PLA", ""], "gate_color": ["ff8800", ""], "gate_temperature": [210, 200], "ttg_map": machine.gates.iter().take(2).collect::<Vec<_>>()}
        });
        let list = all.as_object_mut().expect("an object");
        match self.kit {
            Kit::Plain | Kit::K2 => {}
            Kit::Hare => {
                list.insert("mmu".into(), json!({"num_gates": 4, "gate": 1, "filament": "Unloaded", "gate_status": [1, 2, 0, -1], "gate_material": ["PLA", "PETG", "", ""],
                    "gate_color": ["ff0000", "00ff00", "", ""], "gate_temperature": [210, 240, 200, 200], "gate_filament_name": ["Red", "Green", "", ""],
                    "ttg_map": machine.gates, "endless_spool_enabled": i32::from(machine.refill)}));
            }
            Kit::Qidi => {
                list.remove("mmu");
                let mut kept = json!({"box_count": 2, "enable_box": 0, "value_t0": "slot0", "filament_slot0": 1, "color_slot0": 1, "vendor_slot0": 1, "filament_slot5": 2, "color_slot5": 2, "vendor_slot5": 0});
                machine.kept.iter().for_each(|(k, v)| kept[k] = v.clone());
                list.insert("save_variables".into(), json!({"variables": kept}));
                for i in 0..8 {
                    list.insert(format!("box_stepper slot{i}"), json!({"runout_button": i32::from(i != 0 && i != 5)}));
                }
            }
            Kit::Afc => drop(list.remove("mmu")),
            Kit::U1 => {
                list.remove("mmu");
                list.insert("filament_detect".into(), json!({"info": [{"FIRST_LAYER_TEMP": 220}, {"FIRST_LAYER_TEMP": 0}, {}, {}]}));
                list.insert("print_task_config".into(), json!({"filament_exist": [true, true, false, false], "filament_type": ["PLA", "PETG", "NONE", "NONE"], "filament_sub_type": ["Silk", "NONE", "NONE", "NONE"],
                    "filament_vendor": ["Snapmaker", "NONE", "NONE", "NONE"], "filament_color_rgba": ["FF0000FF", "00FF00FF", "", ""]}));
            }
        }
        if self.kit == Kit::K2 {
            // as the maker ships it, and an older Klipper that does not tell what counts at the moment
            all["configfile"]["settings"]["idle_timeout"]["timeout"] = json!(99_999_999.0);
            all["idle_timeout"].as_object_mut().expect("an object").remove("idle_timeout");
            for (gone, new, value) in [
                (
                    "mmu",
                    "box",
                    json!({"state": "connect", "filament": 1, "enable": 1, "map": {"T1A": "T1A"}, "T2": {"state": "None"}, "same_material": [["101001", "0C12E1F", ["T1A"], "PLA"]],
                    "T1": {"state": "connect", "vender": ["276A21", "unknown", "none", "none"], "color_value": ["0C12E1F", "0FFFFFF", "-1", "-1"], "material_type": ["101001", "100003", "-1", "-1"], "remain_len": ["35", "57", "-1", "-1"]}}),
                ),
                ("heater_generic chamber", "heater_generic chamber_heater", json!({"temperature": 30.0, "target": 0.0})),
                ("extruder1", "filament_rack", json!({"vender": "-1", "color_value": "-1", "material_type": "-1"})),
            ] {
                all.as_object_mut().expect("an object").remove(gone);
                all[new] = value;
            }
        }
        match all {
            Value::Object(map) => map,
            _ => Map::new(),
        }
    }

    /// The result of one call, or an error with its number.
    fn call(&mut self, method: &str, params: &Value) -> Result<Value, (i64, String)> {
        let faults = self.bench.faults();
        if method == "server.connection.identify" {
            let fine = ["client_name", "version", "type", "url"].iter().all(|k| params[k].is_string());
            if !fine {
                return Err((400, "missing argument".into()));
            }
            self.known |= !faults.wrong_secret && (params["api_key"] == KEY || params["access_token"] == PASS);
        }
        if !self.known {
            return Err((-32602, "Unauthorized".into()));
        }
        if !method.starts_with("server.") && !method.starts_with("printer.info") && !method.starts_with("printer.objects") {
            self.bench.note(json!({"method": method, "params": params}));
        }
        let busy = || Err((400, "SD busy".to_owned()));
        match method {
            "server.connection.identify" => Ok(json!({"connection_id": 17})),
            "server.info" => Ok(server_info(self.bench)),
            "printer.info" => {
                Ok(json!({"state": "ready", "state_message": "Printer is ready", "hostname": "voron", "software_version": "v0.12.0"}))
            }
            "server.webcams.list" if self.kit == Kit::K2 => Ok(json!({"webcams": []})),
            "server.webcams.list" => Ok(json!({"webcams": [
                {"name": "off", "enabled": false, "service": "mjpegstreamer", "stream_url": "/x"},
                {"name": "bed", "enabled": true, "service": "mjpegstreamer-adaptive", "stream_url": "/webcam/?action=stream", "snapshot_url": "/webcam/?action=snapshot"}
            ]})),
            "server.files.get_directory" => Ok(
                json!({"dirs": [], "files": [], "disk_usage": {"total": 1u64 << 34, "used": 1, "free": if faults.full { 1000 } else { 1u64 << 33 }}}),
            ),
            "server.spoolman.status" | "server.spoolman.get_spool_id" | "server.spoolman.post_spool_id" | "server.spoolman.proxy" => {
                let Some(shelf) = self.bench.machine().shelf.clone() else { return Err((-32601, "Method not found".into())) };
                self.spoolman(method, params, &shelf)
            }
            // newer versions of AFC name the lanes by the number of the tool
            "server.database.get_item" if self.kit == Kit::Afc => Ok(json!({"namespace": "lane_data", "key": null, "value": {
                "T0": {"lane": "0", "color": "#FF0000", "material": "PLA", "vendor_name": "Polymaker", "name": "Red", "nozzle_temp": 215, "weight": 412.5},
                "T1": {"lane": "1", "color": "#00FF00", "material": "PETG", "vendor_name": "", "name": "", "nozzle_temp": 240, "weight": 0},
                "T2": {"lane": "2", "color": "", "material": "", "weight": 0},
                "T3": {"lane": "3", "color": "#0000FF", "material": "PLA", "weight": 20}
            }})),
            "server.database.get_item" => Err((404, "Namespace 'lane_data' not found".into())),
            "server.files.list" if params["root"] == "gcodes" => {
                let machine = self.bench.machine();
                Ok(machine.files.iter().map(|(name, file)| json!({"path": name, "modified": 1_798_700_000.5, "size": file.len(), "permissions": "rw"})).collect())
            }
            // the plug-in is not there
            "server.files.list" => Err((404, "Invalid root".into())),
            "server.history.list" => Ok(json!({"count": 1, "jobs": [{"job_id": "1", "exists": true, "filename": "old/part.gcode", "status": "cancelled", "start_time": 1_798_700_000.1, "end_time": 1_798_700_100.1,
                "print_duration": 95.4, "total_duration": 100.0, "filament_used": 1234.56, "metadata": {"size": 777}}]})),
            "server.files.metadata" => Ok(json!({"estimated_time": self.bench.machine().print_time.as_secs_f64(), "layer_count": LAYERS})),
            "printer.objects.list" => Ok(json!({"objects": self.objects().keys().collect::<Vec<_>>()})),
            "printer.objects.subscribe" => {
                self.watched = params["objects"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
                self.sent = self.objects();
                let part: Map<String, Value> =
                    self.sent.iter().filter(|(k, _)| self.watched.contains(k)).map(|(k, v)| (k.clone(), v.clone())).collect();
                Ok(json!({"eventtime": 1.0, "status": part}))
            }
            "printer.objects.query" => {
                let mut all = self.objects();
                all.retain(|name, _| params["objects"].get(name).is_some());
                Ok(json!({"eventtime": 1.0, "status": all}))
            }
            _ if faults.ignore_orders => Ok(json!("ok")),
            "printer.print.pause" => Ok(json!(if self.bench.machine().pause() { "ok" } else { "no" })),
            "printer.print.resume" => Ok(json!(if self.bench.machine().resume() { "ok" } else { "no" })),
            "printer.print.cancel" => Ok(json!(if self.bench.machine().stop() { "ok" } else { "no" })),
            "printer.print.start" => {
                let mut machine = self.bench.machine();
                let name = params["filename"].as_str().unwrap_or_default().to_owned();
                if !machine.files.contains_key(&name) {
                    return Err((400, "Unable to open file".into()));
                }
                if faults.refuse_start || !machine.start(&name) { busy() } else { Ok(json!("ok")) }
            }
            "printer.gcode.script" => {
                let line = params["script"].as_str().unwrap_or_default();
                let number = |key: &str| line.split_once(key).and_then(|(_, r)| r.split(' ').next()?.parse::<f64>().ok());
                let mut machine = self.bench.machine();
                if line.contains("HEATER=extruder ") {
                    machine.nozzle.1 = number("TARGET=").unwrap_or(0.0);
                } else if line.contains("HEATER=heater_bed ") {
                    machine.bed.1 = number("TARGET=").unwrap_or(0.0);
                } else if line.starts_with("EXCLUDE_OBJECT") {
                    let known: Vec<String> = machine.parts().iter().map(|p| p["name"].as_str().unwrap_or_default().to_owned()).collect();
                    for one in line.lines() {
                        let name = one.strip_prefix("EXCLUDE_OBJECT NAME=").expect("only this form").trim_matches('"').to_uppercase();
                        assert!(known.contains(&name), "a part that is there: {name}");
                        if !machine.skipped.contains(&name) {
                            machine.skipped.push(name);
                        }
                    }
                    machine.skipped.sort();
                } else if let Some(map) = line.strip_prefix("MMU_TTG_MAP MAP=") {
                    let gates = if self.kit == Kit::Hare { 4 } else { 2 };
                    assert!(matches!(self.kit, Kit::Hare | Kit::Plain));
                    let map: Vec<i64> =
                        map.split(' ').next().unwrap_or_default().split(',').map(|n| n.parse().expect("a number")).collect();
                    // it only grumbles in its console when the count is wrong
                    if map.len() == gates && !faults.refuse_start {
                        machine.gates = map;
                    }
                } else if line.starts_with("SAVE_VARIABLE") {
                    assert!(self.kit == Kit::Qidi);
                    for one in line.lines().filter(|_| !faults.refuse_start) {
                        let (key, value) =
                            one.strip_prefix("SAVE_VARIABLE VARIABLE=").and_then(|l| l.split_once(" VALUE=")).expect("only this form");
                        // texts come in two pairs of quotes: one for the line, one for the value
                        let value = match value.strip_prefix("\"'") {
                            Some(text) => json!(text.strip_suffix("'\"").expect("closed quotes")),
                            None => json!(value.parse::<i64>().expect("a number")),
                        };
                        machine.kept.insert(key.into(), value);
                    }
                } else if line.starts_with("M220") {
                    machine.speed = number("S").unwrap_or(100.0) as i64;
                } else {
                    let before = machine.hands.at;
                    by_hand(&mut machine, line).map_err(|words| (400, words.to_owned()))?;
                    if line.lines().any(|l| l.starts_with("G1 ") || l.starts_with("G28")) {
                        // it is "Printing" while it moves and for half a second after that; from a standstill it begins a quarter of a second later
                        let now = Instant::now();
                        let begin = machine.moves.filter(|end| *end > now).unwrap_or(now + Duration::from_millis(250));
                        let way: [f64; 3] = std::array::from_fn(|i| (machine.hands.at[i] - before[i]).abs());
                        // as in many printer.cfg: Z goes no faster than 5 mm/s, whatever it is told. The answer to G28 comes when that is done
                        let time = if line.contains("G28") { 0.0 } else { way[0].max(way[1]) / 100.0 + way[2] / 5.0 };
                        machine.moves = Some(begin + Duration::from_secs_f64(time));
                    }
                }
                Ok(json!("ok"))
            }
            "printer.emergency_stop" => {
                let mut machine = self.bench.machine();
                machine.hands.dead = true;
                machine.hands.homed = [false; 3];
                (machine.nozzle.1, machine.bed.1) = (0.0, 0.0);
                Ok(json!("ok"))
            }
            "printer.firmware_restart" => {
                self.bench.machine().hands.dead = false;
                Ok(json!("ok"))
            }
            _ => Err((-32601, "Method not found".into())),
        }
    }
}

/// As much of Klipper as it takes to move by hand, with the words it refuses with.
fn by_hand(machine: &mut super::Machine, script: &str) -> Result<(), &'static str> {
    let hands = &mut machine.hands;
    if hands.dead {
        return Err("Shutdown due to M112 command");
    }
    for line in script.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        let of = |key: &str| words.iter().skip(1).find_map(|w| w.strip_prefix(key)?.trim_start_matches('=').parse::<f64>().ok());
        match words.first().copied().unwrap_or_default() {
            "G28" => {
                for (i, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
                    if words.len() == 1 || words.contains(&axis) {
                        hands.homed[i] = true;
                        hands.at[i] = [175.0, 175.0, 10.0][i];
                    }
                }
            }
            "G1" => {
                for (i, (axis, most)) in [("X", 350.0), ("Y", 350.0), ("Z", 340.0)].into_iter().enumerate() {
                    let Some(way) = of(axis) else { continue };
                    if !hands.homed[i] {
                        return Err("Must home axis first: 175.000 175.000 10.000 [0.000]");
                    }
                    let new = if hands.relative { hands.at[i] + way } else { way + if i == 2 { hands.offset } else { 0.0 } };
                    if !(if i == 2 { -2.0 } else { 0.0 }..=most).contains(&new) {
                        return Err("Move out of range: 999.000 0.000 0.000 [0.000]");
                    }
                    hands.at[i] = new;
                }
            }
            "M106" => {
                hands.fans.insert("fan".into(), of("S").expect("a power") / 2.55);
            }
            "SET_FAN_SPEED" => {
                assert_eq!(words[1], "FAN=Aux_fan");
                hands.fans.insert("Aux_fan".into(), of("SPEED").expect("a speed") * 100.0);
            }
            "SET_PIN" => {
                assert_eq!(words[1], "PIN=caselight");
                machine.light = of("VALUE") == Some(1.0);
            }
            "M221" => hands.flow = of("S").expect("percent"),
            "SET_GCODE_OFFSET" => hands.offset += of("Z_ADJUST").expect("millimeters"),
            "SET_PRESSURE_ADVANCE" => hands.advance = of("ADVANCE").expect("a number"),
            "SET_VELOCITY_LIMIT" => {
                hands.acceleration = of("ACCEL").unwrap_or(hands.acceleration);
                hands.velocity = of("VELOCITY").unwrap_or(hands.velocity);
            }
            "M104" => machine.nozzle.1 = of("S").unwrap_or(0.0),
            "G90" => hands.relative = false,
            "G91" => hands.relative = true,
            "SAVE_GCODE_STATE" => hands.saved = Some(hands.relative),
            "RESTORE_GCODE_STATE" => hands.relative = hands.saved.ok_or("Unknown g-code state: by_hand")?,
            "M83" | "STATUS" | "M141" | "SET_HEATER_TEMPERATURE" => {}
            "M117" => {}
            "M25" => machine.doing = Doing::Paused,
            other => panic!("Klipper does not know {other}"),
        }
    }
    Ok(())
}

impl Talk<'_> {
    /// Moonraker's own part between the slicer and Spoolman.
    fn spoolman(&self, method: &str, params: &Value, shelf: &super::spoolman::Shelf) -> Result<Value, (i64, String)> {
        let connected = !super::lock(shelf).down;
        match method {
            "server.spoolman.post_spool_id" => self.bench.machine().spool = params["spool_id"].as_i64(),
            "server.spoolman.proxy" => {
                let word = |key: &str| params[key].as_str().unwrap_or_default().to_owned();
                let (ask, path) = (word("request_method"), word("path"));
                if !["GET", "POST", "PUT", "PATCH", "DELETE"].contains(&ask.as_str()) {
                    return Err((400, format!("Invalid HTTP method: {ask}")));
                }
                if ask == "GET" && !params["body"].is_null() {
                    return Err((400, "GET requests cannot have a body".into()));
                }
                if !path.starts_with("/v1/") {
                    return Err((400, "Invalid path, must start with the API version, e.g. /v1".into()));
                }
                let query: Vec<_> =
                    word("query").split('&').filter_map(|p| p.split_once('=')).map(|(k, v)| (http::percent(k), http::percent(v))).collect();
                let answer = if connected { super::spoolman::ask(shelf, &ask, &path, &query, &params["body"]) } else { None };
                let (status, body) = answer.unwrap_or_else(|| (503, json!({"message": "Spoolman server not available"})));
                let words = body["message"].as_str().unwrap_or("HTTP error").to_owned();
                // the first form passes errors on as its own
                if params["use_v2_response"] != true {
                    return if status < 300 { Ok(body) } else { Err((status.into(), words)) };
                }
                return Ok(if status < 300 {
                    json!({"response": body, "response_headers": {}, "error": null})
                } else {
                    json!({"response": null, "error": {"status_code": status, "message": words}})
                });
            }
            _ => {}
        }
        let spool = self.bench.machine().spool;
        Ok(if method == "server.spoolman.status" {
            json!({"spoolman_connected": connected, "pending_reports": [], "spool_id": spool})
        } else {
            json!({"spool_id": spool})
        })
    }
}

fn talk(socket: TcpStream, bench: &Bench, known: bool, kit: Kit) -> io::Result<()> {
    let mut ws = greet(socket, &[])?;
    let mut talk = Talk { bench, kit, known, watched: Vec::new(), sent: Map::new() };
    nonsense(&mut ws, bench)?;
    let mut told = Instant::now();
    let mut ready = !bench.faults().locked;
    let mut spool = bench.machine().spool;
    // a real Klipper carries out one script after the other
    let mut later: Vec<(Instant, Value)> = Vec::new();
    loop {
        if later.first().is_some_and(|(due, _)| *due <= Instant::now()) {
            let (_, value) = later.remove(0);
            let mut answer = json!({"jsonrpc": "2.0", "id": value["id"]});
            match talk.call(value["method"].as_str().unwrap_or_default(), &value["params"]) {
                Ok(result) => answer["result"] = result,
                Err((code, words)) => answer["error"] = json!({"code": code, "message": words}),
            }
            say(&mut ws, answer.to_string())?;
        }
        if let Some(message) = next(&mut ws)?
            && let Ok(text) = message.to_text()
            && let Ok(value) = serde_json::from_str::<Value>(text)
        {
            if let Some(slow) = bench.faults().slow {
                std::thread::sleep(slow);
            }
            if value["method"] == "printer.gcode.script" {
                let (behind, lose) = {
                    let machine = bench.machine();
                    (machine.behind, machine.lose)
                };
                if lose {
                    bench.machine().lost += 1;
                    continue;
                }
                if behind > 0 {
                    let from = later.last().map_or(Instant::now(), |l| l.0);
                    later.push((from + Duration::from_millis(behind), value));
                    continue;
                }
            }
            assert_eq!(value["jsonrpc"], "2.0");
            let mut answer = json!({"jsonrpc": "2.0", "id": value["id"]});
            match talk.call(value["method"].as_str().unwrap_or_default(), &value["params"]) {
                Ok(result) => answer["result"] = result,
                Err((code, words)) => answer["error"] = json!({"code": code, "message": words}),
            }
            say(&mut ws, answer.to_string())?;
        }
        let now_ready = !bench.faults().locked;
        if now_ready != ready {
            ready = now_ready;
            let word = if ready { "notify_klippy_ready" } else { "notify_klippy_shutdown" };
            say(&mut ws, json!({"jsonrpc": "2.0", "method": word}).to_string())?;
        }
        let now_spool = bench.machine().spool;
        if now_spool != spool {
            spool = now_spool;
            say(&mut ws, json!({"jsonrpc": "2.0", "method": "notify_active_spool_set", "params": [{"spool_id": spool}]}).to_string())?;
        }
        if !talk.watched.is_empty() && told.elapsed() > Duration::from_millis(50) {
            told = Instant::now();
            let now = talk.objects();
            let mut change = json!({});
            for name in &talk.watched {
                // only the fields that changed
                let (Some(old), Some(new)) = (talk.sent[name].as_object(), now[name].as_object()) else { continue };
                let part: Map<String, Value> =
                    new.iter().filter(|(k, v)| old.get(*k) != Some(*v)).map(|(k, v)| (k.clone(), v.clone())).collect();
                if !part.is_empty() {
                    change[name] = Value::Object(part);
                }
            }
            talk.sent = now;
            if change.as_object().is_some_and(|c| !c.is_empty()) {
                say(&mut ws, json!({"jsonrpc": "2.0", "method": "notify_status_update", "params": [change, 12.3]}).to_string())?;
            }
        }
    }
}
