//! The print station as a program without a window, for a Raspberry Pi or a home server.
#![cfg(unix)]

use printers::hub::{Config as HubConfig, Hub};
use serde_json::{Value, json};
use station::server::{Browser, Config, Station};
use station::wire::Trouble;
use station::wire::{invitation, origin};
use std::fs;
use std::io::{BufRead, BufReader, IsTerminal, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const HELP: &str = "Prints from the slicer's web page on the printers in this network.

  print-station                      starts the station; it runs until you end it (Ctrl+C)
  print-station code                 a new code, to connect the web page
  print-station yes | no             answers when the station asks before a print
  print-station browsers             where the web page is connected
  print-station forget ID            removes one of them
  print-station queue                what waits, and what was printed lately
  print-station times on | off       lets prints start at a set time, also while you're away
  print-station spoolman ADDRESS     where your Spoolman is, for the spools in the web page (none: forget it)
  print-station printers             the printers set up here
  print-station add SORT ADDRESS     sets one up: bambu, creality or moonraker; asks for what it needs
  print-station remove NAME          removes a printer

  --folder DIR    where everything is kept (else $STATE_DIRECTORY or ~/.local/state/print-station)
  --name NAME     how the station is called
  --port N        where it listens (47800)
  --page ADDRESS  the web page that may use it, instead of the one it was built for; more than once for several addresses
  --ask WHEN      when it asks here before a print: first (print of each web page), always, never

The device with the web page, the station and the printers have to be in the same network.
Bambu Lab printers need LAN Only Mode and Developer Mode.";

/// Set when the program is built for a certain page: its addresses, the main one first, with spaces between them.
const PAGES: Option<&str> = option_env!("PRINT_STATION_PAGES");

struct Setup {
    folder: PathBuf,
    words: Vec<String>,
    options: Vec<(String, String)>,
}

impl Setup {
    fn read() -> Result<Self, String> {
        let (mut words, mut options) = (Vec::new(), Vec::new());
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.strip_prefix("--") {
                Some("help") => return Err(HELP.into()),
                Some(name @ ("folder" | "name" | "port" | "page" | "ask")) => {
                    options.push((name.into(), args.next().ok_or(format!("--{name} needs something after it"))?))
                }
                Some(_) => return Err(format!("{arg}?\n\n{HELP}")),
                None => words.push(arg),
            }
        }
        let env = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
        let given = options.iter().find(|(n, _)| n == "folder").map(|(_, v)| PathBuf::from(v));
        let home = || env("XDG_STATE_HOME").or_else(|| env("HOME").map(|h| h.join(".local/state"))).map(|p| p.join("print-station"));
        let folder = given.or_else(|| env("STATE_DIRECTORY")).or_else(home).ok_or("Where should it keep its things? Use --folder DIR")?;
        fs::DirBuilder::new().recursive(true).mode(0o700).create(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        Ok(Self { folder, words, options })
    }
    fn option(&self, name: &str) -> Option<&str> {
        self.options.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }
}

/// Only for the owner of the program, and never half written.
fn write(path: &Path, value: &Value) -> Result<(), String> {
    let new = path.with_extension("new");
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&new)
        .map_err(|e| format!("{}: {e}", new.display()))?;
    // set up as root for a service that runs as somebody else: what is in the folder belongs to the folder's owner
    if let Some(owner) = path.parent().and_then(|f| fs::metadata(f).ok()) {
        let _ = std::os::unix::fs::fchown(&file, Some(owner.uid()), Some(owner.gid()));
    }
    file.write_all(value.to_string().as_bytes())
        .and_then(|()| file.sync_all())
        .and_then(|()| fs::rename(&new, path))
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn read(path: &Path) -> Result<Value, String> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| format!("{} is damaged.", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(json!([])),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

fn main() {
    if let Err(text) = run() {
        eprintln!("{text}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let setup = Setup::read()?;
    let words: Vec<_> = setup.words.iter().map(String::as_str).collect();
    let printers = setup.folder.join("printers.json");
    match words.as_slice() {
        [] => serve(&setup),
        ["code" | "yes" | "no" | "browsers" | "queue"] => tell(&setup, words[0], ""),
        ["times", on @ ("on" | "off")] => tell(&setup, "times", on),
        ["spoolman"] => tell(&setup, "spoolman", ""),
        ["spoolman", address] => tell(&setup, "spoolman", address),
        ["forget", id] => tell(&setup, "forget", id),
        ["printers"] => {
            for p in read(&printers)?.as_array().into_iter().flatten() {
                println!("{:20} {:10} {}", text(&p["id"]), text(&p["family"]), text(&p["address"]));
            }
            Ok(())
        }
        ["add", family, address] => {
            let hub = Hub::new(HubConfig::default(), Box::new(|_, _| {}), Box::new(|_, _| {}));
            let families = hub.call("printers.families", &json!({})).map_err(|e| e.to_string())?;
            let known = families
                .as_array()
                .into_iter()
                .flatten()
                .find(|f| f["family"] == *family)
                .ok_or("Which sort? bambu, creality or moonraker")?;
            let name = ask("A name for it")?;
            let mut printer = json!({"id": name, "family": family, "address": address});
            for (key, needed) in [("needs", true), ("may_need", false)] {
                for field in known[key].as_array().into_iter().flatten().filter_map(Value::as_str) {
                    let value = ask(&format!("{field}{}", if needed { "" } else { " (empty if it has none)" }))?;
                    if !value.is_empty() {
                        printer[field] = json!(value);
                    }
                }
            }
            let mut all = read(&printers)?;
            let list = all.as_array_mut().ok_or("printers.json is damaged.")?;
            list.retain(|p| p["id"] != printer["id"]);
            list.push(printer);
            write(&printers, &all)?;
            println!("Kept. Start the station again to use it.");
            Ok(())
        }
        ["remove", name] => {
            let mut all = read(&printers)?;
            all.as_array_mut().ok_or("printers.json is damaged.")?.retain(|p| p["id"] != *name);
            write(&printers, &all)
        }
        _ => Err(HELP.into()),
    }
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

fn ask(what: &str) -> Result<String, String> {
    print!("{what}: ");
    std::io::stdout().flush().map_err(|e| e.to_string())?;
    let mut line = String::new();
    std::io::stdin().read_line(&mut line).map_err(|e| e.to_string())?;
    Ok(line.trim().to_owned())
}

/// Speaks to the station that runs already.
fn tell(setup: &Setup, word: &str, about: &str) -> Result<(), String> {
    let mut stream = UnixStream::connect(setup.folder.join("control")).map_err(|_| "The station is not running.")?;
    writeln!(stream, "{word} {about}").map_err(|e| e.to_string())?;
    let _ = stream.shutdown(std::net::Shutdown::Write);
    for line in BufReader::new(stream).lines().map_while(Result::ok) {
        println!("{line}");
    }
    Ok(())
}

fn serve(setup: &Setup) -> Result<(), String> {
    let given: Vec<String> = setup.options.iter().filter(|(n, _)| n == "page").map(|(_, v)| v.clone()).collect();
    let pages = if given.is_empty() { PAGES.unwrap_or_default().split_whitespace().map(str::to_owned).collect() } else { given };
    let page = pages.first().ok_or("Which web page may use it? --page https://...")?.clone();
    let origins =
        pages.iter().map(|p| origin(p).ok_or(format!("{p}: the address of a web page begins with https://"))).collect::<Result<_, _>>()?;
    let hub_config =
        HubConfig { trust_file: Some(setup.folder.join("trust.json")), folder: Some(setup.folder.join("prints")), ..HubConfig::default() };
    let hub = Arc::new(Hub::new(hub_config, Box::new(|_, _| {}), Box::new(|_, _| {})));
    let kept = setup.folder.join("browsers.json");
    let browsers: Vec<Browser> =
        serde_json::from_value(read(&kept)?).map_err(|_| "browsers.json is damaged. Delete it and connect the web page again.")?;
    let config = Config { origins, page: Some(page.clone()), folder: setup.folder.join("files"), browsers, largest: 1 << 30 };
    let asked = std::sync::Mutex::new(0);
    let hear = move |kind: &str, data: &Value| match kind {
        "station_keep" => {
            if let Err(e) = write(&kept, &data["browsers"]) {
                eprintln!("{e}");
            }
        }
        _ => {
            for j in data["jobs"].as_array().into_iter().flatten().filter(|j| j["job"]["stage"] == "asking") {
                let job = j["job"]["job"].as_u64().unwrap_or_default();
                let mut asked = asked.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                if *asked < job {
                    *asked = job;
                    println!(
                        "{} wants to print {} on {}. Is the plate empty? yes or no",
                        text(&j["browser"]),
                        text(&j["job"]["name"]),
                        text(&j["printer_name"])
                    );
                }
            }
        }
    };
    let station = Arc::new(Station::new(config, Box::new(hub.clone()), Box::new(hear)));
    hub.listen(Arc::new(station.ear()));
    let printers = read(&setup.folder.join("printers.json"))?;
    let mut names = json!({});
    for p in printers.as_array().into_iter().flatten() {
        names[text(&p["id"])] = p["id"].clone();
        if let Err(e) = hub.call("printers.connect", p) {
            eprintln!("{}: {e}", text(&p["id"]));
        }
    }
    let port = setup.option("port").map(|p| p.parse::<u16>().map_err(|_| "--port needs a number")).transpose()?;
    let start = json!({"name": setup.option("name"), "port": port, "ask": setup.option("ask"), "names": names});
    let state = station.call("station.start", &start).map_err(|e| e.to_string())?;
    println!("The print station is on: {}", addresses(&state).join(" or "));
    if printers.as_array().is_none_or(Vec::is_empty) {
        println!("No printer is set up yet: print-station add SORT ADDRESS");
    }

    // the other calls of this program come in here; the folder is closed to other users
    let door = setup.folder.join("control");
    let _ = fs::remove_file(&door);
    let ear = UnixListener::bind(&door).map_err(|e| format!("{}: {e}", door.display()))?;
    let (other, own, link) = (station.clone(), hub.clone(), page.clone());
    std::thread::spawn(move || {
        for stream in ear.incoming().map_while(Result::ok) {
            let mut line = String::new();
            if BufReader::new(&stream).read_line(&mut line).is_ok() {
                let _ = writeln!(&stream, "{}", obey(&other, &own, &link, &line));
            }
        }
    });
    if state["browsers"].as_array().is_none_or(Vec::is_empty) {
        println!("{}", obey(&station, &hub, &page, "code"));
    }
    if std::io::stdin().is_terminal() {
        for line in std::io::stdin().lock().lines().map_while(Result::ok).filter(|l| !l.trim().is_empty()) {
            println!("{}", obey(&station, &hub, &page, &line));
        }
    }
    loop {
        std::thread::park();
    }
}

/// Never empty: without a network at least this computer itself reaches it.
fn addresses(state: &Value) -> Vec<String> {
    let all: Vec<_> = state["addresses"].as_array().into_iter().flatten().map(|a| format!("{}:{}", text(a), state["port"])).collect();
    if all.is_empty() { vec![format!("127.0.0.1:{}", state["port"])] } else { all }
}

fn obey(station: &Station, hub: &Hub, page: &str, line: &str) -> String {
    let (word, about) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
    let call = |command: &str, args: Value| station.call(command, &args);
    let out = match word {
        "code" => call("station.code", json!({})).map(|state| {
            let digits = text(&state["code"]["digits"]);
            let address = addresses(&state).remove(0);
            let link = invitation(page, &address, digits);
            let picture = qrcode::QrCode::new(link.as_bytes())
                .map(|c| c.render::<qrcode::render::unicode::Dense1x2>().quiet_zone(true).build())
                .unwrap_or_default();
            format!(
                "{picture}\nWeb page {page}\nAddress {address}, code {} {} (for five minutes, for one device)",
                &digits[..3],
                &digits[3..]
            )
        }),
        "yes" | "no" => call("station.state", json!({})).map(|state| {
            let waiting: Vec<_> = state["jobs"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|j| j["job"]["stage"] == "asking")
                .map(|j| j["job"]["job"].clone())
                .collect();
            for job in &waiting {
                let _ = call("station.answer", json!({"job": job, "yes": word == "yes"}));
            }
            if waiting.is_empty() { "Nothing is waiting.".into() } else { "Good.".into() }
        }),
        "browsers" => call("station.state", json!({})).map(|state| {
            let one = |b: &Value| {
                format!("{}  {}{}", text(&b["id"]), text(&b["label"]), if b["here"] == json!(true) { "  (here now)" } else { "" })
            };
            state["browsers"].as_array().into_iter().flatten().map(one).collect::<Vec<_>>().join("\n")
        }),
        "times" => hub
            .call("printers.queue_times", &json!({"on": about == "on"}))
            .map(|_| {
                if about == "on" {
                    "Prints may start at a set time. Somebody should be near all the same."
                } else {
                    "Nothing starts by itself."
                }
                .into()
            })
            .map_err(|e| Trouble::new("", e.to_string(), "")),
        "queue" => {
            let list = |command: &str, key: &str| {
                let all = hub.call(command, &json!({})).unwrap_or_default();
                let all = if key.is_empty() { all } else { all[key].clone() };
                all.as_array().cloned().unwrap_or_default()
            };
            let waiting = list("printers.queue", "waiting")
                .into_iter()
                .map(|w| format!("waits    {}  for {}", text(&w["name"]), w["printer"].as_str().unwrap_or("any printer")));
            let printed = list("printers.journal", "")
                .into_iter()
                .map(|p| format!("{:8} {}  on {}", text(&p["state"]), text(&p["name"]), text(&p["printer"])));
            let all: Vec<String> = waiting.chain(printed).collect();
            Ok(if all.is_empty() { "Nothing waits, and nothing was printed lately.".into() } else { all.join("\n") })
        }
        "spoolman" => spoolman(hub, about),
        "forget" => call("station.remove", json!({"id": about})).map(|_| "Forgotten.".into()),
        _ => return "code, yes, no, browsers, queue, times on, times off, spoolman ADDRESS or forget ID".into(),
    };
    out.unwrap_or_else(|e| e.to_string())
}

/// Where the person's Spoolman is, or a new address for it, which is tried at once.
fn spoolman(hub: &Hub, address: &str) -> Result<String, Trouble> {
    let trouble = |e: printers::Error| Trouble::new("", e.to_string(), "");
    if address.is_empty() {
        let now = hub.call("printers.spoolman", &json!({})).map_err(trouble)?;
        return Ok(now["address"]
            .as_str()
            .map_or("There is no address yet: print-station spoolman ADDRESS".into(), |a| format!("Spoolman is at {a}")));
    }
    if address == "none" {
        return hub.call("printers.spoolman_set", &json!({})).map(|_| "Forgotten.".into()).map_err(trouble);
    }
    let (tell, told) = std::sync::mpsc::channel();
    let tell = std::sync::Mutex::new(tell);
    hub.listen(Arc::new(move |kind: &str, data: &Value| {
        if kind == "spoolman" {
            // nobody listens any more after the answer
            let _ = tell.lock().unwrap_or_else(std::sync::PoisonError::into_inner).send(data.clone());
        }
    }));
    let job = hub.call("printers.spoolman_set", &json!({"address": address})).map_err(trouble)?["job"].clone();
    while let Ok(said) = told.recv_timeout(std::time::Duration::from_secs(30)) {
        if said["job"] == job {
            return Ok(match said["error"]["text"].as_str() {
                Some(text) => format!("{text} {}", said["error"]["hint"].as_str().unwrap_or_default()).trim().to_owned(),
                None => {
                    format!("Spoolman {} is at {}. The web page can read your spools now.", text(&said["version"]), text(&said["address"]))
                }
            });
        }
    }
    Ok("Spoolman does not answer.".into())
}
