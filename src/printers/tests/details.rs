//! What is special about single printers, and finding them.

#![cfg(feature = "standins")]

mod common;
use common::*;
use printers::find::dns::{self, Data, Name, Record};
use printers::find::{Found, Places, scan};
use printers::net::Net;
use printers::net::stop::Stop;
use printers::net::tls::Trust;
use printers::net::url::Place;
use printers::standin::tls::{Encryption, Identity};
use printers::standin::{Doing, Standin};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddrV4, TcpListener, UdpSocket};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

fn done(stage: &Stage, options: Value) -> Value {
    let end = stage.end_of(&send_job(stage, 2000, true, options));
    assert_eq!(end["state"], "done", "{end}");
    end
}

#[test]
fn a_k2_plus_prints_from_the_chosen_slots() {
    let stage = Stage::online("creality-k2");
    let now = stage.now();
    assert_eq!((now["info"]["model"].as_str(), now["status"]["storage"]["free"].as_u64()), (Some("K2 Plus"), Some(5000 << 20)));
    let labels: Vec<_> = now["status"]["slots"].as_array().unwrap().iter().map(|s| (s["label"].as_str().unwrap(), &s["filled"])).collect();
    assert_eq!(
        labels,
        [("Spool holder", &json!(true)), ("1A", &json!(true)), ("1B", &json!(true)), ("1C", &json!(false)), ("1D", &json!(true))]
    );
    // the first filament is not used, the second comes from 1D, the sixth from 1B
    let mut filaments = vec![json!({}); 6];
    filaments[1] = json!({"slot": "1-3"});
    filaments[5] = json!({"slot": "1-1"});
    done(&stage, json!({"filaments": filaments, "level_bed": false, "timelapse": true}));
    let machine = stage.printer.machine();
    let path = "/mnt/UDISK/printer_data/gcodes/My_box.gcode";
    assert_eq!(
        machine.order("colorMatch").unwrap(),
        &json!({"path": path, "list": [
            {"id": "T1B", "type": "ABS", "color": "#00000ff", "boxId": 1, "materialId": 3}, {"id": "T2B", "type": "PETG", "color": "#000ff00", "boxId": 1, "materialId": 1}
        ]})
    );
    assert_eq!(machine.order("multiColorPrint").unwrap(), &json!({"gcode": path, "enableSelfTest": 0}));
    assert_eq!(machine.order("videoElapse"), Some(&json!(1)));
    let place = |key: &str| machine.orders.iter().position(|o| o.get(key).is_some()).unwrap();
    assert!(place("videoElapse") < place("colorMatch") && place("colorMatch") < place("multiColorPrint"));
}

#[test]
fn a_k2_plus_prints_from_the_spool_holder() {
    let stage = Stage::online("creality-k2");
    done(&stage, json!({"filaments": [{"slot": "0-0"}]}));
    assert_eq!(stage.printer.machine().order("opGcodeFile"), Some(&json!("printprt:/mnt/UDISK/printer_data/gcodes/My_box.gcode")));
    stage.act("stop", json!({}));
    stage.reach(&["stopped"]);
    let end = stage.end_of(&send_job(&stage, 2000, true, json!({"filaments": [{"slot": "0-0"}, {"slot": "1-0"}]})));
    assert_eq!(end["error"]["kind"], "unsupported", "{end}");
    // the file is there; only the start did not work
    assert_eq!((&end["error"]["extra"]["sent"], stage.printer.machine().doing), (&json!(true), Doing::Stopped));
}

#[test]
fn a_k1_hangs_up_after_the_start_and_has_no_boxes() {
    let stage = Stage::with("creality-k1c", |f| (f.hang_up_after_start, f.touchy_boxes) = (true, true));
    stage.connect();
    stage.link("online");
    done(&stage, json!({}));
    assert_eq!(stage.printer.machine().order("opGcodeFile"), Some(&json!("printprt:/usr/data/printer_data/gcodes/My_box.gcode")));
    assert_eq!(stage.now()["state"], "online");
    let lost = stage.log.lock().unwrap().iter().filter(|(k, v)| k == "printer_link" && v["state"] == "waiting").count();
    assert_eq!(lost, 0, "nobody has to hear of it");
}

