//! Ends the program when a step never returns: the engine runs on the main thread, which cannot watch itself.

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Clone, Default)]
pub struct Watch(Arc<Mutex<Option<(String, Instant)>>>);

impl Watch {
    pub fn start() -> Watch {
        let w = Watch::default();
        let me = w.clone();
        thread::Builder::new().name("watch".into()).spawn(move || me.work()).expect("a thread to watch the time");
        w
    }

    fn work(&self) {
        loop {
            thread::sleep(Duration::from_millis(250));
            let late = match &*self.0.lock().unwrap_or_else(|e| e.into_inner()) {
                Some((what, end)) if Instant::now() > *end => Some(what.clone()),
                _ => None,
            };
            if let Some(what) = late {
                println!("FAILED {what}\n      it hangs: the core did not come back in time");
                for t in threads() {
                    println!("      {t}");
                }
                crate::end(crate::HANGS);
            }
        }
    }

    /// The step gets its limit and some seconds more, to find out by itself that something does not come.
    pub fn begin(&self, what: &str, limit: Duration) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some((what.to_owned(), Instant::now() + limit + Duration::from_secs(5)));
    }

    pub fn end(&self) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

/// What every thread does right now, as the system sees it: "name: R" is computing, "S" waits.
fn threads() -> Vec<String> {
    let read = |p: &std::path::Path| std::fs::read_to_string(p).unwrap_or_default().trim().to_owned();
    let Ok(dir) = std::fs::read_dir("/proc/self/task") else { return Vec::new() };
    dir.flatten()
        .map(|t| {
            let stat = read(&t.path().join("stat"));
            let state = stat.rsplit(") ").next().and_then(|s| s.split(' ').next()).unwrap_or("?").to_owned();
            format!("thread {} {}: {state} {}", t.file_name().to_string_lossy(), read(&t.path().join("comm")), read(&t.path().join("wchan")))
        })
        .collect()
}

/// The most memory the program held so far.
pub fn peak_memory_mb() -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    s.lines().find_map(|l| l.strip_prefix("VmHWM:")).and_then(|l| l.trim().split(' ').next()?.parse::<u64>().ok()).unwrap_or(0) / 1024
}
