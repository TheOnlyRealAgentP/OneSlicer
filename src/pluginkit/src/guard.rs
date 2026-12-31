//! Watches over running plugins. A plugin runs inside the app, so one that never comes back, eats all memory or crashes
//! would take the app with it. Here is written down who runs where and since when; who takes long is shown with a stop
//! button, who takes very long is asked about, and whoever was running when the app ended is off at the next start.
//!
//! The app calls `begin` and `end` around every step into a plugin. Stopping means: Python raises an error inside the
//! plugin at its next step (`Hands::interrupt`, in PluginMaker.cpp).

use serde_json::{Value, json};
use std::cell::Cell;
use std::fs::File;
use std::path::Path;
use std::sync::atomic::{AtomicIsize, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, mpsc};
use std::time::{Duration, Instant};

/// Where a plugin runs, and so how long it may take before somebody is asked.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lane {
    /// on the thread that answers the app: everything else waits
    Engine,
    Slicing,
    /// being turned on
    Loading,
    Other,
}

impl Lane {
    pub fn from(n: i32) -> Lane {
        match n { 0 => Lane::Engine, 1 => Lane::Slicing, 2 => Lane::Loading, _ => Lane::Other }
    }
    fn name(self) -> &'static str {
        match self { Lane::Engine => "engine", Lane::Slicing => "slicing", Lane::Loading => "loading", Lane::Other => "other" }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Why {
    /// somebody pressed stop
    Asked,
    /// the slicing was canceled
    Canceled,
    /// it wanted more memory than it may have
    Memory,
}

/// What the app lends: raising an error in a Python thread (may wait long), and telling the screen something.
pub trait Hands: Send + Sync {
    fn interrupt(&self, thread: u64);
    fn tell(&self, event: Value);
}

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// show "is working" with a stop button after this
    pub show: Duration,
    /// ask "still running, stop it?" after this, by lane: engine, slicing, loading, other
    pub ask: [Duration; 4],
    /// a canceled slicing gives a plugin this long to notice
    pub grace: Duration,
    /// no reaction to stop for this long: only a restart helps
    pub stuck: Duration,
    /// between two tries to stop
    pub again: Duration,
    pub tick: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        let s = Duration::from_secs;
        let ms = Duration::from_millis;
        Limits { show: s(2), ask: [s(12), s(45), s(20), s(45)], grace: ms(1200), stuck: s(6), again: ms(300), tick: ms(100) }
    }
}

struct Stop {
    why: Why,
    since: Instant,
    last: Option<Instant>,
    stuck: bool,
}

struct Call {
    id: u64,
    plugin: String,
    what: String,
    lane: Lane,
    thread: u64,
    /// time it really worked, without what is running now
    ran: Duration,
    /// None: something else has the word, or a question is open
    since: Option<Instant>,
    waits: u32,
    ask_at: Duration,
    asked: bool,
    shown: Option<Instant>,
    stop: Option<Stop>,
    cancel_from: Option<Instant>,
    slot: Option<usize>,
}

impl Call {
    fn time(&self, now: Instant) -> Duration {
        self.ran + self.since.map_or(Duration::ZERO, |s| now.saturating_duration_since(s))
    }
    fn rest(&mut self, now: Instant) {
        if let Some(s) = self.since.take() {
            self.ran += now.saturating_duration_since(s);
        }
    }
    fn json(&self, now: Instant) -> Value {
        json!({"id": self.id, "plugin": self.plugin, "what": self.what, "lane": self.lane.name(), "seconds": self.time(now).as_secs(),
               "asking": self.asked, "stopping": self.stop.is_some(), "stuck": self.stop.as_ref().is_some_and(|s| s.stuck)})
    }
}

const SLOTS: usize = 8;
const SLOT: usize = 512;

struct State {
    calls: Vec<Call>,
    limits: Limits,
    marks: Option<File>,
}

struct Shared {
    state: Mutex<State>,
    wake: Condvar,
    hands: Box<dyn Hands>,
    next: AtomicU64,
}

pub struct Guard {
    shared: Arc<Shared>,
}

fn lock(s: &Shared) -> MutexGuard<'_, State> {
    s.state.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(unix)]
fn put(f: &File, at: usize, data: &[u8]) {
    // into the system's memory only: that is fast, and it stays when the app is gone
    let _ = std::os::unix::fs::FileExt::write_all_at(f, data, at as u64);
}
#[cfg(not(unix))]
fn put(_: &File, _: usize, _: &[u8]) {}