#[test]
fn orders_that_are_ignored_are_told() {
    for name in ["creality-k2", "moonraker-k2", "bambu-a1"] {
        let stage = Stage::online(name);
        stage.printer.faults(|f| f.ignore_orders = true);
        let end = stage.end_of(&send_job(&stage, 2000, true, json!({})));
        // Moonraker starts by itself as part of the upload, the others have to be asked
        if name != "moonraker-k2" {
            assert_eq!((&end["state"], &end["error"]["kind"]), (&json!("error"), &json!("timeout")), "{name}: {end}");
        }
    }
    let stage = Stage::online("creality-k2");
    done(&stage, json!({}));
    stage.printer.faults(|f| f.ignore_orders = true);
    let reply = stage.act("pause", json!({}));
    assert_eq!((&reply["ok"], &reply["error"]["kind"]), (&json!(false), &json!("busy")));
}

#[test]
fn a_k2_plus_over_moonraker() {
    let stage = Stage::online("moonraker-k2");
    let now = stage.now();
    let slots: Vec<_> = now["status"]["slots"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["id"].as_str().unwrap(), s["material"].as_str().unwrap(), &s["filled"]))
        .collect();
    assert_eq!(
        slots,
        [
            ("T1A", "PLA", &json!(true)),
            ("T1B", "PETG", &json!(true)),
            ("T1C", "", &json!(false)),
            ("T1D", "", &json!(false)),
            ("rack", "", &Value::Null)
        ]
    );
    assert_eq!(stage.act("chamber", json!({"degrees": 50}))["ok"], true);
    assert_eq!(stage.printer.machine().orders.last().unwrap()["params"]["script"], "M141 S50");
}

#[test]
fn klipper_stops_and_comes_back() {
    let stage = Stage::online("moonraker");
    stage.printer.faults(|f| f.locked = true);
    stage.reach(&["offline"]);
    assert_eq!(stage.act("nozzle", json!({"degrees": 100}))["ok"], false);
    let end = stage.end_of(&send_job(&stage, 2000, true, json!({})));
    assert_eq!(end["error"]["kind"], "busy", "{end}");
    stage.printer.faults(|f| f.locked = false);
    stage.reach(&["idle"]);
}

#[test]
fn moonraker_with_name_and_password() {
    let mut stage = Stage::new("moonraker-key");
    stage.printer.connect["key"] = json!("");
    (stage.printer.connect["user"], stage.printer.connect["password"]) = (json!("tester"), json!("open-sesame"));
    stage.connect();
    stage.link("online");
    done(&stage, json!({}));
    stage.printer.connect["password"] = json!("wrong-one");
    stage.connect();
    assert_eq!(stage.link("refused")["error"]["kind"], "secret");
}

#[test]
fn a_damaged_file_is_noticed() {
    for name in ["moonraker", "bambu-a1"] {
        let stage = Stage::with(name, |f| f.lose_bytes = true);
        stage.connect();
        stage.link("online");
        let end = stage.end_of(&send_job(&stage, 200_000, true, json!({})));
        assert_eq!((&end["error"]["kind"], stage.printer.machine().doing), (&json!("lost"), Doing::Idle), "{name}: {end}");
    }
}

#[test]
fn an_a1_prints_from_the_chosen_slots() {
    let stage = Stage::online("bambu-a1");
    let now = stage.now();
    assert_eq!((&now["info"]["model"], &now["status"]["slots"][1]["label"]), (&json!("A1"), &json!("A2")));
    done(&stage, json!({"filaments": [{"slot": "1"}, {}, {"slot": "2"}], "level_bed": true}));
    let machine = stage.printer.machine();
    let order = machine.orders.last().unwrap();
    assert_eq!(
        (&order["ams_mapping"], &order["use_ams"], &order["url"]),
        (&json!([1, -1, 2]), &json!(true), &json!("file:///sdcard/My_box.gcode.3mf"))
    );
    assert_eq!((&order["subtask_name"], &order["param"]), (&json!("My box"), &json!("Metadata/plate_1.gcode")));
}

#[test]
fn without_developer_mode_a_bambu_only_shows_its_state() {
    // the newer ones say so, the A1 only refuses
    for name in ["bambu-p2s", "bambu-a1"] {
        let stage = Stage::with(name, |f| f.locked = true);
        stage.connect();
        stage.link("online");
        let reply = stage.act("nozzle", json!({"degrees": 200}));
        assert_eq!(reply["error"]["kind"], "locked", "{name}: {reply}");
        assert!(reply["error"].to_string().contains("Developer Mode"));
        stage.until("the note", 5, || stage.now()["status"]["problems"][0]["code"] == "developer-mode");
        let end = stage.end_of(&send_job(&stage, 2000, true, json!({})));
        assert_eq!(end["error"]["kind"], "locked", "{name}: {end}");
        assert!(stage.printer.machine().files.is_empty(), "{name}: nothing was sent in vain");
    }
}

