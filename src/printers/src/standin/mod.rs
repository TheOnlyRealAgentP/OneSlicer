//! Printers made of code, for tests and for trying the app without a printer. They behave like the public documentation
//! says, including the awkward parts, and can be made to misbehave while they run.
//!
//! The servers in here share no code with the clients they test (except the readers for DNS), so that a misunderstanding
//! in one of them shows.

pub mod bambu;
#[cfg(target_os = "linux")]
pub mod cable;
pub mod creality;
#[cfg(feature = "later")]
pub mod duet;
#[cfg(feature = "later")]
pub mod elegoo;
#[cfg(feature = "later")]
pub mod flashforge;
pub mod http;
pub mod marlin;
pub mod moonraker;
pub mod mqtt;
#[cfg(feature = "later")]
pub mod octoprint;
pub mod prusalink;
#[cfg(feature = "later")]
pub mod repetier;
#[cfg(feature = "later")]
pub mod simple;
pub mod spoolman;
pub mod tls;

use crate::model::Family;
use crate::net::stop::Stop;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::io;
#[cfg(feature = "later")]
use std::net::UdpSocket;
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// What can go wrong. May be changed at any time.
#[derive(Clone, Debug, Default)]
pub struct Faults {
    /// Refuses the right code, key or password, too.
    pub wrong_secret: bool,
    /// The switch that lets other programs in is off.
    pub locked: bool,
    pub too_many: bool,
    pub full: bool,
    pub no_card: bool,
    /// Hangs up after this many bytes of a file.
    pub cut_file: Option<u64>,
    /// Stops reading after this many bytes of a file, but does not hang up.
    pub stall_file: Option<u64>,
    /// Takes this long for every 16 kB of a file.
    pub drip: Option<Duration>,
    /// Not a fault: the one foreign web page that may use the printer (`cors_domains` of Moonraker, the setting of OctoPrint).
    pub page: Option<String>,
    /// Keeps only a part of the file but says that all is well, if the protocol allows such a lie.
    pub lose_bytes: bool,
    /// Waits before every answer.
    pub slow: Option<Duration>,
    /// Takes connections but never says a word.
    pub silent: bool,
    /// Hangs up every new connection at once.
    pub hang_up: bool,
    /// Sends odd messages between the real ones.
    pub odd: bool,
    /// Sends one message that is larger than anything reasonable.
    pub huge: bool,
    /// Says yes to orders and does nothing.
    pub ignore_orders: bool,
    /// Knows only a few colors for its slots, and takes the nearest: here the one with a zero at the end of each part.
    pub few_colors: bool,
    /// Refuses to start any print.
    pub refuse_start: bool,
    /// Forgets everybody who is signed in, once.
    pub forget_session: bool,
    /// Not a fault: Creality's newest software, which leaves out parts by the numbers in a picture.
    pub pictures: bool,
    /// Does not answer the question for the names of the parts.
    pub no_names: bool,
    /// Hangs up when it is asked for filament boxes it does not have.
    pub touchy_boxes: bool,
    /// Hangs up when it is asked how its boxes are set.
    pub touchy_config: bool,
    /// A Prusa that asks at its own screen before it prints, because a filament does not fit its slot.
    pub asks_first: bool,
    /// Hangs up right after it has taken the order to start, as K1 printers do.
    pub hang_up_after_start: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Doing {
    #[default]
    Idle,
    Preparing,
    Printing,
    Paused,
    Stopping,
    Finished,
    Stopped,
    Failed,
}

impl Doing {
    pub fn has_job(self) -> bool {
        matches!(self, Doing::Preparing | Doing::Printing | Doing::Paused | Doing::Stopping)
    }
}

/// What can be moved, blown and tuned by hand.
#[derive(Clone, Debug)]
pub struct Hands {
    pub at: [f64; 3],
    pub homed: [bool; 3],
    /// how a move is meant, and how it was meant when that was saved
    pub relative: bool,
    pub saved: Option<bool>,
    /// percent, by the name in the order
    pub fans: BTreeMap<String, f64>,
    pub flow: f64,
    pub offset: f64,
    pub advance: f64,
    pub acceleration: f64,
    pub velocity: f64,
    /// Everything was stopped at once; only a restart helps.
    pub dead: bool,
}

impl Default for Hands {
    fn default() -> Self {
        Self {
            at: [0.0, 0.0, 10.0],
            homed: [false; 3],
            relative: false,
            saved: None,
            fans: BTreeMap::new(),
            flow: 100.0,
            offset: 0.0,
            advance: 0.04,
            acceleration: 10_000.0,
            velocity: 500.0,
            dead: false,
        }
    }
}

/// The printer behind the protocol. It prints every file in the same short time.
#[derive(Clone, Debug)]
pub struct Machine {
    pub doing: Doing,
    since: Instant,
    pub file: String,
    pub percent: f64,
    ticked: Instant,
    pub nozzle: (f64, f64),
    pub bed: (f64, f64),
    pub light: bool,
    pub speed: i64,
    pub files: BTreeMap<String, Vec<u8>>,
    /// Every order that came in, in the words of the protocol.
    pub orders: Vec<Value>,
    pub print_time: Duration,
    pub prepare_time: Duration,
    pub error: i64,
    /// The parts that were left out, as the printer calls them.
    pub skipped: Vec<String>,
    /// Which plate of a project file is printed.
    pub plate: u32,
    /// The Spoolman it reports to, and the spool it prints from.
    pub shelf: Option<spoolman::Shelf>,
    pub spool: Option<i64>,
    /// It goes on with another spool of the same material.
    pub refill: bool,
    /// Creality: what a person has written into the slots, by box and place. Empty after a restart, if the printer forgets it.
    pub written: BTreeMap<(i64, i64), Value>,
    /// When that was; with `STANDIN_FORGETS=20` it is gone after so many seconds, for looking at it in the app.
    pub wrote: Option<Instant>,
    /// Happy Hare: the gate of each tool.
    pub gates: Vec<i64>,
    /// QIDI: what was saved with `SAVE_VARIABLE`.
    pub kept: Map<String, Value>,
    /// It has begun to find its start position, which takes a moment.
    pub homing: Option<Instant>,
    pub hands: Hands,
    /// The slot whose filament is in the nozzle, as the family calls it, and what is being fed right now: in or out, which, since when.
    pub loaded: Option<String>,
    pub feeding: Option<(bool, String, Instant)>,
    /// Filament units that dry: number, minutes that are left.
    pub drying: BTreeMap<i64, i64>,
    /// Klipper: every script takes so many milliseconds, one after the other, while everything else is answered at once.
    pub behind: u64,
    /// Klipper: somebody else's program feeds it a print that is no file of its own.
    pub foreign: bool,
    /// Klipper: scripts get lost.
    pub lose: bool,
    pub lost: u32,
    /// Klipper: what was ordered moves until then, and it says "Printing" meanwhile and for a moment longer.
    pub moves: Option<Instant>,
    /// Creality: somebody else brings plate and nozzle to this distance now.
    pub shoved: Option<f64>,
}

impl Default for Machine {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            doing: Doing::Idle,
            since: now,
            file: String::new(),
            percent: 0.0,
            ticked: now,
            nozzle: (24.5, 0.0),
            bed: (23.0, 0.0),
            light: false,
            speed: 100,
            files: BTreeMap::new(),
            orders: Vec::new(),
            print_time: Duration::from_secs(4),
            prepare_time: Duration::from_millis(200),
            error: 0,
            skipped: Vec::new(),
            plate: 0,
            shelf: None,
            spool: None,
            refill: false,
            written: BTreeMap::new(),
            wrote: None,
            gates: vec![0, 1, 2, 3],
            kept: Map::new(),
            homing: None,
            hands: Hands::default(),
            loaded: None,
            feeding: None,
            drying: BTreeMap::new(),
            behind: 0,
            foreign: false,
            lose: false,
            lost: 0,
            moves: None,
            shoved: None,
        }
    }
}

