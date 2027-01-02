//! The whole house: simulated printers, the hub that knows them, the station beside it, and browsers that behave or do not.
#![cfg(feature = "standins")]

use printers::hub::{Config as HubConfig, Hub};
use printers::net::Limits;
use printers::standin::Standin;
use serde_json::{Value, json};
use station::crypt::{Id, Key, random};
use station::native::{Client, Socket, pair};
use station::server::{Browser, Config, Station};
use station::talk::Talk;
use station::wire::*;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PAGE: &str = "https://page.example";

fn limits() -> Limits {
    Limits {
        connect: Duration::from_secs(2),
        reply: Duration::from_secs(3),
        stall: Duration::from_millis(1500),
        digest: Duration::from_secs(5),
        silence: Duration::from_millis(1500),
        poll: Duration::from_millis(100),
        retry: Duration::from_millis(100),
        retry_max: Duration::from_millis(400),
    }
}

struct House {
    printers: Vec<Standin>,
    station: Station,
    hub: Arc<Hub>,
    /// everything the app hears
    log: Arc<Mutex<Vec<(String, Value)>>>,
    folder: PathBuf,
    address: String,
}

impl Drop for House {
    fn drop(&mut self) {
        self.station.call("station.stop", &json!({})).unwrap();
        // no key and no code of a printer gets into what the app shows, and nothing stays in the folder
        let secrets: Vec<String> = self.printers.iter().flat_map(Standin::secrets).collect();
        for (kind, data) in self.log.lock().unwrap().iter().filter(|(k, _)| k == "station") {
            let text = data.to_string();
            assert!(!text.contains("\"key\"") && !secrets.iter().any(|s| text.contains(s.as_str())), "{kind} {text}");
        }
        if !std::thread::panicking() {
            self.empties();
        }
        let _ = std::fs::remove_dir_all(&self.folder);
        let _ = std::fs::remove_dir_all(self.folder.with_extension("prints"));
    }
}

impl House {
    fn new(names: &[&str]) -> Self {
        Self::with(names, 64 << 20, Vec::new())
    }

    fn with(names: &[&str], largest: u64, browsers: Vec<Browser>) -> Self {
        Self::at(&[PAGE], names, largest, browsers)
    }

