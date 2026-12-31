//! A small Spoolman. It counts like the real one (0.27.1, tried side by side, see `tests/spoolman.rs`): what is left never
//! goes below nothing, giving back more than was used is dropped without a word, and a spool that is weighed heavier than new
//! gets a new weight.

use super::http::{self, Reply};
use super::{Bench, lock};
use serde_json::{Value, json};
use std::io;
use std::sync::{Arc, Mutex, MutexGuard};

/// What is in it, and what goes wrong.
#[derive(Debug, Default)]
pub struct Store {
    filaments: Vec<Value>,
    /// With the fields that are kept, not those that are worked out.
    spools: Vec<Value>,
    clock: i64,
    /// So many changes are made, but nobody hears of them.
    pub lose: u32,
    /// So many changes get lost on the way there.
    pub drop: u32,
    /// Switched off.
    pub down: bool,
    /// Everything that was asked: method and path.
    pub asked: Vec<String>,
}

pub type Shelf = Arc<Mutex<Store>>;

fn message(status: u16, words: &str) -> (u16, Value) {
    (status, json!({"message": words}))
}

impl Store {
    fn shown(spool: &Value) -> Value {
        let mut out = spool.clone();
        let (filament, used) = (&spool["filament"], spool["used_weight"].as_f64().unwrap_or(0.0));
        let full = spool["initial_weight"].as_f64().or(filament["weight"].as_f64());
        let area = filament["diameter"].as_f64().unwrap_or(1.75).powi(2) * std::f64::consts::PI / 4.0;
        let length = |grams: f64| grams / filament["density"].as_f64().unwrap_or(1.24) / area * 1000.0;
        out["used_length"] = json!(length(used));
        if let Some(full) = full {
            out["remaining_weight"] = json!((full - used).max(0.0));
            out["remaining_length"] = json!(length((full - used).max(0.0)));
        }
        if let Some(map) = out.as_object_mut() {
            map.retain(|_, v| !v.is_null());
        }
        out
    }

    fn now(&mut self) -> Value {
        self.clock += 1;
        json!(format!("2026-12-31T08:{:02}:{:02}Z", self.clock / 60 % 60, self.clock % 60))
    }

    fn use_weight(&mut self, i: usize, grams: f64) {
        let now = self.now();
        let spool = &mut self.spools[i];
        if spool["first_used"].is_null() {
            spool["first_used"] = now.clone();
        }
        spool["last_used"] = now;
        spool["used_weight"] = json!((spool["used_weight"].as_f64().unwrap_or(0.0) + grams).max(0.0));
    }