#[test]
fn a_bambu_without_card_or_with_too_many_friends() {
    let stage = Stage::with("bambu-a1", |f| f.no_card = true);
    stage.connect();
    stage.link("online");
    assert_eq!(stage.end_of(&send_job(&stage, 2000, false, json!({})))["error"]["kind"], "storage");
    let stage = Stage::online("bambu-a1");
    stage.printer.faults(|f| f.too_many = true);
    let end = stage.end_of(&send_job(&stage, 2000, false, json!({})));
    assert_eq!((&end["error"]["kind"], end["error"]["text"].as_str().unwrap().contains("Too many")), (&json!("busy"), true), "{end}");
}

#[test]
fn a_bambu_takes_only_sliced_projects_and_its_own_serial_number() {
    let mut stage = Stage::online("bambu-a1");
    let path = stage.dir.join("plain.gcode");
    std::fs::write(&path, "G28\n").unwrap();
    let job = stage.call("printers.send", json!({"id": "bambu-a1", "file": path, "start": true}));
    assert_eq!(stage.end_of(&job)["error"]["kind"], "file");
    // plate 2 is not in the file
    assert_eq!(stage.end_of(&send_job(&stage, 100, true, json!({"plate": 2})))["error"]["kind"], "file");
    stage.printer.connect["serial"] = json!("03919A000000009");
    stage.connect();
    assert_eq!(stage.link("refused")["error"]["kind"], "wrong_printer");
    // without a serial number the certificate tells it
    stage.printer.connect["serial"] = json!("");
    stage.connect();
    assert_eq!(stage.link("online")["info"]["serial"], "03919A000000000");
}

#[test]
fn a_print_that_fails_after_the_start_is_told() {
    let stage = Stage::online("bambu-a1");
    stage.printer.faults(|f| f.hang_up_after_start = true);
    let end = stage.end_of(&send_job(&stage, 2000, true, json!({})));
    // the connection broke right after the order: the app must not claim either way
    assert_eq!((&end["state"], &end["error"]["extra"]["sent"]), (&json!("error"), &json!(true)), "{end}");
}

#[test]
fn asleep_and_awake() {
    let stage = Stage::online("creality-k2");
    stage.call("printers.sleep", json!({}));
    stage.link("asleep");
    stage.call("printers.wake", json!({}));
    stage.link("online");
    stage.reach(&["idle"]);
}

#[test]
fn what_is_at_an_address() {
    for (name, family) in [
        ("creality-k2", "creality"),
        ("creality-new", "creality"),
        ("moonraker", "moonraker"),
        ("moonraker-key", "moonraker"),
        ("bambu-a1", "bambu"),
    ] {
        let stage = Stage::new(name);
        let job = stage.call("printers.probe", json!({"address": "127.0.0.1", "ports": stage.printer.connect["ports"]}));
        let found = stage.event("printer_probe", &job, |_| true);
        assert_eq!(found["printers"][0]["family"], family, "{name}: {found}");
    }
    let stage = Stage::new("moonraker");
    let nobody = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let ports: Value = ["http", "https", "mqtt", "moonraker", "fluidd"]
        .iter()
        .map(|p| ((*p).to_owned(), json!(nobody)))
        .collect::<serde_json::Map<_, _>>()
        .into();
    let job = stage.call("printers.probe", json!({"address": "127.0.0.1", "ports": ports}));
    assert_eq!(stage.event("printer_probe", &job, |_| true)["error"]["kind"], "unreachable");
}