fn mark(s: &State, c: &Call, sign: u8) {
    let (Some(f), Some(n)) = (&s.marks, c.slot) else { return };
    if sign == b'1' {
        let mut line = json!({"plugin": c.plugin, "what": c.what, "lane": c.lane.name(), "ms": crate::files::now_ms()}).to_string().into_bytes();
        line.truncate(SLOT - 2);
        let mut b = vec![b' '; SLOT];
        b[1..=line.len()].copy_from_slice(&line);
        b[SLOT - 1] = b'\n';
        b[0] = b'1';
        put(f, n * SLOT, &b);
    } else {
        put(f, n * SLOT, &[sign]);
    }
}

impl Guard {
    pub fn new(hands: Box<dyn Hands>, limits: Limits) -> Guard {
        let shared = Arc::new(Shared { state: Mutex::new(State { calls: Vec::new(), limits, marks: None }), wake: Condvar::new(), hands, next: AtomicU64::new(1) });
        // the one that raises errors in Python can hang there (a plugin that never lets go): so it has its own thread
        let (send, receive) = mpsc::sync_channel::<u64>(1);
        let s = shared.clone();
        std::thread::Builder::new().name("plugin-stop".into()).spawn(move || {
            while let Ok(thread) = receive.recv() {
                s.hands.interrupt(thread);
            }
        }).ok();
        let s = shared.clone();
        std::thread::Builder::new().name("plugin-watch".into()).spawn(move || watch(&s, &send)).ok();
        Guard { shared }
    }

    /// Where to write down who is running, for the next start.
    pub fn keep_marks(&self, file: &Path) -> std::io::Result<()> {
        let f = File::options().create(true).truncate(false).write(true).read(true).open(file)?;
        f.set_len((SLOTS * SLOT) as u64)?;
        put(&f, 0, &vec![b'0'; SLOTS * SLOT]);
        lock(&self.shared).marks = Some(f);
        Ok(())
    }

    pub fn set_limits(&self, l: Limits) {
        lock(&self.shared).limits = l;
    }

    pub fn limits(&self) -> Limits {
        lock(&self.shared).limits
    }

    /// A plugin gets the word on this thread. `thread` is Python's number for it.
    pub fn begin(&self, plugin: &str, what: &str, lane: Lane, thread: u64) -> u64 {
        let id = self.shared.next.fetch_add(1, Ordering::Relaxed);
        let now = Instant::now();
        let mut s = lock(&self.shared);
        // whoever had the word on this thread waits now
        if let Some(c) = s.calls.iter_mut().rev().find(|c| c.thread == thread) {
            c.rest(now);
        }
        let slot = (0..SLOTS).find(|n| !s.calls.iter().any(|c| c.slot == Some(*n)));
        let c = Call { id, plugin: plugin.into(), what: what.into(), lane, thread, ran: Duration::ZERO, since: Some(now), waits: 0, ask_at: s.limits.ask[lane as usize], asked: false, shown: None, stop: None, cancel_from: None, slot };
        mark(&s, &c, b'1');
        s.calls.push(c);
        let first = s.calls.len() == 1;
        drop(s);
        if first {
            self.shared.wake.notify_all();
        }
        DEPTH.with(|d| d.set(d.get() + 1));
        id
    }

    /// The plugin gave the word back. Tells whether it was being stopped, and why.
    pub fn end(&self, id: u64) -> Option<Why> {
        DEPTH.with(|d| d.set(d.get().saturating_sub(1)));
        let now = Instant::now();
        let mut s = lock(&self.shared);
        let i = s.calls.iter().position(|c| c.id == id)?;
        let c = s.calls.remove(i);
        mark(&s, &c, b'0');
        let why = c.stop.as_ref().map(|x| x.why);
        if let Some(outer) = s.calls.iter_mut().rev().find(|o| o.thread == c.thread) {
            if outer.waits == 0 {
                outer.since = Some(now);
            }
            // stopping means the whole plugin, not only the step it is in
            if let (Some(w), None) = (why, &outer.stop) && outer.plugin == c.plugin {
                outer.stop = Some(Stop { why: w, since: now, last: None, stuck: false });
            }
        }
        let seen = c.shown.is_some() || c.asked || c.stop.is_some();
        drop(s);
        if seen {
            self.shared.hands.tell(json!({"kind": "idle", "id": id, "plugin": c.plugin}));
        }
        why
    }