    /// `path` starts with `/v1/`.
    pub fn answer(&mut self, method: &str, path: &str, query: &[(String, String)], body: &Value) -> (u16, Value) {
        self.asked.push(format!("{method} {path}"));
        let arg = |name: &str| query.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str());
        let parts: Vec<&str> = path.trim_start_matches("/v1/").split('/').collect();
        let number = |v: &Value| v.as_f64();
        match (method, parts.as_slice()) {
            ("GET", ["info"]) => (200, json!({"version": "0.27.1", "debug_mode": false, "db_type": "sqlite"})),
            ("GET", ["health"]) => (200, json!({"status": "healthy"})),
            ("GET", ["setting", "currency"]) => (200, json!({"value": "\"EUR\"", "is_set": false, "type": "string"})),
            ("POST", ["filament"]) => {
                let mut filament = body.clone();
                filament["id"] = json!(self.filaments.len() + 1);
                self.filaments.push(filament.clone());
                (200, filament)
            }
            ("GET", ["spool"]) => {
                let archived = arg("allow_archived") == Some("true");
                let all = self.spools.iter().filter(|s| archived || s["archived"] != true).map(Self::shown);
                let from = arg("offset").and_then(|o| o.parse().ok()).unwrap_or(0);
                let most = arg("limit").and_then(|l| l.parse().ok()).unwrap_or(usize::MAX);
                (200, all.skip(from).take(most).collect())
            }
            ("POST", ["spool"]) => {
                let Some(filament) = self.filaments.iter().find(|f| f["id"] == body["filament_id"]).cloned() else {
                    return message(404, "No filament with that ID found.");
                };
                // as SQLite does it: one more than the highest number there is
                let id = self.spools.iter().filter_map(|s| s["id"].as_i64()).max().unwrap_or(0) + 1;
                let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_secs());
                let registered = format!("2026-12-31T{:02}:{:02}:{:02}Z", since / 3600 % 24, since / 60 % 60, since % 60);
                let full = number(&body["initial_weight"]).or(number(&filament["weight"]));
                let used = number(&body["used_weight"]).or_else(|| Some((full? - number(&body["remaining_weight"])?).max(0.0)));
                let mut spool = json!({"id": id, "registered": registered, "initial_weight": full, "used_weight": used.unwrap_or(0.0), "archived": body["archived"] == true, "extra": {}});
                for key in ["price", "location", "lot_nr", "comment", "spool_weight"] {
                    spool[key] = body[key].clone();
                }
                if spool["spool_weight"].is_null() {
                    spool["spool_weight"] = filament["spool_weight"].clone();
                }
                spool["filament"] = filament;
                self.spools.push(spool.clone());
                (200, Self::shown(&spool))
            }
            (_, ["spool", id, rest @ ..]) => {
                let Some(i) = self.spools.iter().position(|s| s["id"].to_string() == *id) else {
                    return message(404, &format!("No spool with ID {id} found."));
                };
                match (method, rest) {
                    ("GET", []) => {}
                    ("DELETE", []) => {
                        self.spools.remove(i);
                        return message(200, "Success!");
                    }
                    ("PATCH", []) => {
                        if !body["remaining_weight"].is_null() && !body["used_weight"].is_null() {
                            return message(400, "Only specify either remaining_weight or used_weight.");
                        }
                        for key in ["initial_weight", "used_weight", "archived", "comment", "location", "price"] {
                            if !body[key].is_null() {
                                self.spools[i][key] = body[key].clone();
                            }
                        }
                        if let Some(rest) = number(&body["remaining_weight"]) {
                            let Some(full) = number(&self.spools[i]["initial_weight"]) else {
                                return message(400, "remaining_weight can only be used if initial_weight is set.");
                            };
                            self.spools[i]["used_weight"] = json!((full - rest).max(0.0));
                        }
                    }
                    ("PUT", ["use"]) => match (number(&body["use_weight"]), number(&body["use_length"])) {
                        (Some(_), Some(_)) => return message(400, "Only specify either use_weight or use_length."),
                        (None, None) => return message(400, "Either use_weight or use_length must be specified."),
                        (Some(grams), None) => self.use_weight(i, grams),
                        (None, Some(length)) => {
                            let filament = &self.spools[i]["filament"];
                            let area = number(&filament["diameter"]).unwrap_or(1.75).powi(2) * std::f64::consts::PI / 4.0;
                            let grams = length * area * number(&filament["density"]).unwrap_or(1.24) / 1000.0;
                            self.use_weight(i, grams);
                        }
                    },
                    ("PUT", ["measure"]) => {
                        let spool = &self.spools[i];
                        let (full, empty) =
                            (number(&spool["initial_weight"]).unwrap_or(0.0), number(&spool["spool_weight"]).unwrap_or(0.0));
                        let (used, gross) = (number(&spool["used_weight"]).unwrap_or(0.0), number(&body["weight"]).unwrap_or(0.0));
                        if full <= 0.0 {
                            return message(400, "Initial weight is not set.");
                        }
                        if gross > full + empty {
                            (self.spools[i]["initial_weight"], self.spools[i]["used_weight"]) = (json!(gross - empty), json!(0.0));
                        } else {
                            self.use_weight(i, full + empty - gross - used);
                        }
                    }
                    _ => return (405, json!({"detail": "Method Not Allowed"})),
                }
                (200, Self::shown(&self.spools[i]))
            }
            _ => (404, json!({"detail": "Not Found"})),
        }
    }
}

/// Answers for the shelf, or `None` when nobody hears it.
pub(super) fn ask(shelf: &Shelf, method: &str, path: &str, query: &[(String, String)], body: &Value) -> Option<(u16, Value)> {
    let mut store = lock(shelf);
    let change = method != "GET";
    if store.down {
        return None;
    }
    if change && store.drop > 0 {
        store.drop -= 1;
        return None;
    }
    let answer = store.answer(method, path, query, body);
    if change && store.lose > 0 {
        store.lose -= 1;
        return None;
    }
    Some(answer)
}

/// A running one. It ends when this is dropped.
pub struct Spoolman {
    pub shelf: Shelf,
    pub address: String,
    bench: Bench,
}

impl Spoolman {
    pub fn start(port: u16) -> io::Result<Self> {
        let bench = Bench::new();
        let shelf = Shelf::default();
        let inside = shelf.clone();
        let port = bench.tcp(port, move |mut socket, bench| {
            http::serve(&mut socket, bench, |r| {
                let Some(path) = r.path.strip_prefix("/api").map(str::to_owned) else {
                    return Ok(Some(Reply::new(200, "text/html", "<html>Spoolman</html>")));
                };
                let body = r.value()?;
                Ok(ask(&inside, &r.method, &path, &r.query, &body).map(|(status, value)| Reply::json(status, &value)))
            })
        })?;
        Ok(Self { shelf, address: format!("http://127.0.0.1:{port}"), bench })
    }

    pub fn store(&self) -> MutexGuard<'_, Store> {
        lock(&self.shelf)
    }
}

impl Drop for Spoolman {
    fn drop(&mut self) {
        self.bench.stop.stop();
    }
}
