//! What plugins print, kept for the screen: the newest lines of each, however much they write.

use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};
use std::io::Write;
use std::sync::Mutex;

const MOST_LINES: usize = 3000;
const MOST_BYTES: usize = 1 << 20;
const LONGEST: usize = 2000;
/// The log file of one start gets this much and not more.
const MOST_LOG: usize = 1 << 20;

struct Line {
    n: u64,
    plugin: String,
    error: bool,
    text: String,
}

#[derive(Default)]
pub struct Output {
    lines: VecDeque<Line>,
    bytes: usize,
    next: u64,
    /// lines that made room for newer ones, by plugin
    dropped: HashMap<String, u64>,
    /// what came without a line end yet
    open: HashMap<(String, bool), String>,
    log: Option<std::fs::File>,
    logged: usize,
}

fn tidy(s: &str) -> String {
    let mut t: String = s.chars().take(LONGEST).map(|c| if c == '\t' { ' ' } else { c }).filter(|c| !c.is_control()).collect();
    if s.chars().nth(LONGEST).is_some() {
        t.push_str(" …");
    }
    t
}

impl Output {
    fn line(&mut self, plugin: &str, error: bool, text: &str) {
        let text = tidy(text);
        if let Some(f) = self.log.as_mut().filter(|_| self.logged < MOST_LOG) {
            let l = format!("[{plugin}] {text}\n");
            self.logged += l.len();
            let _ = f.write_all(l.as_bytes());
            if self.logged >= MOST_LOG {
                let _ = f.write_all(b"... the rest is not written down\n");
            }
        }
        self.bytes += text.len() + 64;
        self.next += 1;
        self.lines.push_back(Line { n: self.next, plugin: plugin.into(), error, text });
        while self.lines.len() > MOST_LINES || self.bytes > MOST_BYTES {
            let Some(l) = self.lines.pop_front() else { break };
            self.bytes -= l.text.len() + 64;
            *self.dropped.entry(l.plugin).or_default() += 1;
        }
    }

    pub fn add(&mut self, plugin: &str, error: bool, text: &str) {
        let key = (plugin.to_string(), error);
        let mut all = self.open.remove(&key).unwrap_or_default();
        all.push_str(text);
        let mut rest = all.as_str();
        while let Some((l, r)) = rest.split_once('\n') {
            self.line(plugin, error, l.strip_suffix('\r').unwrap_or(l));
            rest = r;
        }
        // a line without an end does not grow for ever
        if rest.len() > 4 * LONGEST {
            self.line(plugin, error, rest);
        } else if !rest.is_empty() {
            let rest = rest.to_string();
            self.open.insert(key, rest);
        }
    }

    /// Everything after line `since`, of one plugin or (empty) of all.
    pub fn since(&self, plugin: &str, since: u64) -> Value {
        let own = |p: &str| plugin.is_empty() || p == plugin;
        let lines: Vec<Value> = self.lines.iter().filter(|l| l.n > since && own(&l.plugin)).map(|l| json!({"n": l.n, "plugin": l.plugin, "error": l.error, "text": l.text})).collect();
        let open: Vec<Value> = self.open.iter().filter(|(k, _)| own(&k.0)).map(|(k, t)| json!({"plugin": k.0, "error": k.1, "text": tidy(t)})).collect();
        json!({"last": self.next, "lines": lines, "open": open, "dropped": self.dropped.iter().filter(|(p, _)| own(p)).map(|(_, n)| n).sum::<u64>()})
    }

    pub fn clear(&mut self, plugin: &str) {
        self.lines.retain(|l| l.plugin != plugin);
        self.bytes = self.lines.iter().map(|l| l.text.len() + 64).sum();
        self.open.retain(|k, _| k.0 != plugin);
        self.dropped.remove(plugin);
    }
}

static THE: Mutex<Option<Output>> = Mutex::new(None);

pub fn with<T>(f: impl FnOnce(&mut Output) -> T) -> T {
    f(THE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default())
}

/// Also write it into this file, up to a limit. The one of the last start stays next to it.
pub fn log_to(path: &std::path::Path) {
    if let Some(d) = path.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::rename(path, path.with_extension("last.log"));
    if let Ok(f) = std::fs::File::create(path) {
        with(|o| { o.log = Some(f); o.logged = 0; });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_and_pieces() {
        let mut o = Output::default();
        o.add("a", false, "one");
        o.add("b", true, "bad\n");
        assert_eq!(o.since("a", 0)["open"][0]["text"], "one");
        o.add("a", false, " two\nthree\r\n\n");
        let v = o.since("a", 0);
        assert_eq!(v["lines"].as_array().unwrap().iter().map(|l| l["text"].as_str().unwrap()).collect::<Vec<_>>(), ["one two", "three", ""]);
        assert_eq!(o.since("", 0)["lines"].as_array().unwrap().len(), 4);
        assert_eq!(o.since("", 3)["lines"].as_array().unwrap().len(), 1);
        o.clear("a");
        assert_eq!(o.since("", 0)["lines"][0]["error"], true);
    }

    #[test]
    fn a_flood_stays_small() {
        let mut o = Output::default();
        let t = std::time::Instant::now();
        for i in 0..200_000 {
            o.add("a", false, &format!("line {i}\n"));
        }
        o.add("a", false, &"x".repeat(5_000_000));
        o.add("a", false, "\u{1b}[31mred\u{0}\n");
        let v = o.since("a", 0);
        assert!(v["lines"].as_array().unwrap().len() <= MOST_LINES && o.bytes <= MOST_BYTES && v["dropped"].as_u64().unwrap() > 190_000);
        assert_eq!(v["lines"].as_array().unwrap().last().unwrap()["text"], "[31mred");
        assert!(t.elapsed().as_secs() < 5);
    }

    #[test]
    fn the_log_has_an_end() {
        let d = crate::files::temp("log");
        let mut o = Output { log: Some(std::fs::File::create(d.join("l")).unwrap()), ..Output::default() };
        for _ in 0..3000 {
            o.add("a", false, &format!("{}\n", "y".repeat(1000)));
        }
        let n = std::fs::metadata(d.join("l")).unwrap().len();
        assert!((1 << 20..(1 << 20) + 4000).contains(&n), "{n}");
        std::fs::remove_dir_all(d).unwrap();
    }
}