    /// The plugin asked the person something, or its window is open: that time does not count, and closing the app then
    /// is nobody's fault.
    pub fn pause(&self, thread: u64) {
        let now = Instant::now();
        let mut s = lock(&self.shared);
        if let Some(i) = s.calls.iter().rposition(|c| c.thread == thread) {
            let c = &mut s.calls[i];
            c.waits += 1;
            c.rest(now);
            let hide = c.shown.take().is_some() || c.asked;
            c.asked = false;
            let (id, plugin) = (c.id, c.plugin.clone());
            mark(&s, &s.calls[i], b'2');
            drop(s);
            if hide {
                self.shared.hands.tell(json!({"kind": "idle", "id": id, "plugin": plugin}));
            }
        }
    }

    pub fn resume(&self, thread: u64) {
        let mut s = lock(&self.shared);
        if let Some(i) = s.calls.iter().rposition(|c| c.thread == thread && c.waits > 0) {
            let c = &mut s.calls[i];
            c.waits -= 1;
            if c.waits == 0 {
                c.since = Some(Instant::now());
                mark(&s, &s.calls[i], b'1');
            }
        }
    }

    /// Does the plugin that has the word on this thread have to stop? Asked right before the error is raised there.
    pub fn must_stop(&self, thread: u64) -> bool {
        lock(&self.shared).calls.iter().rev().find(|c| c.thread == thread).is_some_and(|c| c.stop.is_some())
    }

    /// "Keep waiting": asks again after the same time once more, at least half a minute.
    pub fn keep(&self, id: u64) {
        let now = Instant::now();
        let mut s = lock(&self.shared);
        if let Some(c) = s.calls.iter_mut().find(|c| c.id == id) {
            c.asked = false;
            let least = c.ask_at;
            c.ask_at = c.time(now) + c.time(now).max(least).max(Duration::from_secs(30).min(least * 3));
        }
    }

    pub fn stop(&self, id: u64, why: Why) -> bool {
        let mut s = lock(&self.shared);
        let Some(c) = s.calls.iter_mut().find(|c| c.id == id) else { return false };
        c.asked = false;
        if c.stop.is_none() {
            c.stop = Some(Stop { why, since: Instant::now(), last: None, stuck: false });
        }
        drop(s);
        self.shared.wake.notify_all();
        true
    }

    /// Stops everything this plugin does (before it is removed).
    pub fn stop_plugin(&self, plugin: &str) -> usize {
        let ids: Vec<u64> = lock(&self.shared).calls.iter().filter(|c| c.plugin == plugin).map(|c| c.id).collect();
        ids.iter().filter(|i| self.stop(**i, Why::Asked)).count()
    }

    /// The slicing was canceled: a plugin in it gets a moment to notice, then it is stopped.
    pub fn cancel_slicing(&self) {
        let now = Instant::now();
        lock(&self.shared).calls.iter_mut().filter(|c| c.lane == Lane::Slicing && c.cancel_from.is_none()).for_each(|c| c.cancel_from = Some(now));
        self.shared.wake.notify_all();
    }

    /// Everything that runs right now, for the screen.
    pub fn running(&self) -> Value {
        let now = Instant::now();
        Value::Array(lock(&self.shared).calls.iter().map(|c| c.json(now)).collect())
    }
}

