//! A Bambu Lab printer in LAN Only Mode: MQTT over TLS, FTPS and the camera of the small models.

use super::http::Line;
use super::mqtt::{self, Handler, Out};
use super::tls::{Encrypted, Encryption, Identity, resumed};
use super::{Bench, Doing, LAYERS, Machine, Ports, Standin};
use crate::model::Family;
use serde_json::{Map, Value, json};
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

pub const CODE: &str = "a1b2c3d4";

struct Model {
    name: &'static str,
    product: &'static str,
    serial: &'static str,
    /// Sends only what changed, does not know the newer fields, has the camera on a port of its own.
    small: bool,
}

const MODELS: [Model; 3] = [
    Model { name: "bambu-a1", product: "Bambu Lab A1", serial: "03919A000000000", small: true },
    Model { name: "bambu-p2s", product: "Bambu Lab P2S", serial: "22E8BJ000000000", small: false },
    // with two AMS 2 Pro and an AMS HT, the first of them drying
    Model { name: "bambu-h2s", product: "Bambu Lab H2S", serial: "0938BJ000000000", small: false },
];

pub fn start(name: &str, mut ports: Ports) -> io::Result<Standin> {
    let model = MODELS.iter().find(|m| m.name == name).ok_or(io::ErrorKind::NotFound)?;
    let bench = Bench::new();
    // the small ones only know TLS 1.2
    let encryption = Encryption::new(Identity::new(model.serial)?, model.small)?;
    let secure = encryption.clone();
    let mqtt = bench.tcp(ports.next(), move |socket, bench| {
        let mut line = secure.accept(socket)?;
        line.sock.set_read_timeout(Some(Duration::from_millis(15)))?;
        let mut talk = Talk { bench: bench.clone(), model, sent: Map::new(), told: Instant::now(), hang_up: false };
        mqtt::serve(&mut line, bench, &mut talk)
    })?;
    let secure = encryption.clone();
    let ftps = bench.tcp(ports.next(), move |mut socket, bench| {
        if bench.faults().too_many {
            return socket.write_all(b"421 There are too many connections from your internet address.\r\n");
        }
        ftp(Some(&secure), socket, bench, |user, password| user == "bblp" && password == CODE)
    })?;
    let secure = encryption.clone();
    let camera = bench.tcp(ports.next(), move |socket, bench| pictures(&mut secure.accept(socket)?, bench))?;
    let connect = json!({"code": CODE, "serial": model.serial, "ports": {"mqtt": mqtt, "ftps": ftps, "camera": camera}});
    let mut standin = Standin::new(model.name, Family::Bambu, bench, connect);
    standin.new_certificate =
        Some(Box::new(move || encryption.show(Identity::new(model.serial).expect("a certificate")).expect("settings")));
    Ok(standin)
}

struct Talk {
    bench: Bench,
    model: &'static Model,
    /// What the client knows already.
    sent: Map<String, Value>,
    told: Instant,
    hang_up: bool,
}

impl Talk {
    fn topic(&self) -> String {
        format!("device/{}/report", self.model.serial)
    }