#[test]
fn finds_printers_that_answer_and_that_announce_themselves() {
    // a printer that answers questions about services
    let answering = UdpSocket::bind("127.0.0.1:0").unwrap();
    let mdns = answering.local_addr().unwrap().port();
    answering.set_read_timeout(Some(Duration::from_millis(100))).unwrap();
    let spare = UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let stop = Stop::new();
    let found = Mutex::new(Vec::<Found>::new());
    thread::scope(|scope| {
        scope.spawn(|| {
            let mut packet = [0; 2000];
            while !stop.is_stopped() {
                let Ok((size, from)) = answering.recv_from(&mut packet) else { continue };
                let asked = dns::questions(&packet[..size]).unwrap();
                let record = |name: &str, data| Record { name: Name::new(name), data, ttl: 60 };
                let mut out = Vec::new();
                if asked.iter().any(|(n, _)| n.is("_services._dns-sd._udp.local")) {
                    out.push(record("_services._dns-sd._udp.local", Data::Ptr(Name::new("_Creality-AABBCC._udp.local"))));
                }
                if asked.iter().any(|(n, _)| n.is("_moonraker._tcp.local")) {
                    out.push(record("_moonraker._tcp.local", Data::Ptr(Name::new("Voron._moonraker._tcp.local"))));
                }
                // the rest only when asked for it
                if asked.iter().any(|(n, k)| n.is("voron._moonraker._tcp.local") && *k == dns::SRV) {
                    out.push(record("Voron._moonraker._tcp.local", Data::Srv { port: 7125, host: Name::new("voron.local") }));
                    out.push(record("voron.local", Data::A([192, 0, 2, 7].into())));
                }
                answering.send_to(&dns::answer(&out), from).unwrap();
            }
        });
        scope.spawn(|| {
            let bambu = UdpSocket::bind("127.0.0.1:0").unwrap();
            while !stop.is_stopped() {
                let text = "NOTIFY * HTTP/1.1\r\nLocation: 192.0.2.30\r\nNT: urn:bambulab-com:device:3dprinter:1\r\nUSN: 03919A000000000\r\nDevModel.bambu.com: N2S\r\nDevName.bambu.com: A1\r\nDevConnect.bambu.com: lan\r\n\r\n";
                bambu.send_to(text.as_bytes(), ("127.0.0.1", spare)).unwrap();
                thread::sleep(Duration::from_millis(200));
            }
        });
        let places = Places {
            mdns: SocketAddrV4::new(Ipv4Addr::LOCALHOST, mdns),
            everybody: vec![Ipv4Addr::LOCALHOST],
            bambu: spare,
            ..Places::default()
        };
        scan(&places, &Net::new("scan", Trust::in_memory(), stop.clone()), Duration::from_secs(3), &|f| {
            found.lock().unwrap().push(f.clone())
        });
        stop.stop();
    });
    let mut all: Vec<_> = found.into_inner().unwrap().into_iter().map(|f| (f.family.name(), f.address, f.model)).collect();
    all.sort();
    all.dedup();
    let want = [("bambu", "192.0.2.30", "A1"), ("creality", "127.0.0.1", ""), ("moonraker", "192.0.2.7", "")];
    assert_eq!(all, want.map(|(f, a, m)| (f, a.to_owned(), m.to_owned())));
}

#[test]
fn certificates_are_remembered_across_starts_and_very_old_ones_work() {
    let file = std::env::temp_dir().join(format!("printers-trust-{}.json", std::process::id()));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let secure = Encryption::new(Identity::old("OLD1234567890").unwrap(), true).unwrap();
    let server = secure.clone();
    thread::spawn(move || {
        for socket in listener.incoming() {
            if let Ok(mut line) = server.accept(socket.unwrap()) {
                let mut word = [0; 5];
                let _ = line.read_exact(&mut word).and_then(|()| line.write_all(&word));
            }
        }
    });
    let talk = |trust: Trust| {
        let mut conn = Net::new("old", trust, Stop::new()).tls("127.0.0.1", port, None)?;
        conn.write_all(b"hello")?;
        let mut word = [0; 5];
        conn.read_exact(&mut word)?;
        assert_eq!(&word, b"hello");
        Ok::<_, printers::Error>(conn.certificate().unwrap().name.clone())
    };
    assert_eq!(talk(Trust::load(file.clone())).unwrap(), "OLD1234567890");
    assert_eq!(talk(Trust::load(file.clone())).unwrap(), "OLD1234567890");
    secure.show(Identity::old("OLD1234567890").unwrap()).unwrap();
    assert_eq!(talk(Trust::load(file.clone())).unwrap_err().kind, printers::Kind::Certificate);
    // a broken file is put aside
    std::fs::write(&file, "{oops").unwrap();
    assert!(talk(Trust::load(file.clone())).is_ok());
    assert!(file.with_extension("broken").exists());
    let place = Place::parse("127.0.0.1").unwrap();
    assert!(Net::new("x", Trust::in_memory(), Stop::new()).tcp(&place.host, port).is_ok());
    for end in ["json", "broken"] {
        let _ = std::fs::remove_file(file.with_extension(end));
    }
}

#[test]
fn stand_ins_end_when_dropped() {
    let printer = Standin::start("moonraker", 0).unwrap();
    let port = printer.connect["ports"]["moonraker"].as_u64().unwrap() as u16;
    drop(printer);
    thread::sleep(Duration::from_millis(100));
    assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_err());
}