    /// `origins`: where the page stands.
    fn at(origins: &[&str], names: &[&str], largest: u64, browsers: Vec<Browser>) -> Self {
        let printers: Vec<_> = names.iter().map(|n| Standin::start(n, 0).unwrap()).collect();
        let log: Arc<Mutex<Vec<(String, Value)>>> = Arc::default();
        let heard = log.clone();
        let folder = std::env::temp_dir().join(format!("station-{}", station::crypt::hex(&random::<8>())));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("old.part"), "left over").unwrap();
        // the queue lies beside the station's own folder, never in it
        let hub_config = HubConfig { limits: limits(), folder: Some(folder.with_extension("prints")), ..HubConfig::default() };
        let hub = Arc::new(Hub::new(hub_config, Box::new(|_, _| {}), Box::new(|_, _| {})));
        let config =
            Config { origins: origins.iter().map(|o| (*o).into()).collect(), page: None, folder: folder.clone(), browsers, largest };
        let station = Station::new(config, Box::new(hub.clone()), Box::new(move |k, d| heard.lock().unwrap().push((k.into(), d.clone()))));
        hub.listen(Arc::new(station.ear()));
        for p in &printers {
            hub.call("printers.connect", &p.connect).unwrap();
        }
        let state =
            station.call("station.start", &json!({"name": "Workshop", "version": "0.17.0", "port": 0, "names": {names[0]: "The one by the window"}})).unwrap();
        let house = Self { printers, station, hub: hub.clone(), log, folder, address: format!("127.0.0.1:{}", state["port"]) };
        for name in names {
            house.until(name, || hub.call("printers.status", &json!({"id": name})).unwrap()["state"] == "online");
        }
        house
    }

    fn until(&self, what: &str, done: impl Fn() -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !done() {
            assert!(Instant::now() < end, "waited in vain for {what}; {:?}", self.station.call("station.state", &json!({})));
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn state(&self) -> Value {
        self.station.call("station.state", &json!({})).unwrap()
    }

    fn code(&self) -> String {
        self.station.call("station.code", &json!({})).unwrap()["code"]["digits"].as_str().unwrap().into()
    }

    fn pair(&self, label: &str) -> Pass {
        pair(&self.address, PAGE, &self.code(), label).unwrap()
    }

    fn open(&self, pass: &Pass) -> (Client, Welcome) {
        Client::open(pass, PAGE).unwrap()
    }

    /// Taps on the station as soon as it asks.
    fn tap(&self, yes: bool) {
        self.until("the question", || self.asking().is_some());
        self.station.call("station.answer", &json!({"job": self.asking().unwrap(), "yes": yes})).unwrap();
    }

    fn asking(&self) -> Option<u64> {
        self.state()["jobs"].as_array().unwrap().iter().find(|j| j["job"]["stage"] == "asking").and_then(|j| j["job"]["job"].as_u64())
    }

    fn empties(&self) {
        self.until("an empty folder", || std::fs::read_dir(&self.folder).unwrap().count() == 0);
    }

    fn orders(&self, printer: usize) -> String {
        format!("{:?}", self.printers[printer].machine().orders)
    }
}

fn gcode(model: &str, size: usize) -> Vec<u8> {
    let mut out = format!("; HEADER_BLOCK_START\nG28\n; printer_model = {model}\n").into_bytes();
    while out.len() < size {
        out.extend_from_slice(b"G1 X10.5 Y20.25 E0.0312\n");
    }
    out
}

/// A ZIP without packing, which is all a simulated printer looks at.
fn project(model: &str, size: usize) -> Vec<u8> {
    let settings = json!({"printer_model": model}).to_string().into_bytes();
    let (mut out, mut list) = (Vec::new(), Vec::new());
    for (name, data) in [("Metadata/plate_1.gcode", gcode(model, size)), ("Metadata/project_settings.config", settings)] {
        let mut head = vec![20, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        head.extend(crc(&data).to_le_bytes());
        head.extend([data.len() as u32, data.len() as u32].iter().flat_map(|n| n.to_le_bytes()));
        head.extend((name.len() as u16).to_le_bytes());
        head.extend([0, 0]);
        let at = out.len() as u32;
        out.extend([b"PK\x03\x04", head.as_slice(), name.as_bytes(), &data].concat());
        list.extend([b"PK\x01\x02\x14\0", head.as_slice(), &[0; 10], &at.to_le_bytes(), name.as_bytes()].concat());
    }
    let from = out.len() as u32;
    out.extend(
        [list.as_slice(), b"PK\x05\x06\0\0\0\0\x02\0\x02\0", &(list.len() as u32).to_le_bytes(), &from.to_le_bytes(), &[0, 0]].concat(),
    );
    out
}

fn crc(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0, |c, b| (0..8).fold(c ^ u32::from(*b), |c, _| if c & 1 == 1 { c >> 1 ^ 0xedb8_8320 } else { c >> 1 }))
}

fn order(printer: &str, name: &str, slots: &[Option<&str>]) -> Order {
    let filaments = slots.iter().map(|s| Filament { material: "PLA".into(), color: "#FF0000".into(), slot: s.map(Into::into) }).collect();
    Order {
        printer: printer.into(),
        name: name.into(),
        size: 0,
        start: true,
        level_bed: Some(true),
        timelapse: None,
        plate: None,
        filaments,
        other_model: false,
        later: false,
        spool: None,
    }
}

#[test]
fn from_the_page_to_the_plate_of_an_a1() {
    let house = House::new(&["bambu-a1"]);
    let pass = house.pair("Chrome \n on Windows");
    assert_eq!((pass.station.as_str(), pass.address.as_str()), ("Workshop", house.address.as_str()));
    let (mut page, welcome) = house.open(&pass);
    assert_eq!(welcome.version, "0.17.0");
    let a1 = &welcome.printers[0];
    assert_eq!(
        (a1.name.as_str(), a1.model.as_str(), a1.takes, a1.is_free(), a1.mine),
        ("The one by the window", "A1", Takes::Project, true, false),
        "{a1:?}"
    );
    // nothing that would let the page go to the printer by itself
    let seen = serde_json::to_string(&welcome).unwrap();
    for secret in house.printers[0].secrets() {
        assert!(!seen.contains(&secret), "{seen}");
    }
    assert!(!seen.contains("127.0.0.1") && !seen.contains("serial") && !seen.contains("address"), "{seen}");
    let slots: Vec<_> = a1.slots.iter().filter(|s| !s.external && s.filled == Some(true)).map(|s| s.id.clone()).collect();
    let file = project("Bambu Lab A1", 3 << 20);
    let mut stages = Vec::new();
    let job = std::thread::scope(|s| {
        s.spawn(|| house.tap(true));
        page.print(order("bambu-a1", "../My box.gcode.3mf", &[Some(&slots[1]), None, Some(&slots[0])]), &file, &mut |j| {
            if stages.last() != Some(&j.stage) {
                stages.push(j.stage);
            }
        })
    })
    .unwrap();
    assert_eq!((job.stage, job.trouble), (Stage::Started, None));
    assert_eq!(stages, [Stage::Checking, Stage::Asking, Stage::Sending, Stage::Starting, Stage::Started]);
    house.empties();
    let orders = house.orders(0);
    assert!(orders.contains("project_file") && orders.contains("ams_mapping"), "{orders}");
    // the browser that started it may pause and stop it
    let mine = |page: &mut Client, state: &str| {
        let end = Instant::now() + Duration::from_secs(15);
        while Instant::now() < end {
            if let Some(News::Printers(p)) = page.next_news(Duration::from_secs(15)).unwrap()
                && p[0].state == state
            {
                assert!(p[0].mine && !p[0].is_free(), "{p:?}");
                return;
            }
        }
        panic!("never {state}");
    };
    mine(&mut page, "printing");
    page.ask(Request::Pause { printer: "bambu-a1".into() }).unwrap();
    mine(&mut page, "paused");
    page.ask(Request::Resume { printer: "bambu-a1".into() }).unwrap();
    mine(&mut page, "printing");
    page.ask(Request::Stop { printer: "bambu-a1".into() }).unwrap();
    house.until("the stop", || house.orders(0).contains("\"stop\""));
    // the second print of this browser needs no tap on the station
    let state = house.state();
    assert_eq!(
        (state["browsers"][0]["prints"].clone(), state["browsers"][0]["label"].clone(), state["browsers"][0]["here"].clone()),
        (json!(1), json!("Chrome on Windows"), json!(true))
    );
}

#[test]
fn a_k2_takes_gcode_and_only_its_own() {
    let house = House::new(&["creality-k2"]);
    house.station.call("station.ask", &json!({"ask": "never"})).unwrap();
    let (mut page, welcome) = house.open(&house.pair("Edge"));
    assert_eq!(welcome.printers[0].takes, Takes::Gcode);
    let mut print =
        |order: Order, file: &[u8]| page.print(order, file, &mut |_| {}).map(|j| (j.stage, j.trouble.map(|t| t.kind).unwrap_or_default()));
    let k2 = || order("creality-k2", "box", &[Some("1-0")]);
    let failed = |kind: &str| Ok((Stage::Failed, kind.to_owned()));
    assert_eq!(print(k2(), &gcode("Creality K1C", 1000)), failed("wrong_printer"));
    assert_eq!(print(k2(), &project("Creality K2 Plus", 1000)), failed("file"));
    assert_eq!(print(k2(), &vec![0; 200_000]), failed("file"));
    assert_eq!(print(k2(), b"<html>").map(|r| r.0), Ok(Stage::Failed));
    assert_eq!(print(Order { start: false, ..k2() }, &gcode("Creality K2 Plus", 200_000)), Ok((Stage::Stored, String::new())));
    assert!(!house.orders(0).contains("printprt") && !house.orders(0).contains("multiColorPrint"), "{}", house.orders(0));
    assert_eq!(print(Order { other_model: true, ..k2() }, &gcode("Creality K1C", 1000)), Ok((Stage::Started, String::new())));
    assert!(house.orders(0).contains("multiColorPrint"));
    // it prints now
    house.until("the print", || house.printers[0].machine().doing.has_job());
    let end = Instant::now() + Duration::from_secs(10);
    let kind = loop {
        match page.ask(Request::Print(Order { size: 10, ..k2() })) {
            Err(t) => break t.kind,
            Ok(Outcome::Job(job)) => drop(page.ask(Request::Cancel { job: job.job })),
            Ok(_) => unreachable!(),
        }
        assert!(Instant::now() < end);
    };
    assert_eq!(kind, "busy");
}

/// Waits for the news that fits.
fn news<T>(page: &mut Client, what: &str, fits: impl Fn(News) -> Option<T>) -> T {
    let end = Instant::now() + Duration::from_secs(20);
    while Instant::now() < end {
        if let Some(out) = page.next_news(Duration::from_secs(5)).unwrap().and_then(&fits) {
            return out;
        }
    }
    panic!("never heard: {what}");
}

#[test]
fn a_part_is_left_out_by_the_one_who_printed_it() {
    let house = House::new(&["creality-k2", "bambu-p2s"]);
    house.station.call("station.ask", &json!({"ask": "never"})).unwrap();
    house.printers.iter().for_each(|p| p.machine().print_time = Duration::from_secs(120));
    let (mut page, _) = house.open(&house.pair("Chrome"));
    let (mut other, _) = house.open(&house.pair("Tablet"));
    let names = "EXCLUDE_OBJECT_DEFINE NAME=Clip_id_0_copy_0 CENTER=50,50 POLYGON=[[40,40],[60,40],[60,60]]\nEXCLUDE_OBJECT_DEFINE NAME=Clip_id_0_copy_1 CENTER=90,50 POLYGON=[[80,40],[99,40],[99,60]]\n";
    let clips = [names.as_bytes(), &gcode("Creality K2 Plus", 1000)].concat();
    let bambu = printers::parts::test_project(&[(7, "Clip"), (9, "Clip")], true);
    for (printer, file, second, wish) in [
        ("creality-k2", clips, "CLIP_ID_0_COPY_1", order("creality-k2", "clips", &[Some("1-0")])),
        ("bambu-p2s", bambu, "9", Order { other_model: true, ..order("bambu-p2s", "clips", &[]) }),
    ] {
        let at = usize::from(printer != "creality-k2");
        let end = page.print(wish, &file, &mut |_| {}).unwrap();
        assert_eq!(end.stage, Stage::Started, "{end:?}");
        house.until("the print", || house.printers[at].machine().doing == printers::standin::Doing::Printing);
        house.printers[at].machine().pause();
        let named = printer.to_owned();
        let shown = news(&mut page, "that it can", |n| match n {
            News::Printers(all) => {
                all.into_iter().find(|p| p.id == named && p.state == "paused" && p.can.iter().any(|c| c == "skip" || c == "may_skip"))
            }
            _ => None,
        });
        // a Creality printer without the newest software only says it when it is asked
        assert_eq!(shown.can.iter().any(|c| c == "may_skip"), printer.starts_with("creality"));
        assert!(shown.mine && shown.parts.is_some());
        // the other browser sees neither names nor a way
        assert_eq!(other.ask(Request::Parts { printer: named.clone() }).unwrap_err().kind, "refused");
        let skip = |parts: &[&str]| Request::Skip { printer: named.clone(), parts: parts.iter().map(|p| (*p).to_owned()).collect() };
        assert_eq!(other.ask(skip(&[second])).unwrap_err().kind, "refused");
        page.ask(Request::Parts { printer: named.clone() }).unwrap();
        let plate = news(&mut page, "the plate", |n| if let News::Plate(p) = n { Some(p) } else { None });
        assert_eq!((plate.printer.as_str(), plate.trouble.as_ref(), plate.parts.len()), (printer, None, 2), "{plate:?}");
        assert_eq!((plate.parts[1].id.as_str(), plate.parts[1].name.as_str(), plate.parts[1].outlines.len()), (second, "Clip (2)", 1));
        let word = |page: &mut Client| {
            news(page, "the word", |n| if let News::Skipped { trouble, .. } = n { Some(trouble.map(|t| t.kind)) } else { None })
        };
        page.ask(skip(&[second])).unwrap();
        assert_eq!(word(&mut page), None);
        assert_eq!(house.printers[at].machine().skipped, [second]);
        page.ask(skip(&[&plate.parts[0].id])).unwrap();
        assert!(matches!(word(&mut page).as_deref(), Some("refused" | "unsupported")), "the last one stays");
        assert_eq!(house.printers[at].machine().skipped.len(), 1);
    }
    while let Some(n) = other.next_news(Duration::from_millis(200)).unwrap() {
        match n {
            News::Printers(all) => assert!(all.iter().all(|p| p.parts.is_none())),
            other => assert!(!matches!(other, News::Plate(_) | News::Skipped { .. }), "{other:?}"),
        }
    }
}

#[test]
fn prints_that_wait_on_the_station() {
    let house = House::new(&["creality-k2", "bambu-a1"]);
    house.station.call("station.ask", &json!({"ask": "never"})).unwrap();
    house.printers[0].machine().print_time = Duration::from_secs(2);
    let (one, two) = (house.pair("Chrome on a Chromebook"), house.pair("Tablet"));
    let ((mut page, welcome), (mut other, _)) = (house.open(&one), house.open(&two));
    assert!(welcome.queue);
    let queue = |page: &mut Client| match page.ask(Request::Queue).unwrap() {
        Outcome::Queue(queue) => queue,
        other => panic!("{other:?}"),
    };
    assert_eq!(queue(&mut page), Queue::default());
    let later = |name: &str| Order { later: true, ..order("creality-k2", name, &[Some("1-0")]) };
    let code = [
        gcode("Creality K2 Plus", 1000),
        b"; filament_type = PLA;PETG\n; filament_colour = #FF0000;#00FF00\n; filament used [g] = 6.5, 0\n".to_vec(),
    ]
    .concat();
    // the first one prints now; the others wait, also while the printer is busy
    assert_eq!(page.print(order("creality-k2", "now", &[Some("1-0")]), &code, &mut |_| {}).unwrap().stage, Stage::Started);
    for name in ["first", "second"] {
        let end = page.print(later(name), &code, &mut |_| {}).unwrap();
        assert_eq!((end.stage, end.trouble), (Stage::Queued, None));
    }
    let told = news(&mut page, "the queue", |n| if let News::Queue(q) = n { Some(q).filter(|q| q.waiting.len() == 2) } else { None });
    let first = &told.waiting[0];
    assert_eq!(
        (first.name.as_str(), first.printer.as_deref(), first.takes, first.mine, first.going),
        ("first.gcode", Some("creality-k2"), Takes::Gcode, true, false)
    );
    assert_eq!(
        (first.model.as_str(), first.grams, first.used.as_slice(), first.filaments[1].material.as_str()),
        ("Creality K2 Plus", 6.5, &[true, false][..], "PETG")
    );
    // others see that something waits, and leave it alone
    let theirs = queue(&mut other).waiting;
    assert!(theirs.len() == 2 && !theirs[0].mine);
    let id = first.id.clone();
    for ask in [
        Request::Remove { id: id.clone() },
        Request::Move { id: id.clone(), to: 1 },
        Request::Time { id: id.clone(), at: None, with: None },
    ] {
        assert_eq!(other.ask(ask).unwrap_err().kind, "refused");
    }
    let start = |id: &str| {
        Request::Start(Start {
            spool: None,
            id: id.into(),
            printer: "creality-k2".into(),
            level_bed: Some(false),
            timelapse: None,
            filaments: vec![Filament { material: "PLA".into(), color: "#FF0000".into(), slot: Some("1-0".into()) }],
        })
    };
    assert_eq!(other.ask(start(&id)).unwrap_err().kind, "refused");
    page.ask(Request::Move { id: told.waiting[1].id.clone(), to: 0 }).unwrap();
    assert_eq!(queue(&mut page).waiting.iter().map(|w| w.name.as_str()).collect::<Vec<_>>(), ["second.gcode", "first.gcode"]);
    // a start: only when the printer is free, and the station may want a tap of its own
    house.until("the end of the first print", || house.printers[0].machine().doing == printers::standin::Doing::Finished);
    house.station.call("station.ask", &json!({"ask": "always"})).unwrap();
    house.until("a free printer", || {
        house.hub.call("printers.status", &json!({"id": "creality-k2"})).unwrap()["status"]["state"] == "finished"
    });
    let Outcome::Job(job) = page.ask(start(&id)).unwrap() else { panic!() };
    house.tap(true);
    let end =
        news(&mut page, "the end", |n| if let News::Job(j) = n { Some(j).filter(|j| j.job == job.job && j.stage.is_end()) } else { None });
    assert_eq!((end.stage, end.trouble), (Stage::Started, None));
    assert_eq!(queue(&mut page).waiting.len(), 1);
    assert!(house.orders(0).contains("\"enableSelfTest\": Number(0)"), "{}", house.orders(0));
    // a set time: only if the owner of the station allows it, and never past the station's own question
    let rest = told.waiting[1].id.clone();
    let with = Start {
        spool: None,
        id: rest.clone(),
        printer: "creality-k2".into(),
        level_bed: None,
        timelapse: None,
        filaments: vec![Filament { material: "PETG".into(), color: "#00FF00".into(), slot: Some("1-1".into()) }],
    };
    let time = |at: i64| Request::Time { id: rest.clone(), at: Some(at), with: Some(with.clone()) };
    let soon = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64 + 3600;
    assert_eq!(page.ask(time(soon)).unwrap_err().kind, "refused", "the station asks each time");
    house.station.call("station.ask", &json!({"ask": "never"})).unwrap();
    assert_eq!(page.ask(time(soon)).unwrap_err().kind, "unsupported");
    house.hub.call("printers.queue_times", &json!({"on": true})).unwrap();
    house.until("a free printer", || {
        house.hub.call("printers.status", &json!({"id": "creality-k2"})).unwrap()["status"]["state"] == "finished"
    });
    page.ask(time(soon)).unwrap();
    let now = queue(&mut page);
    assert_eq!((now.times, now.waiting[0].at), (true, Some(soon)));
    let kept = house.hub.call("printers.queue", &json!({})).unwrap()["waiting"][0]["options"].clone();
    assert_eq!(
        (&kept["filaments"][0]["slot"], &kept["level_bed"]),
        (&json!("1-1"), &json!(true)),
        "what was chosen, and the rest as before"
    );
    page.ask(Request::Remove { id: rest }).unwrap();
    assert!(queue(&mut page).waiting.is_empty());
}

/// Nobody but the browser that printed it hears of a print, and how it went is still known when the page comes back.
#[test]
fn what_became_of_a_print() {
    let house = House::new(&["moonraker"]);
    house.station.call("station.ask", &json!({"ask": "never", "reports": true})).unwrap();
    house.printers[0].machine().print_time = Duration::from_millis(800);
    let (pass, other) = (house.pair("Chrome"), house.pair("Firefox"));
    let (mut page, hello) = house.open(&pass);
    let (mut stranger, _) = house.open(&other);
    assert!(hello.prints && !hello.spools);
    let prints = |page: &mut Client| match page.ask(Request::Prints).unwrap() {
        Outcome::Prints(prints) => prints,
        other => panic!("{other:?}"),
    };
    assert_eq!((prints(&mut page), prints(&mut stranger)), (vec![], vec![]));
    let job = page.print(order("moonraker", "cube.gcode", &[]), &gcode("Klipper", 30_000), &mut |_| {}).unwrap();
    assert_eq!(job.stage, Stage::Started);
    let first = prints(&mut page).remove(0);
    assert_eq!(
        (first.name.as_str(), first.how.as_str(), first.printer.as_str(), first.state.as_str()),
        ("cube.gcode", "station", "The one by the window", "printing")
    );
    assert_eq!((first.mark.len(), first.reported_by.as_str(), first.facts["project"].clone()), (32, "station", json!(false)));
    let end = news(&mut page, "the end", |n| if let News::Print(p) = n { Some(p).filter(|p| p.state != "printing") } else { None });
    assert_eq!((end.mark.as_str(), end.state.as_str(), end.reported_by.as_str()), (first.mark.as_str(), "good", "station"));
    drop(page);
    let (mut page, _) = house.open(&pass);
    assert_eq!(prints(&mut page), [end]);
    assert_eq!(prints(&mut stranger), []);
}

/// The page sees how high the plate is.
#[test]
fn a_bed_mesh() {
    let house = House::new(&["moonraker", "creality-k2"]);
    let (mut page, hello) = house.open(&house.pair("Chrome"));
    let can = |id: &str| hello.printers.iter().find(|p| p.id == id).unwrap().can.contains(&"mesh".to_owned());
    assert!(can("moonraker") && !can("creality-k2"));
    let mut look = |printer: &str, name: Option<&str>| {
        page.ask(Request::Mesh { printer: printer.into(), name: name.map(str::to_owned) }).unwrap();
        news(&mut page, "the mesh", |n| {
            if let News::Mesh { mesh, area, trouble, .. } = n { Some((station::mesh::Mesh::read(&mesh), area, trouble)) } else { None }
        })
    };
    let (mesh, area, trouble) = look("moonraker", None);
    let mesh = mesh.unwrap();
    assert_eq!(
        (mesh.name.as_str(), mesh.loaded, mesh.saved.len(), mesh.highest().z, area, trouble),
        ("default", true, 2, 0.19, Some([0.0, 0.0, 350.0, 350.0]), None)
    );
    assert_eq!(look("moonraker", Some("hot")).0.unwrap().rows, [[0.0, 0.1], [0.05, 0.4]]);
    let (none, _, trouble) = look("creality-k2", None);
    assert!(none.is_none() && trouble.is_some());
}

/// The page reads the spools of the person's Spoolman and tells it what is owed, through the station, once.
#[test]
fn spools_of_spoolman() {
    let shelf = printers::standin::spoolman::Spoolman::start(0).unwrap();
    {
        let mut store = shelf.store();
        store.answer("POST", "/v1/filament", &[], &json!({"name": "Galaxy", "material": "PLA", "weight": 1000, "density": 1.24, "diameter": 1.75, "vendor": {"name": "V"}, "extra": {"secret": "x"}}));
        for _ in 0..250 {
            store.answer("POST", "/v1/spool", &[], &json!({"filament_id": 1}));
        }
    }
    let house = House::new(&["moonraker"]);
    let pass = house.pair("Chrome");
    let (mut page, hello) = house.open(&pass);
    assert_eq!(hello.printers[0].reports, None);
    let owed = |grams: f64| vec![Owed { spool: "x".into(), spoolman: 7, grams, set: None, registered: None }];
    let no = page.ask(Request::Spools { owed: owed(5.0), fresh: true });
    assert!(matches!(&no, Err(t) if t.kind == "not_found") || matches!(&no, Ok(Outcome::No(t)) if t.kind == "not_found"), "{no:?}");
    house.hub.call("printers.spoolman_set", &json!({"address": shelf.address})).unwrap();
    house.until("the address", || house.hub.call("printers.spoolman", &json!({})).unwrap()["address"] == shelf.address.as_str());
    let (mut page, hello) = house.open(&pass);
    assert!(hello.spools);
    let round = |page: &mut Client, wish: Request| {
        assert_eq!(page.ask(wish).unwrap(), Outcome::Done);
        let mut said = Vec::new();
        loop {
            let one = news(page, "the spools", |n| if let News::Spools(s) = n { Some(s) } else { None });
            let last = matches!(one, Spools::Done { .. } | Spools::Trouble(_));
            said.push(one);
            if last {
                return said;
            }
        }
    };
    let used = || shelf.store().answer("GET", "/v1/spool/7", &[], &Value::Null).1["used_weight"].as_f64();
    let said = round(&mut page, Request::Spools { owed: owed(5.0), fresh: true });
    assert_eq!(said[0], Spools::Told { spool: "x".into(), grams: 5.0 });
    let lists: Vec<_> = said.iter().filter_map(|s| if let Spools::List(l) = s { Some(l.len()) } else { None }).collect();
    assert_eq!((lists, said.last()), (vec![100, 100, 50], Some(&Spools::Done { currency: "EUR".into() })));
    assert!(!format!("{said:?}").contains("secret"));
    assert_eq!(used(), Some(5.0));
    // the page was closed before it had written that down
    drop(page);
    let (mut page, _) = house.open(&pass);
    let said = round(&mut page, Request::Spools { owed: owed(5.0), fresh: true });
    assert_eq!((said[0].clone(), used()), (Spools::Told { spool: "x".into(), grams: 5.0 }, Some(5.0)));
    assert_eq!(page.ask(Request::Heard { spool: "x".into(), grams: 5.0 }).unwrap(), Outcome::Done);
    let said = round(&mut page, Request::Spools { owed: owed(2.5), fresh: false });
    assert_eq!((said[0].clone(), used()), (Spools::Told { spool: "x".into(), grams: 2.5 }, Some(7.5)));
    page.ask(Request::Heard { spool: "x".into(), grams: 2.5 }).unwrap();
    // a printer that reports by itself hears from which spool this print is, or that Spoolman does not know it
    {
        let printer = &house.printers[0];
        printer.machine().shelf = Some(shelf.shelf.clone());
        printer.machine().spool = Some(3);
        printer.machine().print_time = Duration::from_millis(300);
        house.hub.call("printers.disconnect", &json!({"id": "moonraker"})).unwrap();
        house.hub.call("printers.connect", &printer.connect).unwrap();
        house
            .until("the printer", || house.hub.call("printers.status", &json!({"id": "moonraker"})).unwrap()["status"]["spool"]["id"] == 3);
        let (mut page, hello) = house.open(&pass);
        assert_eq!(hello.printers[0].reports, Some(SpoolNumber { number: Some(3) }));
        house.station.call("station.ask", &json!({"ask": "never"})).unwrap();
        page.ask(Request::Prints).unwrap();
        for (chosen, now, by) in [(Some(Some(7)), Some(7), "moonraker"), (None, Some(7), "moonraker"), (Some(None), None, "")] {
            let wish = Order { spool: chosen.map(|number| SpoolNumber { number }), ..order("moonraker", "cube.gcode", &[]) };
            assert_eq!(page.print(wish, &gcode("Klipper", 9_000), &mut |_| {}).unwrap().stage, Stage::Started);
            assert_eq!(printer.machine().spool, now);
            let end = news(&mut page, "the end", |n| if let News::Print(p) = n { Some(p).filter(|p| p.state == "good") } else { None });
            assert_eq!(end.reported_by, by);
        }
    }
    shelf.store().down = true;
    let said = round(&mut page, Request::Spools { owed: vec![], fresh: false });
    assert!(
        matches!(&said[..], [Spools::Trouble(t)] if t.text == "Spoolman does not answer." && !format!("{t:?}").contains("127.0.0.1")),
        "{said:?}"
    );
}

#[test]
fn a_wrong_code_five_times() {
    let house = House::new(&["creality-k2"]);
    let kind = |code: &str| pair(&house.address, PAGE, code, "Guess").map(|_| ()).map_err(|t| t.kind);
    assert_eq!(kind("000000"), Err("no_code".into()), "nobody asked for a code");
    let code = house.code();
    let wrong = if code == "123456" { "123457" } else { "123456" };
    for _ in 0..4 {
        assert_eq!(kind(wrong), Err("wrong_code".into()));
    }
    assert_eq!(kind(wrong), Err("too_many_tries".into()));
    assert_eq!(kind(&code), Err("too_many_tries".into()), "the right one comes too late");
    assert_eq!(house.state()["code"]["tries"], 0);
    let next = house.code();
    assert_eq!(kind(&next), Ok(()));
    assert_eq!(kind(&next), Err("no_code".into()), "a code is good for one browser");
    house.code();
    house.station.call("station.no_code", &json!({})).unwrap();
    assert_eq!(kind(&next), Err("no_code".into()));
    assert_eq!(house.state()["browsers"].as_array().unwrap().len(), 1);
}

#[test]
fn a_try_that_is_broken_off_costs_one_too() {
    let house = House::new(&["creality-k2"]);
    let code = house.code();
    for _ in 0..5 {
        let mut socket = Socket::connect(&house.address, PAGE).unwrap();
        let (_, first) = station::talk::Pair::new(&house.address, "111111", "x");
        socket.send(first).unwrap();
        socket.next(Duration::from_secs(5)).unwrap().unwrap();
    }
    assert_eq!(pair(&house.address, PAGE, &code, "x").unwrap_err().kind, "too_many_tries");
}

/// The page stands at two addresses. Both come in, each is answered by its own name, and nobody else.
#[test]
fn the_page_at_two_addresses() {
    let both = ["https://oneslicer3d.com", "https://theonlyrealagentp.github.io"];
    let house = House::at(&both, &["creality-k2"], 64 << 20, Vec::new());
    let look = |method: &str, origin: &str| {
        raw(
            &house,
            &format!(
                "{method} / HTTP/1.1\r\nHost: {}\r\nOrigin: {origin}\r\nAccess-Control-Request-Private-Network: true\r\n\r\n",
                house.address
            ),
        )
    };
    let knock = |origin: &str| {
        raw(
            &house,
            &format!(
                "GET / HTTP/1.1\r\nHost: {}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nOrigin: {origin}\r\nSec-WebSocket-Protocol: other\r\n\r\n",
                house.address
            ),
        )
    };
    for (i, ours) in both.iter().enumerate() {
        for (method, status) in [("GET", "200"), ("OPTIONS", "204")] {
            let answer = look(method, ours);
            assert!(answer.starts_with(&format!("HTTP/1.1 {status}")), "{answer}");
            let named: Vec<_> = answer.lines().filter(|l| l.to_lowercase().starts_with("access-control-allow-origin")).collect();
            assert_eq!(named, [format!("Access-Control-Allow-Origin: {ours}")], "only the one that asked");
            assert!(answer.contains("\r\nVary: Origin\r\n") && !answer.contains(both[1 - i]), "{answer}");
        }
        // (past the door: only the protocol is another one)
        assert!(knock(ours).starts_with("HTTP/1.1 400"));
    }
    let others = [
        "https://evil.example",
        "https://oneslicer3d.com.example",
        "https://oneslicer3d.com.evil.example",
        "https://theonlyrealagentp.github.io.example",
        "https://somebody.github.io",
        "https://www.oneslicer3d.com",
        "https://noneslicer3d.com",
        "https://oneslicer3d.co",
        "http://oneslicer3d.com",
        "http://theonlyrealagentp.github.io",
        "https://oneslicer3d.com:8443",
        "https://oneslicer3d.com/",
        "https://oneslicer3d.com/app/",
        "https://oneslicer3d.com.",
        "https://a@oneslicer3d.com",
        "HTTPS://ONESLICER3D.COM",
        "https://oneslicer3d.com, https://evil.example",
        "https://oneslicer3d.com https://theonlyrealagentp.github.io",
        "null",
        "*",
        "",
    ];
    for other in others {
        for answer in [look("GET", other), look("OPTIONS", other), knock(other)] {
            assert!(answer.starts_with("HTTP/1.1 403") && !answer.contains("Access-Control"), "{other}: {answer}");
            assert!(answer.contains("\r\nVary: Origin\r\n"), "{answer}");
        }
    }
    // each address is a browser of its own for the station, and the pairing of one says nothing about the other
    let [new, old] = both.map(|page| pair(&house.address, page, &house.code(), page).unwrap());
    assert_ne!(new.id, old.id);
    for (pass, page) in [(&new, both[0]), (&old, both[1])] {
        assert_eq!(Client::open(pass, page).unwrap().1.printers.len(), 1);
        assert!(Client::open(pass, "https://evil.example").is_err());
    }
    house.station.call("station.remove", &json!({"id": old.id})).unwrap();
    assert!(Client::open(&old, both[1]).is_err() && Client::open(&new, both[0]).is_ok());
}

/// Sends plain text and returns what comes back.
fn raw(house: &House, text: &str) -> String {
    let mut stream = TcpStream::connect(&house.address).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let _ = stream.write_all(text.as_bytes());
    let mut out = Vec::new();
    let _ = stream.read_to_end(&mut out);
    String::from_utf8_lossy(&out).into_owned()
}

#[test]
fn only_our_page_and_only_by_its_own_address() {
    let house = House::new(&["creality-k2"]);
    let upgrade = |host: &str, more: &str| {
        raw(
            &house,
            &format!(
                "GET / HTTP/1.1\r\nHost: {host}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n{more}\r\n"
            ),
        )
    };
    let ours = format!("Origin: {PAGE}\r\nSec-WebSocket-Protocol: {PROTOCOL}\r\n");
    let status = |answer: &str| answer.split(' ').nth(1).unwrap_or("-").to_owned();
    for (host, more, want) in [
        (house.address.as_str(), ours.replace(PAGE, "https://evil.example"), "403"),
        (&house.address, ours.replace(PAGE, "http://page.example"), "403"),
        (&house.address, ours.replace(PAGE, "https://page.example.evil.example"), "403"),
        (&house.address, ours.replace(PAGE, "null"), "403"),
        (&house.address, format!("Sec-WebSocket-Protocol: {PROTOCOL}\r\n"), "403"),
        (&house.address, format!("{ours}Origin: https://evil.example\r\n"), "-"),
        ("evil.example", ours.clone(), "404"),
        ("page.example:47800", ours.clone(), "404"),
        (&house.address, format!("Origin: {PAGE}\r\n"), "400"),
        (&house.address, format!("Origin: {PAGE}\r\nSec-WebSocket-Protocol: other\r\n"), "400"),
    ] {
        assert_eq!(status(&upgrade(host, &more)), want, "{host} {more}");
    }
    let get = |more: &str| raw(&house, &format!("GET / HTTP/1.1\r\nHost: {}\r\n{more}\r\n", house.address));
    let ours = get(&format!("Origin: {PAGE}\r\n"));
    assert!(
        ours.contains(&format!("Access-Control-Allow-Origin: {PAGE}\r\n")) && ours.ends_with("{\"print_station\":\"print-station.1\"}"),
        "{ours}"
    );
    let foreign = get("Origin: https://evil.example\r\n");
    assert!(foreign.starts_with("HTTP/1.1 403") && !foreign.contains("Access-Control"), "{foreign}");
    assert!(get("").starts_with("HTTP/1.1 200") && !get("").contains("Workshop"));
    assert!(
        raw(&house, &format!("POST / HTTP/1.1\r\nHost: {}\r\nOrigin: {PAGE}\r\nContent-Length: 0\r\n\r\n", house.address))
            .starts_with("HTTP/1.1 403")
    );
    assert!(raw(&house, &format!("GET /../etc HTTP/1.1\r\nHost: {}\r\n\r\n", house.address)).starts_with("HTTP/1.1 404"));
    for odd in [
        "",
        "\r\n\r\n",
        "GET\r\n\r\n",
        "\u{0}\u{1}\u{2}",
        &"A".repeat(20_000),
        &format!("GET / HTTP/1.1\r\n{}\r\n", "X: y\r\n".repeat(200)),
    ] {
        assert_eq!(raw(&house, odd), "", "{}", &odd[..odd.len().min(20)]);
    }
    // and it still works
    house.pair("Chrome");
}

#[test]
fn recorded_and_changed_messages_do_nothing() {
    let house = House::new(&["creality-k2"]);
    let pass = house.pair("Chrome");
    let start = |talk: &mut Talk, first: Vec<u8>| {
        let mut socket = Socket::connect(&house.address, PAGE).unwrap();
        socket.send(first).unwrap();
        while !talk.is_open() {
            talk.take(&socket.next(Duration::from_secs(5)).unwrap().unwrap()).unwrap();
        }
        socket
    };
    let ended = |mut socket: Socket| {
        let end = Instant::now() + Duration::from_secs(5);
        while Instant::now() < end {
            if socket.next(Duration::from_millis(200)).is_err() {
                return true;
            }
        }
        false
    };
    let stop = Request::Print(order("creality-k2", "box", &[]));
    // the same message twice
    let (mut talk, first) = Talk::new(&pass).unwrap();
    let mut socket = start(&mut talk, first.clone());
    let recording = talk.ask(stop.clone()).unwrap().1.remove(0);
    socket.send(recording.clone()).unwrap();
    socket.send(recording.clone()).unwrap();
    assert!(ended(socket));
    // the whole recording played to a new connection: the first message is accepted, but what follows does not open
    let mut socket = Socket::connect(&house.address, PAGE).unwrap();
    let before = house.state()["jobs"].as_array().unwrap().len();
    socket.send(first).unwrap();
    assert_eq!(socket.next(Duration::from_secs(5)).unwrap().unwrap()[0], OPEN);
    assert_eq!(house.state()["browsers"][0]["here"], false, "a recording is not the browser");
    socket.send(recording).unwrap();
    assert!(ended(socket));
    assert_eq!(house.state()["jobs"].as_array().unwrap().len(), before);
    // one bit changed, at the beginning, in the middle and at the end
    for at in [1, 20, usize::MAX] {
        let (mut talk, first) = Talk::new(&pass).unwrap();
        let mut socket = start(&mut talk, first);
        let mut changed = talk.ask(Request::Hello).unwrap().1.remove(0);
        let at = at.min(changed.len() - 1);
        changed[at] ^= 4;
        socket.send(changed).unwrap();
        assert!(ended(socket), "{at}");
    }
    // a key that is not the one of this name, and a name nobody has
    for bad in [Pass { key: Key(random()), ..pass.clone() }, Pass { id: Id(random()), ..pass.clone() }] {
        assert_eq!(Client::open(&bad, PAGE).err().unwrap().kind, "unknown");
    }
    // out of turn
    for message in [vec![], vec![SEALED, 1, 2, 3], vec![PROOF; 40], vec![REFUSED], vec![9; 100], vec![OPEN; 5], vec![PAIR]] {
        let mut socket = Socket::connect(&house.address, PAGE).unwrap();
        socket.send(message).unwrap();
        assert!(ended(socket));
    }
    house.open(&pass);
}

#[test]
fn too_much_of_everything() {
    let house = House::with(&["creality-k2"], 1 << 20, Vec::new());
    let pass = house.pair("Chrome");
    let (mut page, welcome) = house.open(&pass);
    assert_eq!(welcome.largest, 1 << 20);
    let wish = |size| Request::Print(Order { size, ..order("creality-k2", "box", &[]) });
    assert_eq!(page.ask(wish((1 << 20) + 1)).unwrap_err().kind, "too_large");
    assert_eq!(page.ask(wish(0)).unwrap_err().kind, "file");
    // more than announced
    let Outcome::Job(job) = page.ask(wish(1000)).unwrap() else { panic!() };
    let piece = page.talk.piece(&[b'G'; 1001]).unwrap();
    page.socket.send(piece).unwrap();
    let News::Job(end) = page.next_news(Duration::from_secs(5)).unwrap().unwrap() else { panic!() };
    assert_eq!((end.job, end.stage), (job.job, Stage::Failed));
    house.empties();
    // the conversation goes on, and pieces that nobody waits for are left aside
    let piece = page.talk.piece(b"G28").unwrap();
    page.socket.send(piece).unwrap();
    page.ask(Request::Hello).unwrap();
    // a text without an end
    let mut socket = Socket::connect(&house.address, PAGE).unwrap();
    let big = tungstenite::Message::binary(vec![SEALED; LONGEST + 1]);
    let _ = socket.0.send(big);
    let end = Instant::now() + Duration::from_secs(5);
    while socket.next(Duration::from_millis(100)).is_ok() {
        assert!(Instant::now() < end, "a message that is too long has to end it");
    }
    // more guests than chairs: those who are there stay
    let many: Vec<_> = (0..12).map(|_| Socket::connect(&house.address, PAGE)).collect();
    assert_eq!(many.iter().filter(|s| s.is_ok()).count(), 6, "strangers do not get all of them");
    page.ask(Request::Hello).unwrap();
    // more at the door than can wait there: the others are let go at once, nobody waits for them
    let crowd: Vec<_> = (0..40).map(|_| TcpStream::connect(&house.address)).collect();
    std::thread::sleep(Duration::from_millis(300));
    page.ask(Request::Hello).unwrap();
    drop(crowd);
    drop(many);
    house.until("free chairs", || Client::open(&pass, PAGE).is_ok());
}

#[test]
fn two_browsers_at_once() {
    let house = House::new(&["creality-k2", "bambu-a1"]);
    house.station.call("station.ask", &json!({"ask": "never"})).unwrap();
    house.printers[0].faults(|f| f.drip = Some(Duration::from_millis(20)));
    let (one, two) = (house.pair("Chrome"), house.pair("Tablet"));
    let ((mut a, _), (mut b, _)) = (house.open(&one), house.open(&two));
    let k2 = || order("creality-k2", "box", &[Some("1-0")]);
    let file = gcode("Creality K2 Plus", 2 << 20);
    std::thread::scope(|s| {
        let first = s.spawn(|| a.print(k2(), &file, &mut |_| {}).unwrap());
        house.until("the first file", || !house.state()["jobs"].as_array().unwrap().is_empty());
        assert_eq!(b.ask(Request::Print(Order { size: 10, ..k2() })).unwrap_err().kind, "busy", "the same printer");
        assert_eq!(b.ask(Request::Cancel { job: 1 }).unwrap_err().kind, "not_found", "not theirs");
        // the other printer is free
        let done = b.print(order("bambu-a1", "lid", &[]), &project("Bambu Lab A1", 100_000), &mut |_| {}).unwrap();
        assert_eq!(done.stage, Stage::Started, "{done:?}");
        assert_eq!(first.join().unwrap().stage, Stage::Started);
    });
    house.until("the print", || house.printers[0].machine().doing.has_job());
    assert_eq!(b.ask(Request::Stop { printer: "creality-k2".into() }).unwrap_err().kind, "refused");
    // the page was loaded again: it finds its job
    drop(a);
    let (_, again) = house.open(&one);
    assert_eq!((again.jobs.len(), again.jobs[0].stage), (1, Stage::Started));
    let (_, other) = house.open(&two);
    assert_eq!(other.jobs.len(), 1);
}

#[test]
fn the_station_goes_away_in_the_middle_and_so_does_the_page() {
    let house = House::new(&["creality-k2"]);
    let pass = house.pair("Chrome");
    let half = |page: &mut Client| {
        let Outcome::Job(job) = page.ask(Request::Print(Order { size: 1 << 20, ..order("creality-k2", "box", &[]) })).unwrap() else {
            panic!()
        };
        let piece = page.talk.piece(&[b'G'; 60_000]).unwrap();
        page.socket.send(piece).unwrap();
        house.until("a file", || std::fs::read_dir(&house.folder).unwrap().count() == 1);
        job
    };
    // the page is closed
    let (mut page, _) = house.open(&pass);
    half(&mut page);
    drop(page);
    house.empties();
    assert_eq!(house.state()["jobs"][0]["job"]["stage"], "canceled");
    // the page gives up
    let (mut page, _) = house.open(&pass);
    let job = half(&mut page);
    page.ask(Request::Cancel { job: job.job }).unwrap();
    house.empties();
    // the station is switched off
    let (mut page, _) = house.open(&pass);
    half(&mut page);
    house.station.call("station.stop", &json!({})).unwrap();
    let end = Instant::now() + Duration::from_secs(5);
    let mut heard = Vec::new();
    while let Ok(news) = page.next_news(Duration::from_millis(200)) {
        heard.extend(news);
        assert!(Instant::now() < end);
    }
    assert!(heard.contains(&News::Bye), "{heard:?}");
    house.empties();
    assert!(TcpStream::connect(&house.address).is_err(), "nobody listens any more");
    assert_eq!(house.state()["on"], false);
    assert_eq!(house.station.call("station.code", &json!({})).unwrap_err().kind, "off");
    assert!(house.orders(0).find("printprt").is_none());
    // on again: the browser is still known
    let port: u16 = house.address.rsplit(':').next().unwrap().parse().unwrap();
    house.station.call("station.start", &json!({"port": port})).unwrap();
    house.open(&pass);
}

#[test]
fn a_browser_is_removed() {
    let house = House::new(&["creality-k2"]);
    let (one, two) = (house.pair("Chrome"), house.pair("Tablet"));
    let (mut page, _) = house.open(&one);
    house.station.call("station.remove", &json!({"id": one.id})).unwrap();
    house.until("the end", || !house.state().to_string().contains("\"here\":true"));
    assert!(page.ask(Request::Hello).is_err());
    assert_eq!(Client::open(&one, PAGE).err().unwrap().kind, "unknown");
    // and one that goes by itself
    let (mut page, _) = house.open(&two);
    assert_eq!(page.ask(Request::Forget).unwrap(), Outcome::Done);
    assert_eq!(Client::open(&two, PAGE).err().unwrap().kind, "unknown");
    assert_eq!(house.state()["browsers"], json!([]));
}

#[test]
fn somebody_says_no_on_the_station() {
    let house = House::new(&["creality-k2"]);
    let (mut page, _) = house.open(&house.pair("Chrome"));
    let end = std::thread::scope(|s| {
        s.spawn(|| house.tap(false));
        page.print(order("creality-k2", "box", &[]), &gcode("Creality K2 Plus", 1000), &mut |_| {}).unwrap()
    });
    assert_eq!((end.stage, end.trouble.unwrap().kind.as_str()), (Stage::Failed, "refused"));
    assert!(!house.printers[0].machine().doing.has_job());
    house.empties();
}

#[test]
fn what_was_paired_is_known_after_a_restart() {
    let (pass, kept) = {
        let house = House::new(&["creality-k2"]);
        let pass = house.pair("Chrome");
        let log = house.log.lock().unwrap();
        (pass, log.iter().rev().find(|(k, _)| k == "station_keep").unwrap().1.clone())
    };
    let browsers: Vec<Browser> = serde_json::from_value(kept["browsers"].clone()).unwrap();
    let house = House::with(&["creality-k2"], 1 << 20, browsers);
    house.open(&Pass { address: house.address.clone(), ..pass });
}

#[test]
fn a_camera_reads_the_picture() {
    let house = House::new(&["creality-k2"]);
    house.code();
    let code = house.state()["code"].clone();
    assert!(code["picture"].is_null(), "without a page there is no link");
    // drawn as the app draws it: eight dots for each, a white rim
    let hub = Arc::new(Hub::new(HubConfig::default(), Box::new(|_, _| {}), Box::new(|_, _| {})));
    let config = Config {
        origins: vec![PAGE.into()],
        page: Some(format!("{PAGE}/app/")),
        folder: house.folder.join("other"),
        browsers: vec![],
        largest: 1,
    };
    let station = Station::new(config, Box::new(hub), Box::new(|_, _| {}));
    station.call("station.start", &json!({"port": 0})).unwrap();
    let state = station.call("station.code", &json!({})).unwrap();
    let rows: Vec<Vec<u8>> = state["code"]["picture"].as_array().unwrap().iter().map(|r| r.as_str().unwrap().bytes().collect()).collect();
    let side = (rows.len() + 8) * 8;
    let mut picture = rqrr::PreparedImage::prepare_from_greyscale(side, side, |x, y| {
        let dot = |n: usize| (n / 8).checked_sub(4);
        let dark = dot(y).and_then(|y| rows.get(y)).zip(dot(x)).and_then(|(row, x)| row.get(x)) == Some(&b'1');
        if dark { 0 } else { 255 }
    });
    let (_, text) = picture.detect_grids()[0].decode().unwrap();
    assert_eq!(text, state["code"]["link"].as_str().unwrap());
    let (address, digits) = read_invitation(text.split_once('#').unwrap().1).unwrap();
    assert_eq!((digits.as_str(), address.ends_with(&format!(":{}", state["port"]))), (state["code"]["digits"].as_str().unwrap(), true));
}

#[test]
fn noise_from_everywhere() {
    let house = House::new(&["creality-k2"]);
    let pass = house.pair("Chrome");
    let mut seed = u64::from_le_bytes(random());
    println!("seed {seed}");
    let mut next = || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as usize
    };
    for round in 0..150 {
        let mut socket = Socket::connect(&house.address, PAGE).unwrap();
        let (mut talk, first) = Talk::new(&pass).unwrap();
        if round % 3 == 0 {
            // from inside: a paired browser that has gone mad
            socket.send(first).unwrap();
            talk.take(&socket.next(Duration::from_secs(5)).unwrap().unwrap()).unwrap();
            for _ in 0..next() % 5 + 1 {
                let bytes: Vec<u8> = (0..next() % 300).map(|_| next() as u8).collect();
                let _ = talk.piece(&bytes).map(|p| socket.send(p));
                let _ = talk.ask(Request::Cancel { job: next() as u64 }).map(|(_, m)| m.into_iter().try_for_each(|m| socket.send(m)));
            }
        } else {
            for _ in 0..next() % 4 + 1 {
                let _ = socket.send((0..next() % 200).map(|i| if i == 0 { (next() % 7) as u8 } else { next() as u8 }).collect());
            }
        }
    }
    house.until("quiet", || Client::open(&pass, PAGE).is_ok());
}