    fn report(&self) -> Map<String, Value> {
        let faults = self.bench.faults();
        let machine = self.bench.machine();
        let mut out = json!({
            "command": "push_status",
            "gcode_state": match machine.doing {
                Doing::Idle => "IDLE",
                Doing::Preparing => "PREPARE",
                Doing::Printing => "RUNNING",
                Doing::Paused => "PAUSE",
                Doing::Stopping => "RUNNING",
                Doing::Finished => "FINISH",
                Doing::Stopped | Doing::Failed => "FAILED",
            },
            "print_error": if machine.doing == Doing::Stopped { 0x0300_400C } else { machine.error },
            "stg_cur": match &machine.feeding { Some((true, ..)) => 24, Some(_) => 22, None if machine.doing == Doing::Preparing => 2, None => 0 },
            "mc_percent": machine.percent as i64,
            "mc_remaining_time": (machine.left() / 60.0).ceil() as i64,
            "layer_num": machine.layer(),
            "total_layer_num": if machine.doing == Doing::Idle { 0 } else { LAYERS },
            "subtask_name": machine.file.trim_end_matches(".gcode.3mf"),
            "gcode_file": machine.file,
            "nozzle_temper": (machine.nozzle.0 * 16.0).round() / 16.0,
            "nozzle_target_temper": machine.nozzle.1,
            "bed_temper": (machine.bed.0 * 16.0).round() / 16.0,
            "bed_target_temper": machine.bed.1,
            "chamber_temper": 5,
            "spd_mag": machine.speed,
            "spd_lvl": 2,
            "sdcard": !faults.no_card,
            "home_flag": if faults.no_card { 0 } else { 0x100 } | i64::from(machine.refill) << 10 | (0..3).map(|i| i64::from(machine.hands.homed[i]) << i).sum::<i64>(),
            "hms": [],
            "lights_report": [{"node": "chamber_light", "mode": if machine.light { "on" } else { "off" }}],
            "wifi_signal": "-48dBm",
            "s_obj": machine.skipped.iter().filter_map(|id| id.parse::<i64>().ok()).collect::<Vec<_>>(),
        });
        let trays = json!([
            {"id": "0", "tray_type": "PLA", "tray_color": "76D9F4FF", "cols": ["76D9F4FF"], "remain": 100, "nozzle_temp_min": "190", "nozzle_temp_max": "240", "tag_uid": "0000000000000000"},
            {"id": "1", "tray_type": "PETG", "tray_color": "FFF144FF", "cols": ["FFF144FF"], "remain": 40, "nozzle_temp_min": "230", "nozzle_temp_max": "270", "tag_uid": "DE6CF07300000100"},
            {"id": "2", "tray_type": "PLA", "tray_color": "000000FF", "cols": ["000000FF"], "remain": 10, "tag_uid": "0000000000000000"},
            {"id": "3"}
        ]);
        out["ams"] = json!({"ams": [{"id": "0", "humidity": "5", "temp": "0.0", "tray": trays}], "ams_exist_bits": "1", "tray_exist_bits": "7", "tray_now": if machine.doing == Doing::Printing { "1" } else { machine.loaded.as_deref().unwrap_or("255") }, "version": 2});
        if self.model.name == "bambu-h2s" {
            let dries = |unit: i64| machine.drying.get(&unit).copied().unwrap_or(0);
            let spool = |id: &str, kind: &str, color: &str, rest: i64| json!({"id": id, "tray_type": kind, "tray_color": color, "cols": [color], "remain": rest, "tray_sub_brands": format!("{kind} Basic"), "tag_uid": "DE6CF07300000100", "nozzle_temp_min": "220", "nozzle_temp_max": "260"});
            out["ams"] = json!({"ams": [
                {"id": "0", "info": "2003", "humidity": "4", "humidity_raw": "22", "temp": "55.5", "dry_time": 95, "tray": [spool("0", "PLA", "FF0000FF", 80), spool("1", "PLA", "FF0000FF", 100), {"id": "2"}, {"id": "3"}]},
                {"id": "1", "info": "2003", "humidity": "1", "humidity_raw": "71", "temp": "24.0", "dry_time": 0, "tray": [spool("0", "PETG", "00FF00FF", 3), {"id": "1"}, {"id": "2"}, {"id": "3"}]},
                {"id": "128", "info": "2004", "humidity": "5", "humidity_raw": "15", "temp": "25.0", "dry_time": dries(128), "tray": [spool("0", "PA-CF", "101010FF", 50)]}
            ], "ams_exist_bits": "10003", "tray_exist_bits": "10013", "tray_now": if machine.doing == Doing::Printing { "0" } else { machine.loaded.as_deref().unwrap_or("255") }});
        }
        let external = json!({"id": "254", "tray_type": "PLA", "tray_color": "FFFFFFFF", "remain": 0});
        let turns = |fan: &str| machine.hands.fans.get(fan).copied().unwrap_or(0.0);
        if self.model.small {
            out["vt_tray"] = external;
            // 0 to 15, as texts
            for (key, fan) in [("cooling_fan_speed", "P1"), ("big_fan1_speed", "P2"), ("big_fan2_speed", "P3")] {
                out[key] = json!(((turns(fan) * 0.15).round() as i64).to_string());
            }
        } else {
            let part = |number: i64| json!({"id": number << 4, "func": number, "range": 100 << 16, "state": turns(&format!("P{number}")).round() as i64});
            // and a flap, which is no fan
            let parts = [part(1), part(2), part(3), json!({"id": 0x11, "func": 0, "range": 1 << 16, "state": 0})];
            out["device"] = json!({"airduct": {"modeCur": 0, "parts": parts}});
            out["vir_slot"] = json!([external]);
            // bit 29 set: other programs may not give orders
            out["plate_idx"] = json!(machine.plate);
            out["fun"] = json!(if faults.locked { "60029FD1A3FF9CB7" } else { "60029FD183FF9CB7" });
            out["ipcam"] = json!({"rtsp_url": "rtsps://10.0.0.9:322/streaming/live/1"});
        }
        match out {
            Value::Object(map) => map,
            _ => Map::new(),
        }
    }

