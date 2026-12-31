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
    }
}

impl House {
    fn new(names: &[&str]) -> Self {
        Self::with(names, 64 << 20, Vec::new())
    }

    fn with(names: &[&str], largest: u64, browsers: Vec<Browser>) -> Self {
        let printers: Vec<_> = names.iter().map(|n| Standin::start(n, 0).unwrap()).collect();
        let hub = Arc::new(Hub::new(HubConfig { limits: limits(), ..HubConfig::default() }, Box::new(|_, _| {}), Box::new(|_, _| {})));
        let log: Arc<Mutex<Vec<(String, Value)>>> = Arc::default();
        let heard = log.clone();
        let folder = std::env::temp_dir().join(format!("station-{}", station::crypt::hex(&random::<8>())));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("old.part"), "left over").unwrap();
        let config = Config { origins: vec![PAGE.into()], page: None, folder: folder.clone(), browsers, largest };
        let station = Station::new(config, Box::new(hub.clone()), Box::new(move |k, d| heard.lock().unwrap().push((k.into(), d.clone()))));
        hub.listen(Arc::new(station.ear()));
        for p in &printers {
            hub.call("printers.connect", &p.connect).unwrap();
        }
        let state =
            station.call("station.start", &json!({"name": "Workshop", "port": 0, "names": {names[0]: "The one by the window"}})).unwrap();
        let house = Self { printers, station, log, folder, address: format!("127.0.0.1:{}", state["port"]) };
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
    }
}

#[test]
fn from_the_page_to_the_plate_of_an_a1() {
    let house = House::new(&["bambu-a1"]);
    let pass = house.pair("Chrome \n on Windows");
    assert_eq!((pass.station.as_str(), pass.address.as_str()), ("Workshop", house.address.as_str()));
    let (mut page, welcome) = house.open(&pass);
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