pub const LAYERS: i64 = 100;

impl Machine {
    /// How long it has been doing what it does.
    pub fn since_start(&self) -> Duration {
        self.since.elapsed()
    }

    /// Lets time pass.
    /// Filament goes in or out. It stays hot afterwards, as some printers do.
    pub fn feed(&mut self, load: bool, slot: &str) {
        assert!(!self.doing.has_job() && self.feeding.is_none(), "it is free");
        self.nozzle.1 = 220.0;
        self.feeding = Some((load, slot.to_owned(), Instant::now()));
    }

    pub fn tick(&mut self) {
        if let Some((load, slot, since)) = &self.feeding
            && since.elapsed() > Duration::from_millis(1500)
        {
            (self.loaded, self.feeding) = (load.then(|| slot.clone()), None);
        }
        let passed = self.ticked.elapsed().as_secs_f64();
        self.ticked = Instant::now();
        for (now, target) in [&mut self.nozzle, &mut self.bed] {
            let goal = if *target > 0.0 { *target } else { 24.0 };
            // heats and cools within a second or so
            *now += (goal - *now) * (passed * 4.0).min(1.0);
        }
        let limit = |time: Duration, since: Instant| since.elapsed() >= time;
        match self.doing {
            Doing::Preparing if limit(self.prepare_time, self.since) => self.go(Doing::Printing),
            Doing::Printing => {
                self.percent += passed / self.print_time.as_secs_f64() * 100.0;
                if self.percent >= 100.0 {
                    self.percent = 100.0;
                    self.cool();
                    self.go(Doing::Finished);
                }
            }
            Doing::Stopping if limit(Duration::from_millis(200), self.since) => self.go(Doing::Stopped),
            _ => {}
        }
    }

