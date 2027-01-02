//! The same story for every stand-in, told through the interface the app uses: connect, look, heat, send, print, pause,
//! go on, stop; then everything that can go wrong.
//!
//! Every event is kept and searched for the secrets of the printer at the end of each test.

#![cfg(feature = "standins")]

mod common;
use common::*;
use printers::standin::{Doing, NAMES};
use serde_json::{Value, json};
use std::thread;
use std::time::{Duration, Instant};

/// All stand-ins, each in a thread of its own; a failure names the printer.
fn everyone(skip: &[&str], story: impl Fn(&str) + Sync) {
    thread::scope(|scope| {
        for name in NAMES.iter().filter(|n| !skip.contains(n)) {
            let story = &story;
            scope.spawn(move || story(name));
        }
    });
}

/// ESP3D passes no state back, so nothing that needs to see one can be tested with it.
const BLIND: &str = "esp3d";

#[test]
fn everybody_connects_and_tells_who_they_are() {
    everyone(&[], |name| {
        let stage = Stage::online(name);
        let now = stage.now();
        assert!(!now["info"]["model"].as_str().unwrap().is_empty(), "{name}: {now}");
        if name != BLIND {
            stage.reach(&["idle"]);
            assert!(now["status"]["nozzles"][0]["now"].as_f64().unwrap() > 15.0, "{name}: {now}");
        }
        assert_eq!(stage.call("printers.disconnect", json!({"id": name})), json!(true));
        assert_eq!(stage.hub.call("printers.status", &json!({"id": name})).unwrap_err().kind, printers::Kind::NotFound);
    });
}

#[test]
fn heating_light_and_speed() {
    everyone(&[], |name| {
        let stage = Stage::online(name);
        let can = |what: &str| stage.now()["status"]["can"].as_array().unwrap().iter().any(|c| c == what);
        for (action, args, path) in
            [("nozzle", json!({"degrees": 205}), "/nozzles/0/target"), ("bed", json!({"degrees": 55}), "/bed/target")]
        {
            if can(action) {
                let reply = stage.act(action, args.clone());
                assert_eq!(reply["ok"], true, "{name}: {reply}");
                stage.until(action, 10, || stage.now()["status"].pointer(path) == Some(&json!(args["degrees"].as_f64())));
                let reply = stage.act(action, json!({"degrees": 0}));
                assert_eq!(reply["ok"], true, "{name}: {reply}");
                stage.until("off", 10, || stage.now()["status"].pointer(path) == Some(&json!(0.0)));
            } else {
                assert_eq!(stage.act(action, args)["error"]["kind"], "unsupported", "{name}");
            }
        }
        if can("light") {
            assert_eq!(stage.act("light", json!({"on": true}))["ok"], true);
            stage.until("light", 10, || stage.now()["status"]["light"] == true && stage.printer.machine().light);
        }
        if can("speed") && name != BLIND {
            assert_eq!(stage.act("speed", json!({"percent": 150}))["ok"], true);
            stage.until("speed", 10, || stage.printer.machine().speed > 110);
        }
    });
}

#[test]
fn a_file_arrives_whole() {
    everyone(&[], |name| {
        let stage = Stage::online(name);
        // several pieces, and not a round number
        let (path, _) = stage.file(2_500_001);
        let mut bytes = std::fs::read(&path).unwrap();
        if name.starts_with("bambu") {
            finish_project(&mut bytes, 2_500_001);
            std::fs::write(&path, &bytes).unwrap();
        }
        let job = stage.call("printers.send", json!({"id": name, "file": path, "start": false}));
        let end = stage.end_of(&job);
        assert_eq!((&end["state"], &end["started"]), (&json!("done"), &json!(false)), "{name}: {end}");
        assert!(stage.stored() == Some(bytes), "{name}: other bytes than were sent");
        assert_eq!(stage.printer.machine().doing, Doing::Idle, "{name} started by itself");
        // progress only goes up
        let log = stage.log.lock().unwrap();
        let sent: Vec<f64> = log.iter().filter(|(k, _)| k == "printer_send").filter_map(|(_, v)| v["percent"].as_f64()).collect();
        assert!(
            !sent.is_empty() && sent.windows(2).all(|w| w[0] <= w[1]) && sent.iter().all(|p| (0.0..=100.0).contains(p)),
            "{name}: {sent:?}"
        );
    });
}

