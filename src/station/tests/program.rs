//! The program without a window, as somebody at a Raspberry Pi has it.
#![cfg(all(unix, feature = "standins", feature = "program"))]

use printers::standin::Standin;
use serde_json::json;
use station::native::{Client, pair};
use station::wire::*;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PAGE: &str = "https://page.example";

struct Program(Child, Arc<Mutex<String>>);
impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn command(folder: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_print-station"));
    c.arg("--folder").arg(folder);
    c
}

fn start(folder: &Path, port: &str) -> Program {
    let mut child = command(folder)
        .args(["--page", "https://page.example/app/", "--port", port, "--name", "Attic"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let said: Arc<Mutex<String>> = Arc::default();
    for pipe in [Box::new(child.stdout.take().unwrap()) as Box<dyn std::io::Read + Send>, Box::new(child.stderr.take().unwrap())] {
        let said = said.clone();
        std::thread::spawn(move || {
            BufReader::new(pipe).lines().map_while(Result::ok).for_each(|l| said.lock().unwrap().push_str(&(l + "\n")))
        });
    }
    let program = Program(child, said);
    until("the start", || program.1.lock().unwrap().contains("is on"));
    program
}

fn until(what: &str, done: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < end, "waited in vain for {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn say(folder: &Path, words: &[&str]) -> (bool, String) {
    let out = command(folder).args(words).output().unwrap();
    (out.status.success(), String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).into_owned())
}

#[test]
fn more_than_one_page() {
    let folder = folder();
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("printers.json"), "[]").unwrap();
    // what is no address of a page is said, and nothing starts
    for bad in ["http://page.example/app/", "page.example", "https://*.example"] {
        let (fine, said) = say(&folder, &["--page", "https://page.example/app/", "--page", bad]);
        assert!(!fine && said.contains(bad) && said.contains("begins with https://"), "{said}");
    }
    let mut child = command(&folder)
        .args(["--page", "https://new.example/app/", "--page", "https://old.example/Slicer/app/", "--port", "0"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut said = String::new();
    let mut lines = BufReader::new(child.stdout.take().unwrap());
    while !said.contains("is on") {
        assert!(lines.read_line(&mut said).unwrap() > 0, "{said}");
    }
    let program = Program(child, Arc::default());
    let (_, code) = say(&folder, &["code"]);
    assert!(code.contains("\nWeb page https://new.example/app/\n") && !code.contains("old.example"), "the main one: {code}");
    let (address, digits) = code.split_once("Address ").and_then(|(_, t)| t.split_once(", code ")).unwrap_or_else(|| panic!("{code}"));
    let digits: String = digits.chars().take(7).filter(char::is_ascii_digit).collect();
    let address = format!("127.0.0.1:{}", address.rsplit(':').next().unwrap());
    pair(&address, "https://old.example", &digits, "Old").unwrap();
    assert!(pair(&address, "https://other.example", "123456", "Other").is_err());
    drop(program);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn where_spoolman_is() {
    let shelf = printers::standin::spoolman::Spoolman::start(0).unwrap();
    let folder = folder();
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("printers.json"), "[]").unwrap();
    let program = start(&folder, "0");
    assert_eq!(say(&folder, &["spoolman"]).1, "There is no address yet: print-station spoolman ADDRESS\n");
    assert!(say(&folder, &["spoolman", "127.0.0.1:9"]).1.starts_with("Spoolman does not answer. Look whether it is running"));
    assert!(say(&folder, &["spoolman", "http://192.0.2.1:7912"]).1.starts_with("This address is not in your own network."));
    let right = format!("Spoolman 0.27.1 is at {}. The web page can read your spools now.\n", shelf.address);
    assert_eq!(say(&folder, &["spoolman", &format!("{}/home", shelf.address)]).1, right);
    drop(program);
    let program = start(&folder, "0");
    assert_eq!(say(&folder, &["spoolman"]).1, format!("Spoolman is at {}\n", shelf.address));
    assert_eq!(say(&folder, &["spoolman", "none"]).1, "Forgotten.\n");
    drop(program);
    std::fs::remove_dir_all(&folder).unwrap();
}

fn folder() -> PathBuf {
    std::env::temp_dir().join(format!("print-station-{}", station::crypt::hex(&station::crypt::random::<8>())))
}

#[test]
fn a_print_from_the_attic() {
    let printer = Standin::start("bambu-a1", 0).unwrap();
    let folder = folder();
    assert_eq!(say(&folder, &["code"]), (false, "The station is not running.\n".into()));
    let mut connect = printer.connect.clone();
    connect["id"] = json!("The small one");
    std::fs::write(folder.join("printers.json"), json!([connect]).to_string()).unwrap();
    let program = start(&folder, "0");
    let port = {
        let said = program.1.lock().unwrap();
        said.lines().next().unwrap().rsplit(':').next().unwrap().trim().to_owned()
    };
    let (_, said) = say(&folder, &["code"]);
    let line = said.lines().find(|l| l.starts_with("Address")).unwrap_or_else(|| panic!("{said}"));
    let code: String = line.split("code ").nth(1).unwrap()[..7].into();
    assert!(said.contains('█'), "the picture code\n{said}");
    let address = format!("127.0.0.1:{port}");
    let pass = pair(&address, PAGE, &code, "Chrome").unwrap();
    assert_eq!(pass.station, "Attic");
    let (mut page, _) = Client::open(&pass, PAGE).unwrap();
    until("the printer", || Client::open(&pass, PAGE).unwrap().1.printers.iter().any(|p| p.online && p.name == "The small one"));
    let file = {
        // stored, not packed: enough for a simulated printer
        let mut z = Vec::new();
        let name = "Metadata/plate_1.gcode";
        let head = [
            &20u16.to_le_bytes()[..],
            &[0; 8],
            &crc(b"G28\n").to_le_bytes(),
            &4u32.to_le_bytes(),
            &4u32.to_le_bytes(),
            &(name.len() as u16).to_le_bytes(),
            &[0, 0],
        ]
        .concat();
        z.write_all(&[b"PK\x03\x04", head.as_slice(), name.as_bytes(), b"G28\n"].concat()).unwrap();
        let from = z.len() as u32;
        let list = [b"PK\x01\x02\x14\0", head.as_slice(), &[0; 14], name.as_bytes()].concat();
        z.extend(
            [list.as_slice(), b"PK\x05\x06\0\0\0\0\x01\0\x01\0", &(list.len() as u32).to_le_bytes(), &from.to_le_bytes(), &[0, 0]].concat(),
        );
        z
    };
    let order = Order {
        printer: "The small one".into(),
        name: "box".into(),
        size: 0,
        start: true,
        level_bed: None,
        timelapse: None,
        plate: None,
        filaments: vec![],
        other_model: false,
        later: false,
        spool: None,
    };
    let job = std::thread::scope(|s| {
        s.spawn(|| {
            until("the question", || program.1.lock().unwrap().contains("Chrome wants to print box.gcode.3mf on The small one"));
            assert_eq!(say(&folder, &["yes"]), (true, "Good.\n".into()));
        });
        page.print(order.clone(), &file, &mut |_| {}).unwrap()
    });
    assert_eq!((job.stage, job.trouble), (Stage::Started, None));
    // one more for later, and what was printed
    let end = page.print(Order { name: "lid".into(), later: true, ..order }, &file, &mut |_| {}).unwrap();
    assert_eq!(end.stage, Stage::Queued);
    let (_, list) = say(&folder, &["queue"]);
    assert!(list.contains("waits    lid.gcode.3mf  for The small one") && list.contains("box.gcode.3mf  on The small one"), "{list}");
    assert!(say(&folder, &["times", "on"]).1.contains("may start") && say(&folder, &["times", "off"]).1.contains("Nothing starts"));
    assert!(say(&folder, &["browsers"]).1.contains("Chrome  (here now)"));
    // only the owner can read what is kept, and no secret was printed
    for name in ["browsers.json", "files"] {
        let mode = std::fs::metadata(folder.join(name)).unwrap().permissions().mode() & 0o077;
        assert!(name == "files" || mode == 0, "{name} {mode:o}");
    }
    assert_eq!(std::fs::metadata(&folder).unwrap().permissions().mode() & 0o077, 0);
    let said = program.1.lock().unwrap().clone();
    let key = std::fs::read_to_string(folder.join("browsers.json")).unwrap().split("\"key\":\"").nth(1).unwrap()[..64].to_owned();
    for secret in printer.secrets().iter().chain([&key]) {
        assert!(!said.contains(secret.as_str()), "{said}");
    }
    drop(program);
    // the next day
    let _program = start(&folder, &port);
    let (_, welcome) = Client::open(&pass, PAGE).unwrap();
    assert_eq!(welcome.name, "Attic");
    assert!(say(&folder, &["queue"]).1.contains("waits    lid.gcode.3mf"), "it still waits");
    let id = station::crypt::hex(&pass.id.0);
    assert!(say(&folder, &["forget", &id]).0);
    assert_eq!(Client::open(&pass, PAGE).err().unwrap().kind, "unknown");
    std::fs::remove_dir_all(folder).unwrap();
}

fn crc(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0, |c, b| (0..8).fold(c ^ u32::from(*b), |c, _| if c & 1 == 1 { c >> 1 ^ 0xedb8_8320 } else { c >> 1 }))
}

#[test]
fn a_printer_is_set_up_with_questions() {
    let folder = folder();
    let mut child = command(&folder).args(["add", "bambu", "192.168.1.30"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(b"A1\n12345678\n01P00A000000000\n\n\n\n").unwrap();
    let out = child.wait_with_output().unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{said}");
    let kept: serde_json::Value = serde_json::from_slice(&std::fs::read(folder.join("printers.json")).unwrap()).unwrap();
    assert_eq!(
        (kept[0]["id"].as_str(), kept[0]["family"].as_str(), kept[0]["code"].as_str()),
        (Some("A1"), Some("bambu"), Some("12345678")),
        "{kept}"
    );
    let (_, list) = say(&folder, &["printers"]);
    assert!(list.contains("192.168.1.30") && !list.contains("12345678"), "{list}");
    assert!(!say(&folder, &["add", "toaster", "192.168.1.30"]).0);
    assert!(say(&folder, &["remove", "A1"]).0 && say(&folder, &["printers"]).1.is_empty());
    assert!(!say(&folder, &["--page"]).0 && !say(&folder, &["dance"]).0);
    std::fs::remove_dir_all(folder).unwrap();
}