/// The camera stands in somebody's home: nobody sees it until it was switched on at the station. Then only the greeting goes through
/// here, and the answer comes to the browser that asked.
/// A web page does something to the printer by hand: only when that was allowed at the station, and only what is on the list.
#[test]
fn by_hand_from_the_page() {
    let house = House::new(&["creality-real", "moonraker"]);
    let (mut page, hello) = house.open(&house.pair("Chrome"));
    let (mut other, _) = house.open(&house.pair("Firefox"));
    let of = |list: &[station::wire::Printer], id: &str| list.iter().find(|p| p.id == id).unwrap().clone();
    assert!(hello.printers.iter().all(|p| p.hands.is_none()), "nothing is told before it is allowed");
    // the page has been open for an hour, and its clock is wrong by a day
    let begun = Instant::now();
    let at = |late: [f64; 2]| {
        let now = begun.elapsed().as_secs_f64() * 1000.0;
        Some([now + 3.6e6 - late[0], now + 8.64e7 - late[1]])
    };
    let hand = |printer: &str, order: Value| Request::Hand { printer: printer.into(), order, at: at([0.0; 2]) };
    assert_eq!(page.ask(hand("moonraker", json!({"action": "clock"}))).unwrap_err().kind, "hands_off");
    assert_eq!(page.ask(hand("moonraker", json!({"action": "home"}))).unwrap_err().kind, "hands_off");

    let allowed = house.station.call("station.hands", &json!({"hands": true})).unwrap();
    assert_eq!(allowed["hands"], true);
    assert_eq!(allowed["let_in"], "2 web pages are connected: Chrome (here now), Firefox (here now). Every web page that you connect later can do it, too.");
    let now = news(&mut page, "its state", |n| if let News::Printers(list) = n { of(&list, "creality-real").hands } else { None });
    let shown = station::desk::page(&now, station::desk::Mode::Intermediate, "creality");
    assert_eq!((&shown["groups"][0]["line"], &shown["groups"][1]["line"]), (&json!("Nothing is loaded"), &json!("X 225, Y 345, Z 173 mm")));
    // the page says the same about the heat as the app: what a K2 does by itself, and for how long this station watches
    let asked = shown["ask_heat"].as_str().unwrap();
    assert!(asked.contains("for 30 min") && asked.contains("does not switch its heat off by itself"), "{asked}");
    assert!(now["slots"][1]["label"] == "1A" && now["slots"][1].get("number").is_none(), "{}", now["slots"][1]);
    let word = |page: &mut Client| news(page, "a word", |n| if let News::Hand { printer, action, trouble } = n { Some((printer, action, trouble)) } else { None });
    page.ask(hand("moonraker", json!({"action": "home"}))).unwrap();
    assert_eq!(word(&mut page), ("moonraker".into(), "home".into(), None));
    // one that was on its way for five seconds is left out; stopping and cooling are never too late
    let late = |action: &str, late: [f64; 2]| Request::Hand { printer: "moonraker".into(), order: json!({"action": action, "degrees": 200}), at: at(late) };
    for action in ["home", "nozzle", "load", "move"] {
        assert_eq!(page.ask(late(action, [5_000.0; 2])).unwrap_err().kind, "late", "{action}");
    }
    assert_eq!(page.ask(Request::Hand { printer: "moonraker".into(), order: json!({"action": "home"}), at: None }).unwrap_err().kind, "late");
    // the device has slept: one of its clocks stood still. Or somebody has set the other one
    for one in [[60_000.0, 0.0], [0.0, 60_000.0]] {
        page.ask(late("home", one)).unwrap();
        assert_eq!(word(&mut page).1, "home");
    }
    page.ask(late("cool", [9e9; 2])).unwrap();
    assert_eq!(word(&mut page).1, "cool");
    // a page that has not said how late it is there
    assert_eq!(other.ask(hand("moonraker", json!({"action": "home"}))).unwrap_err().kind, "late");
    other.ask(hand("moonraker", json!({"action": "clock"}))).unwrap();
    page.ask(hand("creality-real", json!({"action": "load", "slot": "1-0"}))).unwrap();
    assert_eq!(word(&mut page), ("creality-real".into(), "load".into(), None));
    page.ask(hand("creality-real", json!({"action": "unload"}))).unwrap();
    assert!(word(&mut page).2.is_some(), "it is still feeding");
    let loaded = |n: News| if let News::Printers(list) = n { of(&list, "creality-real").hands.and_then(|h| (h["slots"][1]["active"] == true).then_some(())) } else { None };
    news(&mut page, "the filament is in", loaded);
    page.ask(hand("moonraker", json!({"action": "nozzle", "degrees": 200}))).unwrap();
    assert_eq!(word(&mut page).1, "nozzle");
    let warm = |n: News| if let News::Printers(list) = n { of(&list, "moonraker").hands.filter(|h| h["warm"].is_u64()) } else { None };
    news(&mut page, "the time that is left", warm);
    page.ask(hand("moonraker", json!({"action": "touch"}))).unwrap();
    page.ask(hand("moonraker", json!({"action": "cool"}))).unwrap();
    assert_eq!(word(&mut page), ("moonraker".into(), "cool".into(), None));
    // what the printer says against it comes back in words; and no other printer is meant than the one that was named
    page.ask(hand("creality-real", json!({"action": "move", "axis": "Z", "mm": -50, "id": "moonraker"}))).unwrap();
    assert_eq!(word(&mut page), ("creality-real".into(), "move".into(), None));
    for bad in ["line", "start", "stop", "skip", "spool", "fill", "refresh", "", "pause"] {
        assert!(page.ask(hand("moonraker", json!({"action": bad, "text": "G28", "yes": true}))).is_err(), "{bad}");
    }
    assert_eq!(page.ask(hand("nobody", json!({"action": "home"}))).unwrap_err().kind, "not_found");
    // somebody else's print: only stopping everything
    house.printers[1].machine().file = "a.gcode".into();
    house.printers[1].machine().doing = printers::standin::Doing::Paused;
    news(&mut page, "the print", |n| if let News::Printers(list) = n { (of(&list, "moonraker").state == "paused").then_some(()) } else { None });
    assert_eq!(page.ask(hand("moonraker", json!({"action": "flow", "percent": 90}))).unwrap_err().kind, "refused");
    // whoever sees it may stop everything, also somebody who has not started it and whose order comes late
    page.ask(late("emergency", [9e9; 2])).unwrap();
    assert_eq!(word(&mut page), ("moonraker".into(), "emergency".into(), None), "the printer has said that it has stopped");
    assert!(house.printers[1].machine().hands.dead);
    // the other browser was told nothing of all this
    other.ask(Request::Hello).unwrap();
    assert!(!other.news.iter().any(|n| matches!(n, News::Hand { .. })));
    // and off again
    house.station.call("station.hands", &json!({"hands": false})).unwrap();
    news(&mut page, "silence", |n| if let News::Printers(list) = n { of(&list, "moonraker").hands.is_none().then_some(()) } else { None });
}