    fn say(&self, value: &Value) -> Out {
        vec![(self.topic(), value.to_string().into_bytes())]
    }

    fn order(&mut self, section: &str, body: &Value) -> Out {
        let command = body["command"].as_str().unwrap_or_default();
        let faults = self.bench.faults();
        let mut answer = json!({"command": command, "sequence_id": body["sequence_id"]});
        let number = body["sequence_id"].as_str().and_then(|n| n.parse::<u64>().ok()).unwrap_or(0);
        assert!(number > 0 && number < 1 << 31 && !(20_000..30_000).contains(&number), "numbers of orders: {number}");
        if faults.locked && section != "info" && section != "pushing" {
            crate::json::merge(&mut answer, json!({"result": "failed", "reason": "mqtt message verify failed", "err_code": 84_033_543}));
            return self.say(&json!({section: answer}));
        }
        if !matches!(section, "info" | "pushing") {
            self.bench.note(body.clone());
        }
        let mut fine = true;
        if !faults.ignore_orders {
            let mut machine = self.bench.machine();
            let line = body["param"].as_str().unwrap_or_default();
            match (section, command) {
                ("info", "get_version") => {
                    answer["module"] = json!([{"name": "ota", "product_name": self.model.product, "sw_ver": "01.05.00.00", "sn": self.model.serial}, {"name": "ams/0", "sw_ver": "1"}]);
                }
                ("pushing", "pushall") => {
                    drop(machine);
                    self.sent = self.report();
                    let mut all = Value::Object(self.sent.clone());
                    all["msg"] = json!(0);
                    return self.say(&json!({"print": all}));
                }
                ("print", "pause") => drop(machine.pause()),
                ("print", "resume") => drop(machine.resume()),
                ("print", "stop") => drop(machine.stop()),
                // the newer words: 255 as the place takes out what is there
                ("print", "ams_change_filament") => {
                    let number = |key: &str| body[key].as_i64().unwrap_or_else(|| panic!("{key} is a number"));
                    assert!((150..=300).contains(&number("tar_temp")) && (150..=300).contains(&number("curr_temp")), "how hot: {body}");
                    if number("slot_id") == 255 {
                        assert_eq!(number("target"), 255);
                        machine.feed(false, "");
                    } else {
                        let flat = if number("ams_id") >= 128 { number("ams_id") } else { number("ams_id") * 4 + number("slot_id") };
                        assert_eq!(number("target"), flat);
                        machine.feed(true, &flat.to_string());
                    }
                }
                ("print", "ams_filament_drying") => {
                    let number = |key: &str| body[key].as_i64().unwrap_or_else(|| panic!("{key} is a number"));
                    assert!(body["rotate_tray"].is_boolean() && body["filament"].is_string() && number("humidity") == 0);
                    if number("mode") == 0 {
                        machine.drying.remove(&number("ams_id"));
                    } else {
                        assert!((40..=85).contains(&number("temp")) && (1..=24).contains(&number("duration")) && number("cooling_temp") >= 40, "{body}");
                        machine.drying.insert(number("ams_id"), number("duration") * 60);
                    }
                }
                ("print", "ams_get_rfid") => assert!(body["ams_id"].is_i64() && body["slot_id"].is_i64() && machine.loaded.is_none()),
                ("print", "gcode_line") => gcode(&mut machine, line),
                ("print", "back_to_center") => machine.hands.homed = [true; 3],
                ("print", "xyz_ctrl") => {
                    let i = "XYZ".find(body["axis"].as_str().expect("an axis")).expect("an axis");
                    let step = [1.0, 10.0][body["mode"].as_u64().expect("a step") as usize];
                    machine.hands.at[i] += step * body["dir"].as_f64().expect("a direction");
                }
                ("print", "set_fan") => {
                    machine.hands.fans.insert(format!("P{}", body["fan_index"]), body["speed"].as_f64().expect("percent"));
                }
                ("print", "print_speed") => machine.speed = [50, 100, 124, 166][line.parse::<usize>().unwrap_or(2) - 1],
                ("print", "clean_print_error") => machine.error = 0,
                ("print", "print_option") => machine.refill = body["auto_switch_filament"].as_bool().expect("true or false"),
                ("print", "skip_objects") => {
                    let file = machine.files.get(&machine.file).cloned().unwrap_or_default();
                    let known = marks(&file, machine.plate);
                    for id in body["obj_list"].as_array().expect("a list") {
                        let id = id.as_i64().expect("numbers");
                        assert!(known.contains(&id), "a part of this plate: {id}, there are {known:?}");
                        if !machine.skipped.contains(&id.to_string()) {
                            machine.skipped.push(id.to_string());
                        }
                    }
                }
                ("system", "ledctrl") => machine.light = body["led_mode"] == "on",
                ("print", "project_file") => {
                    let url = body["url"].as_str().unwrap_or_default();
                    let name = url.strip_prefix(if self.model.small { "file:///sdcard/" } else { "ftp:///" });
                    let there = name.is_some_and(|n| machine.files.contains_key(n));
                    let plate = body["param"].as_str().is_some_and(|p| p.starts_with("Metadata/plate_") && p.ends_with(".gcode"));
                    fine = !faults.refuse_start && plate && !machine.doing.has_job();
                    machine.plate = body["param"]
                        .as_str()
                        .and_then(|p| p.strip_prefix("Metadata/plate_")?.strip_suffix(".gcode")?.parse().ok())
                        .unwrap_or(0);
                    match name {
                        Some(name) if fine && there => drop(machine.start(name)),
                        // it agrees first and finds out afterwards
                        _ if fine => {
                            machine.doing = Doing::Failed;
                            machine.error = 0x0500_C010;
                        }
                        _ => {}
                    }
                }
                _ => fine = false,
            }
        }
        answer["result"] = json!(if fine { "success" } else { "fail" });
        answer["reason"] = json!(if fine { "success" } else { "printer said no" });
        if faults.hang_up_after_start && command == "project_file" {
            self.hang_up = true;
            return Out::new();
        }
        self.say(&json!({section: answer}))
    }
}