fn watch(s: &Shared, stopper: &mpsc::SyncSender<u64>) {
    let mut told = Instant::now();
    loop {
        let mut st = lock(s);
        while st.calls.is_empty() {
            st = s.wake.wait(st).unwrap_or_else(|e| e.into_inner());
        }
        let l = st.limits;
        let now = Instant::now();
        let mut say: Vec<Value> = Vec::new();
        let second = now.saturating_duration_since(told) >= Duration::from_secs(1);
        for i in 0..st.calls.len() {
            let c = &mut st.calls[i];
            if c.stop.is_none() && c.cancel_from.is_some_and(|f| now.saturating_duration_since(f) >= l.grace) {
                c.stop = Some(Stop { why: Why::Canceled, since: now, last: None, stuck: false });
            }
            if let Some(x) = &mut c.stop {
                // only the one that has the word can be reached
                if c.since.is_some() && x.last.is_none_or(|t| now.saturating_duration_since(t) >= l.again) && stopper.try_send(c.thread).is_ok() {
                    x.last = Some(now);
                }
                if !x.stuck && c.since.is_some() && now.saturating_duration_since(x.since) >= l.stuck {
                    x.stuck = true;
                    let mut j = c.json(now);
                    j["kind"] = "stuck".into();
                    say.push(j);
                }
                continue;
            }
            if c.since.is_none() {
                continue;
            }
            let t = c.time(now);
            if !c.asked && t >= c.ask_at {
                c.asked = true;
                let mut j = c.json(now);
                j["kind"] = "ask".into();
                say.push(j);
            }
            if t >= l.show && (c.shown.is_none() || second) {
                c.shown.get_or_insert(now);
                let mut j = c.json(now);
                j["kind"] = "busy".into();
                say.push(j);
            }
        }
        if second {
            told = now;
        }
        drop(st);
        say.into_iter().for_each(|e| s.hands.tell(e));
        std::thread::sleep(l.tick);
    }
}

// ---- memory

thread_local! {
    /// how deep this thread is inside plugins
    static DEPTH: Cell<u32> = const { Cell::new(0) };
}

/// Bytes Python has right now (below zero when it gives back what it got before the counting began), and how many it
/// may have.
static USED: AtomicIsize = AtomicIsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(usize::MAX);
static REFUSED: AtomicU64 = AtomicU64::new(0);
/// what must stay free on the device
static SPARE: AtomicUsize = AtomicUsize::new(0);

pub fn in_plugin() -> bool {
    DEPTH.try_with(|d| d.get() > 0).unwrap_or(false)
}

pub fn set_memory(most: usize, spare: usize) {
    MOST.store(most, Ordering::Relaxed);
    SPARE.store(spare, Ordering::Relaxed);
}

pub fn memory() -> Value {
    json!({"used": used(), "most": MOST.load(Ordering::Relaxed), "refused": REFUSED.load(Ordering::Relaxed)})
}

fn used() -> usize {
    USED.load(Ordering::Relaxed).max(0) as usize
}

/// How often memory was refused so far (to tell whether a MemoryError was ours).
pub fn refused() -> u64 {
    REFUSED.load(Ordering::Relaxed)
}

#[cfg(target_os = "linux")]
fn free_on_device() -> usize {
    meminfo("MemAvailable:")
}
#[cfg(target_os = "android")]
fn free_on_device() -> usize {
    meminfo("MemAvailable:")
}
#[cfg(not(any(target_os = "linux", target_os = "android")))]
fn free_on_device() -> usize {
    usize::MAX
}

#[cfg(any(target_os = "linux", target_os = "android"))]
pub fn meminfo(what: &str) -> usize {
    std::fs::read_to_string("/proc/meminfo").ok()
        .and_then(|t| t.lines().find_map(|l| l.strip_prefix(what)).and_then(|l| l.trim().trim_end_matches("kB").trim().parse::<usize>().ok()))
        .map_or(usize::MAX, |k| k.saturating_mul(1024))
}

/// Sets the limits that fit this device: a quarter of its memory, at least 256 MB and at most 1.5 GB.
pub fn fit_memory() {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        let all = meminfo("MemTotal:");
        if all != usize::MAX {
            set_memory((all / 4).clamp(256 << 20, 1536 << 20), (all / 12).clamp(128 << 20, 512 << 20));
        }
    }
}

const BIG: usize = 4 << 20;

/// May Python have `more` bytes? Refused only inside plugins (and huge pieces everywhere): Python itself does not
/// survive a no in its own housekeeping.
fn allow(more: usize) -> bool {
    let over = used().saturating_add(more) > MOST.load(Ordering::Relaxed) || (more >= BIG && free_on_device() < SPARE.load(Ordering::Relaxed).saturating_add(more));
    if over && (in_plugin() || more >= BIG) {
        REFUSED.fetch_add(1, Ordering::Relaxed);
        return false;
    }
    true
}

/// Python's way to memory: the system's own functions, counted. Handed to PyMem_SetAllocator in PluginMaker.cpp.
#[cfg(all(unix, not(target_family = "wasm")))]
pub mod heap {
    use super::{USED, allow};
    use std::ffi::c_void;
    use std::sync::atomic::Ordering;