    fn go(&mut self, doing: Doing) {
        self.doing = doing;
        self.since = Instant::now();
    }

    fn cool(&mut self) {
        self.nozzle.1 = 0.0;
        self.bed.1 = 0.0;
    }

    pub fn start(&mut self, file: &str) -> bool {
        if self.doing.has_job() {
            return false;
        }
        self.file = file.to_owned();
        self.percent = 0.0;
        self.error = 0;
        self.skipped.clear();
        self.nozzle.1 = 210.0;
        self.bed.1 = 60.0;
        self.go(Doing::Preparing);
        true
    }

    pub fn pause(&mut self) -> bool {
        let can = matches!(self.doing, Doing::Printing | Doing::Preparing);
        if can {
            self.go(Doing::Paused);
        }
        can
    }

    pub fn resume(&mut self) -> bool {
        let can = self.doing == Doing::Paused;
        if can {
            self.go(Doing::Printing);
        }
        can
    }

    pub fn stop(&mut self) -> bool {
        let can = self.doing.has_job();
        if can {
            self.cool();
            self.go(Doing::Stopping);
        }
        can
    }

    /// What Klipper learns from the lines `EXCLUDE_OBJECT_DEFINE` of the file: name, center, outline; sorted by name.
    pub fn parts(&self) -> Vec<Value> {
        let Some(file) = self.files.get(&self.file).filter(|_| self.doing.has_job() || self.doing == Doing::Finished) else {
            return Vec::new();
        };
        let text = String::from_utf8_lossy(&file[..file.len().min(4 << 20)]);
        let mut out = Vec::new();
        for line in text.lines().filter_map(|l| l.strip_prefix("EXCLUDE_OBJECT_DEFINE ")) {
            let word = |key: &str| line.split(' ').find_map(|w| w.strip_prefix(key));
            let Some(name) = word("NAME=") else { continue };
            let list = |text: &str| serde_json::from_str::<Value>(text).unwrap_or(Value::Null);
            let mut one = json!({"name": name.to_uppercase()});
            if let Some(center) = word("CENTER=") {
                one["center"] = list(&format!("[{center}]"));
            }
            if let Some(polygon) = word("POLYGON=") {
                one["polygon"] = list(polygon);
            }
            out.push(one);
        }
        out.sort_by_key(|o| o["name"].as_str().unwrap_or_default().to_owned());
        out
    }