#[test]
fn a_whole_print() {
    everyone(&[BLIND], |name| {
        let stage = Stage::online(name);
        stage.printer.machine().print_time = Duration::from_secs(3);
        let job = send_job(&stage, 300_000, true, options(&stage));
        let end = stage.end_of(&job);
        assert_eq!((&end["state"], &end["started"]), (&json!("done"), &json!(true)), "{name}: {end}");
        stage.reach(&["printing"]);
        let now = stage.now();
        let shown = &now["status"]["job"];
        let wanted = if name.starts_with("creality")
            || name.starts_with("moonraker")
            || name.starts_with("elegoo")
            || name.starts_with("bambu")
            || matches!(name, "prusalink" | "flashforge" | "mks")
        {
            "My_box"
        } else {
            "My box"
        };
        assert!([wanted, "My_box", "My box"].contains(&shown["name"].as_str().unwrap_or_default()), "{name}: {shown}");
        // pause and go on
        let reply = stage.act("pause", json!({}));
        assert_eq!(reply["ok"], true, "{name}: {reply}");
        stage.reach(&["paused"]);
        assert_eq!(stage.printer.machine().doing, Doing::Paused);
        let held = stage.printer.machine().percent;
        thread::sleep(Duration::from_millis(200));
        assert!((stage.printer.machine().percent - held).abs() < 0.001);
        let reply = stage.act("resume", json!({}));
        assert_eq!(reply["ok"], true, "{name}: {reply}");
        stage.reach(&["printing"]);
        // to the end; some go back to idle at once
        stage.until("the end", 15, || stage.printer.machine().doing == Doing::Finished);
        stage.reach(&["finished", "idle"]);
        // progress was told and never went backwards by more than a little
        let log = stage.log.lock().unwrap();
        let percents: Vec<f64> =
            log.iter().filter(|(k, _)| k == "printer_status").filter_map(|(_, v)| v["status"]["job"]["percent"].as_f64()).collect();
        assert!(percents.iter().any(|p| (10.0..95.0).contains(p)), "{name}: {percents:?}");
        assert!(percents.windows(2).all(|w| w[1] >= w[0] - 1.0), "{name}: {percents:?}");
    });
}

#[test]
fn a_stopped_print() {
    everyone(&[BLIND], |name| {
        let stage = Stage::online(name);
        stage.printer.machine().print_time = Duration::from_secs(60);
        let end = stage.end_of(&send_job(&stage, 1000, true, json!({})));
        assert_eq!(end["state"], "done", "{name}: {end}");
        stage.reach(&["printing", "preparing"]);
        // a second print is refused before a single byte is sent
        let second = stage.end_of(&send_job(&stage, 1000, true, json!({})));
        assert_eq!((&second["state"], &second["error"]["kind"]), (&json!("error"), &json!("busy")), "{name}: {second}");
        let reply = stage.act("stop", json!({}));
        assert_eq!(reply["ok"], true, "{name}: {reply}");
        stage.until("the stop", 10, || stage.printer.machine().doing == Doing::Stopped);
        stage.reach(&["stopped", "idle", "failed"]);
        assert_ne!(stage.state(), "failed", "{name}: a stop is not a failure");
    });
}

#[test]
fn wrong_secrets_are_told_and_not_tried_again() {
    let open = ["creality-k1c", "creality-k2", "creality-new", "creality-box", "moonraker", "elegoo-cc", "mks", BLIND];
    everyone(&open, |name| {
        let stage = Stage::with(name, |f| f.wrong_secret = true);
        stage.connect();
        let now = stage.link("refused");
        assert_eq!(now["error"]["kind"], "secret", "{name}: {now}");
        assert!(!now["error"]["hint"].as_str().unwrap().is_empty());
        thread::sleep(Duration::from_millis(600));
        let tries = stage.log.lock().unwrap().iter().filter(|(k, v)| k == "printer_link" && v["state"] == "connecting").count();
        assert_eq!(tries, 1, "{name}: too many wrong tries can lock a person out");
        // put right at the printer: connect again
        stage.printer.faults(|f| f.wrong_secret = false);
        stage.connect();
        stage.link("online");
    });
}

#[test]
fn comes_back_when_the_cable_was_pulled() {
    everyone(&[], |name| {
        let stage = Stage::online(name);
        stage.printer.faults(|f| f.hang_up = true);
        stage.printer.cut();
        let now = stage.link("waiting");
        assert!(["lost", "unreachable", "timeout", "protocol"].contains(&now["error"]["kind"].as_str().unwrap()), "{name}: {now}");
        stage.printer.faults(|f| f.hang_up = false);
        stage.link("online");
        if name != BLIND {
            stage.reach(&["idle"]);
        }
    });
}