    #[cfg(any(target_os = "linux", target_os = "android"))]
    unsafe fn size_of(p: *mut c_void) -> usize {
        // SAFETY: only called with pointers that came from malloc below
        unsafe { libc::malloc_usable_size(p) }
    }
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    unsafe fn size_of(_: *mut c_void) -> usize {
        0
    }

    pub extern "C" fn malloc(_: *mut c_void, n: usize) -> *mut c_void {
        if !allow(n) {
            return std::ptr::null_mut();
        }
        // SAFETY: plain malloc; Python wants a real pointer for 0 bytes
        let p = unsafe { libc::malloc(n.max(1)) };
        if !p.is_null() {
            USED.fetch_add(unsafe { size_of(p) } as isize, Ordering::Relaxed);
        }
        p
    }

    pub extern "C" fn calloc(_: *mut c_void, n: usize, size: usize) -> *mut c_void {
        let Some(all) = n.checked_mul(size) else { return std::ptr::null_mut() };
        if !allow(all) {
            return std::ptr::null_mut();
        }
        // SAFETY: as above
        let p = unsafe { libc::calloc(n.max(1), size.max(1)) };
        if !p.is_null() {
            USED.fetch_add(unsafe { size_of(p) } as isize, Ordering::Relaxed);
        }
        p
    }

    pub extern "C" fn realloc(_: *mut c_void, p: *mut c_void, n: usize) -> *mut c_void {
        // SAFETY: p is null or came from here
        let old = if p.is_null() { 0 } else { unsafe { size_of(p) } };
        if n > old && !allow(n - old) {
            return std::ptr::null_mut();
        }
        let q = unsafe { libc::realloc(p, n.max(1)) };
        if !q.is_null() {
            let new = unsafe { size_of(q) };
            USED.fetch_add(new as isize, Ordering::Relaxed);
            USED.fetch_sub(old as isize, Ordering::Relaxed);
        }
        q
    }

    pub extern "C" fn free(_: *mut c_void, p: *mut c_void) {
        if !p.is_null() {
            // SAFETY: p came from here
            unsafe {
                USED.fetch_sub(size_of(p) as isize, Ordering::Relaxed);
                libc::free(p);
            }
        }
    }

    /// The large blocks Python cuts its small objects from.
    pub extern "C" fn block(_: *mut c_void, n: usize) -> *mut c_void {
        if !allow(n) {
            return std::ptr::null_mut();
        }
        // SAFETY: new private memory, given back by `unblock`
        let p = unsafe { libc::mmap(std::ptr::null_mut(), n, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS, -1, 0) };
        if p == libc::MAP_FAILED {
            return std::ptr::null_mut();
        }
        USED.fetch_add(n as isize, Ordering::Relaxed);
        p
    }

    pub extern "C" fn unblock(_: *mut c_void, p: *mut c_void, n: usize) {
        if !p.is_null() {
            // SAFETY: p and n came from `block`
            unsafe { libc::munmap(p, n) };
            USED.fetch_sub(n as isize, Ordering::Relaxed);
        }
    }
}

// ---- the next start

/// A plugin that had the word when the app ended.
#[derive(Debug, PartialEq)]
pub struct Left {
    pub plugin: String,
    pub what: String,
    pub lane: String,
    pub ms: u64,
}

/// Reads who was running when the app ended the last time, and wipes the page. Whoever only waited for an answer is fine.
pub fn left_over(file: &Path) -> Vec<Left> {
    let Ok(b) = std::fs::read(file) else { return Vec::new() };
    let _ = std::fs::remove_file(file);
    let mut out: Vec<Left> = Vec::new();
    for s in b.chunks(SLOT).take(SLOTS).filter(|s| s.first() == Some(&b'1')) {
        let end = s.iter().position(|c| *c == b'\n').unwrap_or(s.len());
        let Ok(v) = serde_json::from_slice::<Value>(&s[1..end]) else { continue };
        let plugin = v["plugin"].as_str().unwrap_or("").to_string();
        if !plugin.is_empty() && !out.iter().any(|o| o.plugin == plugin) {
            out.push(Left { plugin, what: v["what"].as_str().unwrap_or("").into(), lane: v["lane"].as_str().unwrap_or("").into(), ms: v["ms"].as_u64().unwrap_or(0) });
        }
    }
    out
}

// ---- the one of the app

static THE: OnceLock<Guard> = OnceLock::new();

pub fn start(hands: Box<dyn Hands>) -> &'static Guard {
    THE.get_or_init(|| Guard::new(hands, Limits::default()))
}