    /// The part that is being printed: one after the other, each for a while.
    pub fn current(&self) -> Option<String> {
        let parts = self.parts();
        let turn = (self.percent * 2.0) as usize;
        (self.doing == Doing::Printing && !parts.is_empty())
            .then(|| parts[turn % parts.len()]["name"].as_str().unwrap_or_default().to_owned())
    }

    pub fn layer(&self) -> i64 {
        (self.percent * LAYERS as f64 / 100.0) as i64
    }

    pub fn left(&self) -> f64 {
        self.print_time.as_secs_f64() * (100.0 - self.percent) / 100.0
    }

    pub fn spent(&self) -> f64 {
        self.print_time.as_secs_f64() * self.percent / 100.0
    }
}

/// What a running stand-in shares with its connections and with the test.
#[derive(Clone)]
pub struct Bench {
    machine: Arc<Mutex<Machine>>,
    faults: Arc<Mutex<Faults>>,
    /// Ends the connections that are open right now, not the printer.
    pub line: Arc<Mutex<Stop>>,
    pub stop: Stop,
}

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Bench {
    fn new() -> Self {
        let stop = Stop::new();
        Self { machine: Arc::default(), faults: Arc::default(), line: Arc::new(Mutex::new(stop.child())), stop }
    }

    /// The printer as it is right now.
    pub fn machine(&self) -> MutexGuard<'_, Machine> {
        let mut machine = lock(&self.machine);
        machine.tick();
        machine
    }

    pub fn faults(&self) -> Faults {
        lock(&self.faults).clone()
    }

    pub fn note(&self, order: Value) {
        self.machine().orders.push(order);
    }

    fn line(&self) -> Stop {
        lock(&self.line).clone()
    }

    /// Opens a door on this device and serves every connection in a thread of its own.
    fn tcp(&self, port: u16, serve: impl Fn(TcpStream, &Bench) -> io::Result<()> + Send + Sync + 'static) -> io::Result<u16> {
        let listener = TcpListener::bind(("127.0.0.1", port))?;
        let port = listener.local_addr()?.port();
        listener.set_nonblocking(true)?;
        let bench = self.clone();
        let serve = Arc::new(serve);
        thread::spawn(move || {
            while !bench.stop.is_stopped() {
                match listener.accept() {
                    Ok((socket, _)) => {
                        let (bench, serve) = (bench.clone(), serve.clone());
                        thread::spawn(move || {
                            let _ = socket.set_nonblocking(false);
                            let _ = socket.set_nodelay(true);
                            let faults = bench.faults();
                            if faults.hang_up {
                                return;
                            }
                            // the guard ends the connection when the test pulls the cable
                            let Ok(_guard) = bench.line().guard(&socket) else { return };
                            if faults.silent {
                                let _ = bench.line().wait(Duration::from_secs(600));
                                return;
                            }
                            let _ = serve(socket, &bench);
                        });
                    }
                    Err(_) => thread::sleep(Duration::from_millis(3)),
                }
            }
        });
        Ok(port)
    }

    /// Answers questions over UDP.
    #[cfg(feature = "later")]
    fn udp(&self, port: u16, answer: impl Fn(&[u8]) -> Option<Vec<u8>> + Send + 'static) -> io::Result<u16> {
        let socket = UdpSocket::bind(("127.0.0.1", port))?;
        let port = socket.local_addr()?.port();
        socket.set_read_timeout(Some(Duration::from_millis(50)))?;
        let bench = self.clone();
        thread::spawn(move || {
            let mut packet = [0; 2000];
            while !bench.stop.is_stopped() {
                if let Ok((size, from)) = socket.recv_from(&mut packet)
                    && !bench.faults().silent
                    && let Some(answer) = answer(&packet[..size])
                {
                    let _ = socket.send_to(&answer, from);
                }
            }
        });
        Ok(port)
    }
}