/// The numbers in the print code of one plate, as the printer finds them.
fn marks(file: &[u8], plate: u32) -> Vec<i64> {
    let mut file = io::Cursor::new(file);
    let Ok(zip) = crate::zip::Zip::open(&mut file) else { return Vec::new() };
    let code = zip.head(&mut file, &format!("Metadata/plate_{plate}.gcode"), 64 << 10).ok().flatten().unwrap_or_default();
    let text = String::from_utf8_lossy(&code).into_owned();
    let list = text.lines().find_map(|l| l.strip_prefix("; model label id: ")).unwrap_or_default();
    list.split(',').filter_map(|n| n.trim().parse().ok()).collect()
}

fn gcode(machine: &mut Machine, lines: &str) {
    // only with its own ends switched on, and put back as it was
    let guarded = lines.contains("M211 X1 Y1 Z1") && lines.contains("M1002 push_ref_mode") && lines.ends_with("M1002 pop_ref_mode\nM211 R\n");
    for line in lines.lines() {
        let number = |letter: char| line.split_once(letter).and_then(|(_, d)| d.split_whitespace().next()?.parse::<f64>().ok());
        let degrees = number('S').unwrap_or(0.0);
        match line.split(' ').next() {
            Some("M104") => machine.nozzle.1 = degrees,
            Some("M140") => machine.bed.1 = degrees,
            Some("M106") => {
                let fan = line.split(' ').nth(1).expect("which fan").to_owned();
                machine.hands.fans.insert(fan, degrees / 2.55);
            }
            Some("G28") => machine.hands.homed = [true; 3],
            Some("G1") => {
                assert!(guarded, "{lines}");
                for (i, axis) in ['X', 'Y', 'Z'].into_iter().enumerate() {
                    machine.hands.at[i] += number(axis).unwrap_or(0.0);
                }
            }
            _ => {}
        }
    }
}