/// Switched on and off at the station while no printer has anything to tell: the page hears it all the same, and at once.
#[test]
fn control_is_told_at_once() {
    let house = House::new(&["moonraker"]);
    let (mut page, _) = house.open(&house.pair("Chrome"));
    // its temperatures have settled
    std::thread::sleep(Duration::from_secs(8));
    page.ask(Request::Hello).unwrap();
    page.news.clear();
    for on in [true, false] {
        house.station.call("station.hands", &json!({"hands": on})).unwrap();
        let begun = Instant::now();
        news(&mut page, "the change", |n| if let News::Printers(list) = n { (list[0].hands.is_some() == on).then_some(()) } else { None });
        assert!(begun.elapsed() < Duration::from_secs(4), "{on}: {:?}", begun.elapsed());
    }
}

/// The names on a printer are somebody's own: a page only hears them while it may control the printers.
#[test]
fn what_lies_on_a_printer() {
    let house = House::new(&["creality-real"]);
    house.printers[0].machine().files.insert("box.gcode".into(), vec![0; 9]);
    let (mut page, _) = house.open(&house.pair("Chrome"));
    let ask = || Request::Records { printer: "creality-real".into() };
    assert_eq!(page.ask(ask()).unwrap_err().kind, "hands_off");
    house.station.call("station.hands", &json!({"hands": true})).unwrap();
    page.ask(ask()).unwrap();
    let all = news(&mut page, "the lists", |n| if let News::Records { records, trouble: None, .. } = n { Some(records) } else { None });
    assert_eq!((&all["files"][0]["name"], &all["prints"][0]["finished"], &all["films"][0]["seconds"]), (&json!("box.gcode"), &json!(false), &json!(11)));
    assert!(!all.to_string().contains("/mnt/"), "no folders of the printer: {all}");
}