/// A running printer made of code. It ends when this is dropped.
pub struct Standin {
    pub name: &'static str,
    pub family: Family,
    pub bench: Bench,
    /// The arguments for `printers.connect`.
    pub connect: Value,
    /// Gives the printer a new certificate, as after a repair. `None`: it has none.
    new_certificate: Option<Box<dyn Fn() + Send + Sync>>,
}

impl Drop for Standin {
    fn drop(&mut self) {
        self.bench.stop.stop();
    }
}

/// More printers of the same families, with other filament units.
pub const WITH_UNITS: &[&str] =
    &["bambu-h2s", "creality-two", "creality-real", "happy-hare", "qidi-box", "afc", "snapmaker-u1", "prusa-mmu3", "prusa-indx"];

/// All there are. Some families have several, because their members differ a lot.
#[cfg(not(feature = "later"))]
pub const NAMES: &[&str] =
    &["creality-k2", "creality-new", "creality-k1c", "moonraker-k2", "moonraker", "moonraker-key", "bambu-a1", "bambu-p2s", "prusalink"];
#[cfg(feature = "later")]
pub const NAMES: &[&str] = &[
    "creality-k2",
    "creality-new",
    "creality-k1c",
    "moonraker-k2",
    "moonraker",
    "moonraker-key",
    "bambu-a1",
    "bambu-p2s",
    "creality-box",
    "octoprint",
    "prusalink",
    "duet",
    "duet-sbc",
    "repetier",
    "elegoo-cc",
    "elegoo-cc2",
    "flashforge",
    "mks",
    "esp3d",
];

impl Standin {
    /// `base` 0 lets the system choose the ports; otherwise they are counted up from there.
    pub fn start(name: &str, base: u16) -> io::Result<Self> {
        let ports = Ports { base, next: 0 };
        match name {
            "bambu-a1" => bambu::start("bambu-a1", ports),
            "bambu-p2s" => bambu::start("bambu-p2s", ports),
            "bambu-h2s" => bambu::start("bambu-h2s", ports),
            "creality-k1c" => creality::start("creality-k1c", ports),
            "creality-k2" => creality::start("creality-k2", ports),
            "creality-new" => creality::start("creality-new", ports),
            "creality-two" => creality::start("creality-two", ports),
            "creality-real" => creality::start("creality-real", ports),
            #[cfg(feature = "later")]
            "creality-box" => simple::creality_box(ports),
            "moonraker" | "moonraker-key" | "moonraker-k2" | "happy-hare" | "qidi-box" | "afc" | "snapmaker-u1" => {
                moonraker::start(name, ports)
            }
            #[cfg(feature = "later")]
            "octoprint" => octoprint::start(ports),
            "prusalink" | "prusa-mmu3" | "prusa-indx" => prusalink::start(name, ports),
            #[cfg(feature = "later")]
            "duet" => duet::start("duet", ports),
            #[cfg(feature = "later")]
            "duet-sbc" => duet::start("duet-sbc", ports),
            #[cfg(feature = "later")]
            "repetier" => repetier::start(ports),
            #[cfg(feature = "later")]
            "elegoo-cc" => elegoo::cc(ports),
            #[cfg(feature = "later")]
            "elegoo-cc2" => elegoo::cc2(ports),
            #[cfg(feature = "later")]
            "flashforge" => flashforge::start(ports),
            #[cfg(feature = "later")]
            "mks" => simple::mks(ports),
            #[cfg(feature = "later")]
            "esp3d" => simple::esp3d(ports),
            _ => Err(io::Error::new(io::ErrorKind::NotFound, "no such stand-in")),
        }
    }