impl Handler for Talk {
    fn greet(&mut self, _: &str, user: &str, password: &str) -> u8 {
        let faults = self.bench.faults();
        if faults.too_many {
            return 3;
        }
        if user == "bblp" && password == CODE && !faults.wrong_secret { 0 } else { 5 }
    }

    fn message(&mut self, topic: &str, body: &[u8]) -> Out {
        assert_eq!(topic, format!("device/{}/request", self.model.serial));
        let value: Value = serde_json::from_slice(body).expect("orders are JSON");
        value.as_object().expect("orders are objects").iter().flat_map(|(section, body)| self.order(section, body)).collect()
    }

    fn tick(&mut self) -> Out {
        if self.sent.is_empty() || self.told.elapsed() < Duration::from_millis(60) {
            return Out::new();
        }
        self.told = Instant::now();
        let now = self.report();
        let mut change: Map<String, Value> = if self.model.small {
            now.iter().filter(|(k, v)| self.sent.get(*k) != Some(*v)).map(|(k, v)| (k.clone(), v.clone())).collect()
        } else {
            now.clone()
        };
        self.sent = now;
        if change.is_empty() {
            return Out::new();
        }
        change.insert("command".into(), json!("push_status"));
        change.insert("msg".into(), json!(i32::from(self.model.small)));
        self.say(&json!({"print": change}))
    }

    fn hang_up(&mut self) -> bool {
        self.hang_up
    }
}

fn read_line(line: &mut dyn Line) -> io::Result<Option<String>> {
    let mut out = Vec::new();
    let mut byte = [0];
    while line.read(&mut byte)? == 1 {
        if byte[0] == b'\n' {
            return Ok(Some(String::from_utf8_lossy(&out).trim_end().to_owned()));
        }
        out.push(byte[0]);
    }
    Ok(None)
}