#[test]
fn silence_is_noticed() {
    everyone(&[], |name| {
        let stage = Stage::online(name);
        // new connections are taken but nobody speaks
        stage.printer.faults(|f| f.silent = true);
        stage.printer.cut();
        stage.link("waiting");
        // an order in the meantime gets an answer, not silence
        let reply = stage.act("nozzle", json!({"degrees": 100}));
        assert_eq!(reply["ok"], false);
        stage.printer.faults(|f| f.silent = false);
        stage.printer.cut();
        stage.link("online");
    });
}

#[test]
fn a_broken_upload_is_told_and_the_next_one_works() {
    everyone(&[], |name| {
        for stall in [false, true] {
            let stage = Stage::online(name);
            stage.printer.faults(|f| if stall { f.stall_file = Some(70_000) } else { f.cut_file = Some(70_000) });
            // large enough that it cannot disappear in the buffers of the system
            let end = stage.end_of(&send_job(&stage, 30_000_000, false, json!({})));
            // ESP3D gets minutes for each piece, because its line to the printer is so slow
            if name == BLIND && stall {
                assert_eq!(end["state"], "error", "{name}: {end}");
                continue;
            }
            assert_eq!(end["state"], "error", "{name}: {end}");
            assert!(["lost", "timeout"].contains(&end["error"]["kind"].as_str().unwrap()), "{name}: {end}");
            stage.printer.faults(|f| (f.cut_file, f.stall_file) = (None, None));
            stage.printer.cut();
            // "online" of a moment ago is no news: it needs some time to notice
            thread::sleep(Duration::from_millis(500));
            stage.link("online");
            let end = stage.end_of(&send_job(&stage, 5000, false, json!({})));
            assert_eq!(end["state"], "done", "{name}: {end}");
        }
    });
}

#[test]
fn an_upload_can_be_canceled() {
    everyone(&[], |name| {
        let stage = Stage::online(name);
        stage.printer.faults(|f| f.stall_file = Some(200_000));
        let job = send_job(&stage, 30_000_000, true, json!({}));
        stage.event("printer_send", &job, |v| v["state"] == "sending");
        // one at a time
        let twice = stage.hub.call("printers.send", &json!({"id": name, "file": "/x"})).unwrap_err();
        assert_eq!(twice.kind, printers::Kind::Busy);
        let start = Instant::now();
        assert_eq!(stage.call("printers.cancel", job.clone()), json!(true));
        let end = stage.end_of(&job);
        assert_eq!(end["state"], "canceled", "{name}: {end}");
        assert!(start.elapsed() < Duration::from_secs(12), "{name}: {:?}", start.elapsed());
        assert_eq!(stage.printer.machine().doing, Doing::Idle);
        assert_eq!(stage.call("printers.cancel", job), json!(false), "it is over");
        // the connection itself was not touched
        assert_eq!(stage.now()["state"], "online", "{name}");
    });
}

#[test]
fn no_room_on_the_printer() {
    everyone(&[BLIND], |name| {
        let stage = Stage::with(name, |f| f.full = true);
        stage.connect();
        stage.link("online");
        let end = stage.end_of(&send_job(&stage, 3_000_000, true, json!({})));
        assert_eq!(end["state"], "error", "{name}: {end}");
        // where the printer does not say why, at least the hint names the room
        let error = &end["error"];
        let told = error["kind"] == "full"
            || error.to_string().contains("room")
            || error.to_string().contains("card")
            || error.to_string().contains("no disk space");
        assert!(told, "{name}: {end}");
        assert_eq!(stage.printer.machine().doing, Doing::Idle, "{name}");
    });
}

#[test]
fn a_refused_start_is_told() {
    everyone(&[BLIND], |name| {
        let stage = Stage::online(name);
        stage.printer.faults(|f| f.refuse_start = true);
        let end = stage.end_of(&send_job(&stage, 2000, true, json!({})));
        assert_eq!(end["state"], "error", "{name}: {end}");
        assert!(["busy", "refused", "timeout"].contains(&end["error"]["kind"].as_str().unwrap()), "{name}: {end}");
        assert_eq!(stage.now()["state"], "online", "{name}");
    });
}

#[test]
fn nonsense_does_not_break_anything() {
    everyone(&[], |name| {
        let stage = Stage::with(name, |f| f.odd = true);
        stage.connect();
        stage.link("online");
        if name != BLIND {
            stage.reach(&["idle"]);
        }
        let end = stage.end_of(&send_job(&stage, 2000, false, json!({})));
        assert_eq!(end["state"], "done", "{name}: {end}");
        assert_eq!(stage.now()["state"], "online", "{name}");
    });
}