pub fn the() -> Option<&'static Guard> {
    THE.get()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    #[derive(Default)]
    struct Test {
        events: Mutex<Vec<Value>>,
        stops: Mutex<Vec<u64>>,
        hang: AtomicBool,
    }
    struct Hand(Arc<Test>);
    impl Hands for Hand {
        fn interrupt(&self, t: u64) {
            self.0.stops.lock().unwrap().push(t);
            while self.0.hang.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        fn tell(&self, e: Value) {
            self.0.events.lock().unwrap().push(e);
        }
    }

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn guard() -> (Guard, Arc<Test>) {
        let t = Arc::new(Test::default());
        (Guard::new(Box::new(Hand(t.clone())), Limits { show: ms(60), ask: [ms(150), ms(300), ms(300), ms(300)], grace: ms(60), stuck: ms(200), again: ms(30), tick: ms(5) }), t)
    }

    fn kinds(t: &Test) -> Vec<String> {
        t.events.lock().unwrap().iter().map(|e| e["kind"].as_str().unwrap().to_string()).collect()
    }

    fn until(f: impl Fn() -> bool) {
        for _ in 0..2000 {
            if f() {
                return;
            }
            std::thread::sleep(ms(2));
        }
        panic!("did not happen");
    }

    #[test]
    fn a_quick_one_is_not_mentioned() {
        let (g, t) = guard();
        for _ in 0..500 {
            let id = g.begin("a", "x", Lane::Engine, 1);
            assert_eq!(g.end(id), None);
        }
        std::thread::sleep(ms(100));
        assert!(kinds(&t).is_empty() && g.running().as_array().unwrap().is_empty());
    }

    #[test]
    fn a_slow_one_is_shown_asked_about_and_stopped() {
        let (g, t) = guard();
        let id = g.begin("slow", "runs", Lane::Engine, 7);
        until(|| kinds(&t).contains(&"ask".into()));
        assert_eq!(kinds(&t)[0], "busy");
        g.keep(id);
        assert!(g.running()[0]["asking"] == false);
        until(|| kinds(&t).iter().filter(|k| *k == "ask").count() == 2);
        assert!(!g.must_stop(7));
        assert!(g.stop(id, Why::Asked) && g.must_stop(7) && !g.must_stop(8));
        until(|| t.stops.lock().unwrap().len() >= 3); // not only once: a plugin can swallow the error
        assert_eq!(g.end(id), Some(Why::Asked));
        until(|| kinds(&t).last().is_some_and(|k| k == "idle"));
        assert!(!g.stop(id, Why::Asked) && !g.must_stop(7));
        let n = t.stops.lock().unwrap().len();
        std::thread::sleep(ms(80));
        assert!(t.stops.lock().unwrap().len() <= n + 1, "still stopping after the end");
    }

    #[test]
    fn one_that_does_not_react_is_reported() {
        let (g, t) = guard();
        t.hang.store(true, Ordering::Relaxed); // the interpreter never gets a turn
        let id = g.begin("hard", "runs", Lane::Slicing, 7);
        g.stop(id, Why::Asked);
        until(|| kinds(&t).contains(&"stuck".into()));
        assert_eq!(g.running()[0]["stuck"], true);
        assert_eq!(kinds(&t).iter().filter(|k| *k == "stuck").count(), 1);
        t.hang.store(false, Ordering::Relaxed);
        g.end(id);
    }

    #[test]
    fn waiting_for_a_person_does_not_count() {
        let (g, t) = guard();
        let id = g.begin("ask", "runs", Lane::Engine, 7);
        g.pause(7);
        std::thread::sleep(ms(250));
        assert!(kinds(&t).is_empty(), "{:?}", kinds(&t));
        // its page answers meanwhile, on the same thread
        let inner = g.begin("ask", "page", Lane::Engine, 7);
        g.end(inner);
        std::thread::sleep(ms(200));
        assert!(kinds(&t).is_empty(), "{:?}", kinds(&t));
        g.resume(7);
        until(|| kinds(&t).contains(&"ask".into()));
        g.end(id);
        g.pause(7);
        g.resume(7); // nobody there: nothing happens
    }

    #[test]
    fn stopping_reaches_the_whole_plugin() {
        let (g, _) = guard();
        let outer = g.begin("a", "runs", Lane::Engine, 7);
        let other = g.begin("b", "event", Lane::Engine, 7);
        let inner = g.begin("b", "page", Lane::Engine, 7);
        g.stop(inner, Why::Asked);
        g.end(inner);
        assert!(g.must_stop(7), "the outer step of b goes on");
        g.end(other);
        assert!(!g.must_stop(7), "a has nothing to do with it");
        g.end(outer);
        let x = g.begin("a", "1", Lane::Other, 1);
        let y = g.begin("a", "2", Lane::Other, 2);
        assert_eq!(g.stop_plugin("a"), 2);
        assert!(g.must_stop(1) && g.must_stop(2));
        g.end(x);
        g.end(y);
    }

    #[test]
    fn a_canceled_slicing_gives_a_moment() {
        let (g, t) = guard();
        let s = g.begin("a", "slices", Lane::Slicing, 7);
        let e = g.begin("b", "runs", Lane::Engine, 8);
        g.cancel_slicing();
        assert!(!g.must_stop(7));
        until(|| g.must_stop(7));
        assert!(!g.must_stop(8));
        until(|| !t.stops.lock().unwrap().is_empty());
        assert_eq!((g.end(s), g.end(e)), (Some(Why::Canceled), None));
    }

    #[test]
    fn remembers_who_was_running() {
        let d = crate::files::temp("marks");
        let f = d.join("running");
        assert!(left_over(&f).is_empty());
        let (g, _) = guard();
        g.keep_marks(&f).unwrap();
        let a = g.begin("done", "x", Lane::Engine, 1);
        g.end(a);
        g.begin("bad \u{e4}\"\n", "slices", Lane::Slicing, 2);
        g.begin("waiting", "runs", Lane::Engine, 3);
        g.pause(3);
        g.begin("bad \u{e4}\"\n", "again", Lane::Slicing, 4);
        // more than there is room for
        for i in 0..20 {
            g.begin("many", "x", Lane::Other, 100 + i);
        }
        let l = left_over(&f);
        assert_eq!(l.iter().map(|l| l.plugin.as_str()).collect::<Vec<_>>(), ["bad \u{e4}\"\n", "many"]);
        assert_eq!((l[0].what.as_str(), l[0].lane.as_str()), ("slices", "slicing"));
        assert!(l[0].ms > 0 && left_over(&f).is_empty() && !f.exists());
        // nonsense in the file
        std::fs::write(&f, vec![b'1'; 5000]).unwrap();
        assert!(left_over(&f).is_empty());
        std::fs::write(&f, b"1").unwrap();
        assert!(left_over(&f).is_empty());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn memory_has_an_end_only_for_plugins() {
        use heap::*;
        let n = std::ptr::null_mut();
        let before = USED.load(Ordering::Relaxed);
        let p = malloc(n, 1000);
        let p = realloc(n, p, 100_000);
        assert!(!p.is_null() && USED.load(Ordering::Relaxed) >= before + 100_000);
        free(n, p);
        let b = block(n, 1 << 20);
        unblock(n, b, 1 << 20);
        let z = calloc(n, 0, 0);
        assert!(!z.is_null());
        free(n, z);
        free(n, n);
        assert_eq!(USED.load(Ordering::Relaxed), before);
        assert!(calloc(n, usize::MAX, 2).is_null());
        set_memory(before as usize + (10 << 20), 0);
        // small pieces outside of plugins are always given, huge ones not
        let mut keep: Vec<_> = (0..4000).map(|_| malloc(n, 4000)).collect();
        assert!(keep.iter().all(|p| !p.is_null()));
        assert!(malloc(n, 5 << 20).is_null());
        let (g, _) = guard();
        let id = g.begin("fat", "x", Lane::Engine, 1);
        assert!(in_plugin() && malloc(n, 10).is_null() && refused() > 0);
        g.end(id);
        keep.push(malloc(n, 10));
        assert!(!keep.last().unwrap().is_null());
        keep.into_iter().for_each(|p| free(n, p));
        set_memory(usize::MAX, usize::MAX - (1 << 30));
        assert!(malloc(n, 1 << 29).is_null(), "the device itself is running out");
        set_memory(usize::MAX, 0);
        assert_eq!(USED.load(Ordering::Relaxed), before);
        fit_memory();
        assert!(MOST.load(Ordering::Relaxed) <= 1536 << 20);
        set_memory(usize::MAX, 0);
    }
}