    fn new(name: &'static str, family: Family, bench: Bench, connect: Value) -> Self {
        let mut all = json!({"id": name, "family": family.name(), "address": "127.0.0.1"});
        crate::json::merge(&mut all, connect);
        Self { name, family, bench, connect: all, new_certificate: None }
    }

    pub fn faults(&self, change: impl FnOnce(&mut Faults)) {
        change(&mut lock(&self.bench.faults));
    }

    pub fn machine(&self) -> MutexGuard<'_, Machine> {
        self.bench.machine()
    }

    /// False if this printer has no certificate.
    pub fn change_certificate(&self) -> bool {
        self.new_certificate.as_ref().inspect(|change| change()).is_some()
    }

    /// Pulls the cable: every open connection ends. New ones are welcome.
    pub fn cut(&self) {
        let mut line = lock(&self.bench.line);
        line.stop();
        *line = self.bench.stop.child();
    }

    /// The secrets this printer was given, to look for them in places where they do not belong.
    pub fn secrets(&self) -> Vec<String> {
        ["code", "key", "password"].iter().filter_map(|k| self.connect[k].as_str()).filter(|s| !s.is_empty()).map(str::to_owned).collect()
    }
}

/// Hands out ports, one after the other.
pub struct Ports {
    base: u16,
    next: u16,
}

impl Ports {
    fn next(&mut self) -> u16 {
        if self.base == 0 {
            return 0;
        }
        self.next += 1;
        self.base + self.next - 1
    }
}

/// Reads `size` bytes of a file, or fewer if a fault says so. `None`: hang up without an answer.
fn take_file(from: &mut dyn io::Read, size: u64, bench: &Bench) -> io::Result<Option<Vec<u8>>> {
    let faults = bench.faults();
    let mut out = Vec::new();
    let mut piece = [0; 16 * 1024];
    while (out.len() as u64) < size {
        if faults.cut_file.is_some_and(|cut| out.len() as u64 >= cut) {
            return Ok(None);
        }
        if faults.stall_file.is_some_and(|stall| out.len() as u64 >= stall) {
            let _ = bench.line().wait(Duration::from_secs(600));
            return Ok(None);
        }
        let want = usize::try_from(size - out.len() as u64).unwrap_or(piece.len()).min(piece.len());
        let count = from.read(&mut piece[..want])?;
        if count == 0 {
            break;
        }
        out.extend_from_slice(&piece[..count]);
        if let Some(time) = faults.drip {
            thread::sleep(time);
        }
    }
    Ok(Some(out))
}

/// Messages no printer should send, to see whether anybody minds.
pub const ODD: [&str; 8] =
    ["", "null", "[]", "{\"a\":", "{\"print\":[1,2,3]}", "\"text\"", "{\"\u{0}\":{\"x\":1e400}}", "[[[[[[[[1]]]]]]]]"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_print_from_start_to_end() {
        let mut machine = Machine { print_time: Duration::from_millis(60), prepare_time: Duration::from_millis(10), ..Machine::default() };
        assert!(!machine.pause() && !machine.stop() && !machine.resume());
        assert!(machine.start("a") && !machine.start("b"));
        let mut seen = vec![machine.doing];
        let end = Instant::now() + Duration::from_secs(5);
        while machine.doing != Doing::Finished && Instant::now() < end {
            thread::sleep(Duration::from_millis(2));
            machine.tick();
            if seen.last() != Some(&machine.doing) {
                seen.push(machine.doing);
            }
        }
        assert_eq!(seen, [Doing::Preparing, Doing::Printing, Doing::Finished]);
        assert_eq!((machine.percent, machine.file.as_str(), machine.nozzle.1), (100.0, "a", 0.0));
        assert!(machine.start("b") && machine.stop());
        assert_eq!(machine.doing, Doing::Stopping);
    }
}