#[test]
fn endless_messages_are_cut_off() {
    everyone(&["mks"], |name| {
        let stage = Stage::with(name, |f| f.huge = true);
        stage.connect();
        // one and the same answer: a moment later it may try again already
        let seen = std::cell::RefCell::new(Value::Null);
        stage.until("an error", 20, || {
            *seen.borrow_mut() = stage.now();
            matches!(seen.borrow()["state"].as_str(), Some("waiting" | "refused"))
        });
        let now = seen.into_inner();
        assert!(now["error"]["detail"].as_str().unwrap().len() < 400, "{name}: {now}");
        stage.printer.faults(|f| f.huge = false);
        stage.connect();
        stage.link("online");
    });
}

#[test]
fn slow_printers_are_fine() {
    everyone(&[], |name| {
        let stage = Stage::with(name, |f| f.slow = Some(Duration::from_millis(250)));
        stage.connect();
        stage.link("online");
        let end = stage.end_of(&send_job(&stage, 2000, false, json!({})));
        assert_eq!(end["state"], "done", "{name}: {end}");
    });
}

#[test]
fn a_changed_certificate_stops_everything_until_a_person_agrees() {
    everyone(&[], |name| {
        let stage = Stage::online(name);
        if !stage.printer.change_certificate() {
            return;
        }
        stage.printer.cut();
        let now = stage.link("refused");
        let error = &now["error"];
        assert_eq!(error["kind"], "certificate", "{name}: {now}");
        let extra = &error["extra"];
        assert_ne!(extra["fingerprint"], extra["known_fingerprint"]);
        assert_eq!(stage.call("printers.certificates", json!({"id": name}))[0]["fingerprint"], extra["known_fingerprint"]);
        thread::sleep(Duration::from_millis(500));
        assert_eq!(stage.now()["state"], "refused");
        // another one than the one shown is not accepted either
        stage.call("printers.trust", json!({"id": name, "port": extra["port"], "fingerprint": "00".repeat(32)}));
        assert_eq!(stage.link("refused")["error"]["kind"], "certificate");
        stage.call("printers.trust", json!({"id": name, "port": extra["port"], "fingerprint": extra["fingerprint"]}));
        stage.link("online");
        // the other doors of the printer have the same new certificate
        let end = stage.end_of(&send_job(&stage, 2000, false, json!({})));
        assert_eq!(end["state"], "done", "{name}: {end}");
    });
}

#[test]
fn pictures_of_the_camera() {
    everyone(&[], |name| {
        let stage = Stage::online(name);
        let kind = stage.now()["status"]["camera"].as_str().unwrap().to_owned();
        let job = stage.call("printers.camera", json!({"id": name, "fps": 30}));
        match kind.as_str() {
            "pictures" | "snapshots" => {
                stage.event("printer_camera", &job, |v| v["state"] == "on");
                stage.until("pictures", 10, || stage.pictures.lock().unwrap().len() > 5);
                let first = stage.pictures.lock().unwrap()[0].clone();
                assert!(first.starts_with(&[0xff, 0xd8]) && first.ends_with(&[0xff, 0xd9]), "{name}");
                assert_eq!(stage.call("printers.camera_stop", json!({"id": name})), json!(true));
                stage.event("printer_camera", &job, |v| v["state"] == "off");
                let count = stage.pictures.lock().unwrap().len();
                thread::sleep(Duration::from_millis(200));
                assert_eq!(stage.pictures.lock().unwrap().len(), count, "{name}");
            }
            "webrtc" => {
                assert_eq!(stage.event("printer_camera", &job, |_| true)["camera"]["kind"], "webrtc");
                let job = stage.call("printers.camera_greet", json!({"id": name, "sdp": "v=0 hello"}));
                assert_eq!(stage.event("printer_camera", &job, |_| true)["sdp"], "answer to v=0 hello", "{name}");
            }
            "rtsp" => {
                let ready = stage.event("printer_camera", &job, |_| true);
                let camera = &ready["camera"];
                assert_eq!(camera["secret"], true);
                assert!(camera["url"].as_str().unwrap().starts_with("rtsps://bblp:"), "{name}");
                // the one place where the secret may be told, and it says so
                stage.log.lock().unwrap().retain(|(k, v)| !(k == "printer_camera" && v["camera"]["secret"] == true));
            }
            _ => {
                assert_eq!(stage.event("printer_camera", &job, |_| true)["error"]["kind"], "unsupported", "{name}");
            }
        }
    });
}