/// An FTP server for one client, encrypted from the first byte when `secure` is given.
pub(super) fn ftp(secure: Option<&Encryption>, socket: TcpStream, bench: &Bench, knows: impl Fn(&str, &str) -> bool) -> io::Result<()> {
    let mut plain;
    let mut coded: Encrypted;
    let line: &mut dyn Line = match secure {
        Some(secure) => {
            coded = secure.accept(socket)?;
            &mut coded
        }
        None => {
            plain = socket;
            &mut plain
        }
    };
    line.write_all(b"220-Welcome\r\n220 (vsFTPd 3.0.5)\r\n")?;
    let (mut user, mut inside, mut protected) = (String::new(), false, false);
    let mut data: Option<TcpListener> = None;
    while let Some(text) = read_line(line)? {
        let (command, rest) = text.split_once(' ').unwrap_or((&text, ""));
        let faults = bench.faults();
        if let Some(slow) = faults.slow {
            std::thread::sleep(slow);
        }
        let answer = match command {
            "USER" => {
                user = rest.to_owned();
                "331 Please specify the password.".to_owned()
            }
            "PASS" => {
                inside = knows(&user, rest) && !faults.wrong_secret;
                if inside { "230 Login successful." } else { "530 Login incorrect." }.to_owned()
            }
            "QUIT" => return line.write_all(b"221 Goodbye.\r\n"),
            _ if !inside => "530 Please login with USER and PASS.".to_owned(),
            "PBSZ" => "200 PBSZ set to 0.".to_owned(),
            "PROT" => {
                protected = rest == "P";
                "200 PROT now Private.".to_owned()
            }
            "TYPE" => "200 Switching to Binary mode.".to_owned(),
            "PASV" => {
                let listener = TcpListener::bind("127.0.0.1:0")?;
                let port = listener.local_addr()?.port();
                data = Some(listener);
                // the address in here is of no use, as on the real ones
                format!("227 Entering Passive Mode (0,0,0,0,{},{}).", port >> 8, port & 255)
            }
            "SIZE" => match bench.machine().files.get(rest.trim_start_matches('/')) {
                Some(file) => format!("213 {}", file.len()),
                None => "550 Could not get file size.".to_owned(),
            },
            "DELE" => match bench.machine().files.remove(rest.trim_start_matches('/')) {
                Some(_) => "250 Delete operation successful.".to_owned(),
                None => "550 Delete operation failed.".to_owned(),
            },
            "RETR" => {
                let Some(listener) = data.take() else {
                    line.write_all(b"425 Use PORT or PASV first.\r\n")?;
                    continue;
                };
                let (socket, _) = listener.accept()?;
                let Some(file) = bench.machine().files.get(rest.trim_start_matches('/')).cloned() else {
                    line.write_all(b"550 Failed to open file.\r\n")?;
                    continue;
                };
                line.write_all(b"150 Opening BINARY mode data connection.\r\n")?;
                line.flush()?;
                match secure {
                    Some(secure) => {
                        let mut coded = secure.accept(socket)?;
                        if !resumed(&coded) {
                            line.write_all(b"522 SSL connection failed; session reuse required\r\n")?;
                            continue;
                        }
                        coded.write_all(&file)?;
                        coded.conn.send_close_notify();
                        coded.flush()?;
                    }
                    None => { socket }.write_all(&file)?,
                }
                "226 Transfer complete.".to_owned()
            }
            "STOR" if faults.no_card => "553 Could not create file.".to_owned(),
            "STOR" => {
                let Some(listener) = data.take() else {
                    line.write_all(b"425 Use PORT or PASV first.\r\n")?;
                    continue;
                };
                let (socket, _) = listener.accept()?;
                let _guard = bench.line().guard(&socket);
                line.write_all(b"150 Ok to send data.\r\n")?;
                line.flush()?;
                let taken = match secure {
                    Some(secure) if protected => {
                        let mut coded = secure.accept(socket)?;
                        if !resumed(&coded) {
                            line.write_all(b"522 SSL connection failed; session reuse required: see require_ssl_reuse option in vsftpd.conf man page\r\n")?;
                            continue;
                        }
                        store(&mut coded, bench)?
                    }
                    Some(_) => {
                        line.write_all(b"521 Data connections must be encrypted.\r\n")?;
                        continue;
                    }
                    None => store(&mut { socket }, bench)?,
                };
                match taken {
                    None => return Ok(()),
                    Some(_) if faults.full => "552 Disk full.".to_owned(),
                    Some(mut file) => {
                        if faults.lose_bytes {
                            file.truncate(file.len() / 2);
                        }
                        bench.machine().files.insert(rest.trim_start_matches('/').to_owned(), file);
                        "226 Transfer complete.".to_owned()
                    }
                }
            }
            _ => "500 Unknown command.".to_owned(),
        };
        line.write_all(format!("{answer}\r\n").as_bytes())?;
        line.flush()?;
    }
    Ok(())
}

/// Reads until the client is done. A full printer notices after the first part and hangs up.
fn store(data: &mut dyn Line, bench: &Bench) -> io::Result<Option<Vec<u8>>> {
    if bench.faults().full {
        let mut some = [0; 4096];
        let _ = data.read(&mut some)?;
        return Ok(Some(Vec::new()));
    }
    super::take_file(data, u64::MAX, bench)
}

fn pictures(line: &mut Encrypted, bench: &Bench) -> io::Result<()> {
    let mut hello = [0; 80];
    line.read_exact(&mut hello)?;
    let text = |at: usize| String::from_utf8_lossy(&hello[at..at + 32]).trim_end_matches('\0').to_owned();
    let right = hello[..8] == [0x40, 0, 0, 0, 0, 0x30, 0, 0] && text(16) == "bblp" && text(48) == CODE && !bench.faults().wrong_secret;
    if !right {
        return Ok(());
    }
    for id in 0.. {
        let picture = crate::camera::test_picture(id);
        let mut head = (picture.len() as u32).to_le_bytes().to_vec();
        head.extend_from_slice(&[0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0]);
        line.write_all(&head)?;
        line.write_all(&picture)?;
        line.flush()?;
        if bench.stop.wait(Duration::from_millis(20)).is_err() {
            break;
        }
    }
    Ok(())
}