/// The time runs at the station: a browser that is closed, or a computer that falls asleep, leaves nothing hot.
#[test]
fn a_closed_page_leaves_nothing_hot() {
    let house = House::new(&["moonraker"]);
    let alone = house.station.call("station.hands", &json!({"hands": true})).unwrap();
    assert_eq!(alone["let_in"], "No web page is connected yet. Every web page that you connect later can do it, too.");
    let (mut page, _) = house.open(&house.pair("Chrome"));
    house.hub.call("printers.heat_off", &json!({"minutes": 0.05})).unwrap();
    for order in [json!({"action": "clock"}), json!({"action": "nozzle", "degrees": 200}), json!({"action": "bed", "degrees": 60})] {
        page.ask(Request::Hand { printer: "moonraker".into(), order, at: Some([0.0; 2]) }).unwrap();
    }
    let heat = || {
        let machine = house.printers[0].machine();
        (machine.nozzle.1, machine.bed.1)
    };
    let until = |what: &str, want: (f64, f64)| {
        let end = Instant::now() + Duration::from_secs(20);
        while heat() != want {
            assert!(Instant::now() < end, "{what}: {:?}", heat());
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    until("the heat", (200.0, 60.0));
    drop(page);
    until("the end of it", (0.0, 0.0));
}

/// The page puts one of its spools into a slot; only the browser that asked hears of it, and all see the slot.
#[test]
fn a_spool_is_put_into_a_slot() {
    use station::wire::{Fill, Filled, Spool};
    let house = House::new(&["creality-real", "moonraker"]);
    let (mut page, hello) = house.open(&house.pair("Chrome"));
    let (mut other, _) = house.open(&house.pair("Firefox"));
    let k2 = |list: &[station::wire::Printer]| list.iter().find(|p| p.id == "creality-real").unwrap().clone();
    let slot = |p: &station::wire::Printer| p.slots.iter().find(|s| s.label == "1D").unwrap().clone();
    let before = match slot(&k2(&hello.printers)) {
        s if s.id == "1-3" => s,
        s => panic!("{s:?}"),
    };
    assert!(k2(&hello.printers).can.contains(&"fill".to_owned()));
    let ask = |what: Fill| Request::Fill { printer: "creality-real".into(), slot: "1-3".into(), what };
    let spool = |name: &str| Spool {
        id: "a".into(),
        brand: "Polymaker".into(),
        name: name.into(),
        material: "PLA".into(),
        color: "#2060FF".into(),
        preset: "Mine".into(),
    };
    let put = |name: &str, yes: Option<&str>| Fill::Put { spool: spool(name), yes: yes.map(str::to_owned) };
    fn answer(page: &mut Client) -> Filled {
        news(page, "an answer", |n| if let News::Filled { printer, slot, is } = n { (printer == "creality-real" && slot == "1-3").then_some(is) } else { None })
    }
    page.ask(ask(put("PolyTerra PLA", None))).unwrap();
    let asked = answer(&mut page);
    assert_eq!((asked.state.as_str(), asked.number.as_str(), asked.name.as_str(), asked.lines.len()), ("ask", "00001", "Generic PLA", 2), "{asked:?}");
    page.ask(ask(put("PolyTerra PLA", Some("00001")))).unwrap();
    let done = answer(&mut page);
    assert_eq!((done.state.as_str(), done.back, &done.trouble), ("done", true, &None), "{done:?}");
    for page in [&mut page, &mut other] {
        let hung = news(page, "the slot", |n| if let News::Printers(list) = n { slot(&k2(&list)).mine } else { None });
        assert_eq!((hung.title.as_str(), hung.preset.as_str()), ("Polymaker PolyTerra PLA", "Mine"));
    }
    page.ask(ask(Fill::Back)).unwrap();
    assert_eq!(answer(&mut page).text, "Slot 1D is as it was before: Generic PLA.");
    news(&mut page, "the old slot", |n| if let News::Printers(list) = n { (slot(&k2(&list)) == before).then_some(()) } else { None });
    // there is nothing to put back any more, and nothing to leave
    page.ask(ask(Fill::Back)).unwrap();
    assert!(answer(&mut page).trouble.is_some());
    page.ask(ask(Fill::Leave)).unwrap();
    // a printer without this, one that is not there, and a spool without a color
    let other_one = |printer: &str| Request::Fill { printer: printer.into(), slot: "1-3".into(), what: put("PLA", None) };
    assert_eq!(page.ask(other_one("nobody")).unwrap_err().kind, "not_found");
    page.ask(other_one("moonraker")).unwrap();
    assert!(news(&mut page, "a word", |n| if let News::Filled { is, .. } = n { is.trouble } else { None }).kind != "internal");
    let bare = Fill::Put { spool: Spool { color: String::new(), ..spool("PLA") }, yes: None };
    assert!(page.ask(ask(bare)).is_err());
    // the other browser was told nothing but the state of the printers
    other.ask(Request::Hello).unwrap();
    assert!(!other.news.iter().any(|n| matches!(n, News::Filled { .. })));
}

#[test]
fn the_camera_only_when_it_is_switched_on() {
    let house = House::new(&["creality-k2", "moonraker"]);
    let (mut page, hello) = house.open(&house.pair("Chrome"));
    let (mut other, _) = house.open(&house.pair("Firefox"));
    let k2 = |list: &[station::wire::Printer]| list.iter().find(|p| p.id == "creality-k2").unwrap().clone();
    assert_eq!((k2(&hello.printers).camera.as_deref(), k2(&hello.printers).light), (Some("webrtc"), None));
    assert_eq!(k2(&hello.printers).firmware, "1.3.3.46");
    assert_eq!(house.station.call("station.state", &json!({})).unwrap()["camera"], false);
    let greet = |sdp: &str| Request::Camera { printer: "creality-k2".into(), sdp: sdp.into() };
    let light = |on: bool| Request::Light { printer: "creality-k2".into(), on };
    assert_eq!(page.ask(greet("v=0 hello")).unwrap_err().kind, "camera_off");
    assert_eq!(page.ask(light(true)).unwrap_err().kind, "camera_off");

    assert_eq!(house.station.call("station.camera", &json!({"camera": true})).unwrap()["camera"], true);
    let now = news(&mut page, "the light", |n| if let News::Printers(list) = n { k2(&list).light } else { None });
    page.ask(greet("v=0 hello")).unwrap();
    let answer =
        news(
            &mut page,
            "the answer",
            |n| if let News::Camera { printer, sdp, trouble } = n { Some((printer, sdp, trouble)) } else { None },
        );
    assert_eq!(answer, ("creality-k2".into(), "answer to v=0 hello".into(), None));
    page.ask(light(!now)).unwrap();
    news(&mut page, "the other light", |n| if let News::Printers(list) = n { k2(&list).light.filter(|l| *l != now) } else { None });
    // what is no greeting does not get to the printer
    for bad in ["", "GET / HTTP/1.1", &format!("v=0{}", "x".repeat(70_000))] {
        assert!(page.ask(greet(bad)).is_err(), "{}", bad.len());
    }
    assert_eq!(page.ask(Request::Camera { printer: "nobody".into(), sdp: "v=0".into() }).unwrap_err().kind, "not_found");
    // a camera of another kind says so
    page.ask(Request::Camera { printer: "moonraker".into(), sdp: "v=0".into() }).unwrap();
    let why = news(&mut page, "a word", |n| if let News::Camera { trouble, .. } = n { trouble } else { None });
    assert_eq!(why.kind, "unsupported");
    // and off again
    house.station.call("station.camera", &json!({"camera": false})).unwrap();
    assert_eq!(page.ask(greet("v=0 hello")).unwrap_err().kind, "camera_off");
    // the other browser was told nothing of all this
    other.ask(Request::Hello).unwrap();
    assert!(!other.news.iter().any(|n| matches!(n, News::Camera { .. })));
}
