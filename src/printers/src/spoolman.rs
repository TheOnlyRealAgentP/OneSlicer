//! What is asked of a Spoolman server, and what its answers mean for the spools of a person. It knows nothing about networks:
//! the page asks through the print station or through Moonraker, so this file is also a part of `station` and needs nothing but
//! `serde_json`.
//!
//! Used filament is always told as a difference (`use`), never as a new rest, because other programs report to the same spools.
//! **Nothing is told twice:** every change is written down before it goes out ([`Open`]), with the number it changes as it was
//! before. If the answer gets lost, the spool is read again first, and only then it is clear whether the change arrived.

use serde_json::{Value, json};

/// Spools in one piece of the list.
const PAGE: usize = 200;
/// More than anybody has; a list that never ends is no list.
pub const MOST: usize = 10_000;
/// Grams nobody can weigh.
const NONE: f64 = 0.005;

/// One question. The path starts with `/v1/`, what stands before it depends on the way.
#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub method: &'static str,
    pub path: String,
    pub query: Option<String>,
    pub body: Option<Value>,
}

impl Ask {
    fn get(path: impl Into<String>) -> Self {
        Self { method: "GET", path: path.into(), query: None, body: None }
    }
}

/// What a spool was used and Spoolman does not know yet; less than nothing was given back.
#[derive(Clone, Debug, PartialEq)]
pub struct Owed {
    /// The person's own name for the spool, and its number in Spoolman.
    pub spool: String,
    pub number: i64,
    pub grams: f64,
    /// A person weighed the spool or typed what is left since the last report. Then there really is as much as they say.
    pub set: Option<bool>,
    /// When it was written into Spoolman, as its list said. A deleted spool leaves its number to the next new one, so the
    /// number alone could mean another spool.
    pub registered: Option<String>,
}

impl Owed {
    pub fn read(v: &Value) -> Option<Self> {
        let grams = v["grams"].as_f64().filter(|g| g.is_finite() && g.abs() < 1e6)?;
        let spool = v["spool"].as_str().filter(|s| !s.is_empty() && s.len() <= 200)?;
        Some(Self {
            spool: spool.to_owned(),
            number: v["spoolman"].as_i64().filter(|n| *n >= 0)?,
            grams,
            set: v["set"].as_bool(),
            registered: v["registered"].as_str().map(str::to_owned),
        })
    }

    pub fn list(v: &Value) -> Vec<Self> {
        v.as_array().into_iter().flatten().filter_map(Self::read).take(MOST).collect()
    }
}

/// A change that went out. It is kept until the one who asked for it has heard that it arrived.
#[derive(Clone, Debug, PartialEq)]
pub struct Open {
    pub spool: String,
    pub number: i64,
    /// `used_weight` or `initial_weight`
    pub field: String,
    pub before: f64,
    pub after: f64,
    /// What is no longer owed once this has arrived.
    pub grams: f64,
    pub registered: Option<String>,
    /// It arrived for certain.
    pub sure: bool,
}

impl Open {
    pub fn json(&self) -> Value {
        json!({"spool": self.spool, "spoolman": self.number, "field": self.field, "before": self.before, "after": self.after, "grams": self.grams, "registered": self.registered, "sure": self.sure})
    }

    pub fn read(v: &Value) -> Option<Self> {
        let number = |key: &str| v[key].as_f64().filter(|n| n.is_finite());
        Some(Self {
            spool: v["spool"].as_str()?.to_owned(),
            number: v["spoolman"].as_i64()?,
            field: v["field"].as_str().filter(|f| ["used_weight", "initial_weight"].contains(f))?.to_owned(),
            before: number("before")?,
            after: number("after")?,
            grams: number("grams")?,
            registered: v["registered"].as_str().map(str::to_owned),
            sure: v["sure"] == true,
        })
    }

    /// Did it arrive? `spool` is what Spoolman says now. Somebody else may have used the spool meanwhile, so the nearer one counts.
    fn arrived(&self, spool: &Value) -> bool {
        let now = if self.field == "initial_weight" { full(spool) } else { spool["used_weight"].as_f64() };
        now.is_some_and(|now| (now - self.after).abs() < (now - self.before).abs())
    }
}

/// What the one who asked should hear.
#[derive(Clone, Debug, PartialEq)]
pub enum Say {
    /// Spoolman knows these grams now.
    Told { spool: String, grams: f64 },
    /// There is no such spool in Spoolman any more, so nothing is owed to it.
    Gone { spool: String, grams: f64 },
    /// Spoolman did not take it; the grams are still owed. Its own words.
    Refused { spool: String, words: String },
}

/// Why nothing more is asked.
#[derive(Clone, Debug, PartialEq)]
pub enum Why {
    /// Something else answers at this address.
    Other,
    /// Spoolman or something before it wants to know who we are.
    Locked,
    /// Moonraker is there, but Spoolman is not, or it has trouble of its own.
    Away(String),
}

impl Why {
    /// Kind, text and hint, as errors have them.
    pub fn words(&self) -> (&'static str, &'static str, &'static str) {
        match self {
            Why::Other => (
                "wrong_printer",
                "Something else than Spoolman answers at this address.",
                "Open Spoolman in a browser and copy its address from there, for example http://192.168.1.10:7912.",
            ),
            Why::Locked => (
                "secret",
                "This Spoolman is behind a password.",
                "That is not possible here. Use the address it has inside your own network.",
            ),
            Why::Away(_) => ("unreachable", "Spoolman does not answer right now.", "Look whether it is running, then try again."),
        }
    }
}

/// Another spool that got the number of a deleted one. Compared to the second: older versions write the rest differently.
fn other(known: Option<&str>, spool: &Value) -> bool {
    let time = |t: &str| t.get(..19).map(str::to_owned);
    let (known, now) = (known.and_then(time), spool["registered"].as_str().and_then(time));
    known.is_some() && now.is_some() && known != now
}

fn full(spool: &Value) -> Option<f64> {
    spool["initial_weight"].as_f64().or_else(|| spool["filament"]["weight"].as_f64()).filter(|w| *w > 0.0)
}

fn round(grams: f64) -> f64 {
    (grams * 100.0).round() / 100.0
}

enum At {
    Hello,
    /// Looks what became of a change whose answer was lost.
    Doubt(usize),
    /// Reads the spool before it is changed.
    Look(usize),
    Change(usize),
    List,
    Currency,
    End,
}

/// One round: first what is in doubt, then what is owed, then the list. The list comes last, so that everything is in it.
pub struct Round {
    at: At,
    owed: Vec<Owed>,
    open: Vec<Open>,
    /// Arrived in this round, and those that arrived before without anybody hearing of it.
    sure: Vec<Open>,
    before: Vec<Open>,
    changed: bool,
    pub version: String,
    /// As Spoolman sends them but [`trim`]med, archived ones too.
    pub spools: Vec<Value>,
    pub currency: String,
}

impl Round {
    pub fn new(owed: Vec<Owed>, open: Vec<Open>) -> Self {
        let (before, open) = open.into_iter().partition(|o| o.sure);
        Self {
            at: At::Hello,
            owed,
            open,
            sure: Vec::new(),
            before,
            changed: false,
            version: String::new(),
            spools: Vec::new(),
            currency: String::new(),
        }
    }

    /// Has to be kept before the next question goes out, whenever [`changed`](Self::changed) says so.
    pub fn open(&self) -> &[Open] {
        &self.open
    }

    /// Those that have arrived since the last time. They are kept until they are [`heard`].
    pub fn sure(&mut self) -> Vec<Open> {
        std::mem::take(&mut self.sure)
    }

    pub fn changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    /// The next question, or nothing more to ask.
    pub fn next(&self) -> Option<Ask> {
        Some(match &self.at {
            At::Hello => Ask::get("/v1/info"),
            At::Doubt(i) => Ask::get(format!("/v1/spool/{}", self.open[*i].number)),
            At::Look(i) => Ask::get(format!("/v1/spool/{}", self.owed[*i].number)),
            At::Change(i) => {
                let open = &self.open[*i];
                let path = format!("/v1/spool/{}", open.number);
                if open.field == "initial_weight" {
                    Ask { method: "PATCH", path, query: None, body: Some(json!({"initial_weight": open.after})) }
                } else {
                    let body = Some(json!({"use_weight": round(open.after - open.before)}));
                    Ask { method: "PUT", path: path + "/use", query: None, body }
                }
            }
            At::List => Ask {
                query: Some(format!("allow_archived=true&sort=id:asc&limit={PAGE}&offset={}", self.spools.len())),
                ..Ask::get("/v1/spool")
            },
            At::Currency => Ask::get("/v1/setting/currency"),
            At::End => return None,
        })
    }

    /// The answer to the question [`next`](Self::next) asked. After an error nothing more is asked; what is open stays open.
    pub fn answer(&mut self, status: u16, body: &Value) -> Result<Vec<Say>, Why> {
        let fine = (200..300).contains(&status);
        let words = || {
            let words = body["message"].as_str().or_else(|| body["detail"].as_str()).unwrap_or_default();
            words.chars().filter(|c| !c.is_control()).take(200).collect::<String>()
        };
        match status {
            401 | 403 => return Err(Why::Locked),
            408 | 429 | 500.. => return Err(Why::Away(format!("HTTP {status}: {}", words()))),
            _ => {}
        }
        let mut say = Vec::new();
        match self.at {
            At::Hello => {
                self.version = body["version"].as_str().filter(|_| fine).ok_or(Why::Other)?.chars().take(40).collect();
                // those that arrived, but nobody heard of it
                for open in std::mem::take(&mut self.before) {
                    self.settle(&open.spool, open.grams);
                    say.push(Say::Told { spool: open.spool, grams: open.grams });
                }
                self.doubt(0);
            }
            At::Doubt(i) => {
                let open = self.open[i].clone();
                if status == 404 || fine && other(open.registered.as_deref(), body) {
                    self.gone(&open.spool, &mut say);
                    self.doubt(i);
                } else if !fine {
                    return Err(Why::Away(format!("HTTP {status}: {}", words())));
                } else {
                    // one that did not arrive is still owed, so it comes again with the rest
                    self.open.remove(i);
                    if open.arrived(body) {
                        self.arrived(open, &mut say);
                    }
                    self.doubt(i);
                }
                self.changed = true;
            }
            At::Look(i) => {
                let owed = self.owed[i].clone();
                if status == 404 || fine && other(owed.registered.as_deref(), body) {
                    self.gone(&owed.spool, &mut say);
                    self.look(i);
                } else if !fine {
                    say.push(Say::Refused { spool: owed.spool, words: words() });
                    self.look(i + 1);
                } else {
                    let next = plan(&owed, body);
                    // what cannot be written down there is not owed any more, or it would be for ever
                    if next.is_none() || next.as_ref().is_some_and(|n| n.after == n.before) {
                        self.settle(&owed.spool, owed.grams);
                        say.push(Say::Told { spool: owed.spool, grams: owed.grams });
                        self.look(i);
                    } else if let Some(next) = next {
                        self.open.push(next);
                        self.changed = true;
                        self.at = At::Change(self.open.len() - 1);
                    }
                }
            }
            At::Change(i) => {
                let open = self.open[i].clone();
                self.changed = true;
                let which = self.owed.iter().position(|o| o.spool == open.spool).unwrap_or(self.owed.len());
                self.open.remove(i);
                if fine {
                    self.arrived(open, &mut say);
                    // the same spool again: a part may be left for a second step
                    self.look(which);
                } else if status == 404 {
                    self.gone(&open.spool, &mut say);
                    self.look(which);
                } else {
                    say.push(Say::Refused { spool: open.spool, words: words() });
                    self.look(which + 1);
                }
            }
            At::List => {
                let list = body.as_array().filter(|_| fine).ok_or(Why::Other)?;
                let known: std::collections::HashSet<i64> = self.spools.iter().filter_map(|s| s["id"].as_i64()).collect();
                let fresh: Vec<Value> = list.iter().filter(|s| s["id"].as_i64().is_some_and(|id| !known.contains(&id))).cloned().collect();
                // older ones send everything at once and do not know pages
                let more = list.len() == PAGE && !fresh.is_empty() && self.spools.len() + fresh.len() < MOST;
                self.spools.extend(fresh.iter().map(trim));
                self.spools.truncate(MOST);
                if !more {
                    self.at = At::Currency;
                }
            }
            At::Currency => {
                // a text inside a text: "\"EUR\""
                let kept = body["value"].as_str().filter(|_| fine).and_then(|v| serde_json::from_str::<Value>(v).ok());
                let code = kept.as_ref().and_then(Value::as_str).unwrap_or_default().trim();
                self.currency = code.chars().filter(|c| !c.is_control()).take(12).collect();
                self.at = At::End;
            }
            At::End => {}
        }
        Ok(say)
    }

    fn arrived(&mut self, open: Open, say: &mut Vec<Say>) {
        self.settle(&open.spool, open.grams);
        say.push(Say::Told { spool: open.spool.clone(), grams: open.grams });
        self.sure.push(Open { sure: true, ..open });
    }

    /// These grams are not owed any more.
    fn settle(&mut self, spool: &str, grams: f64) {
        for owed in self.owed.iter_mut().filter(|o| o.spool == spool) {
            owed.grams -= grams;
        }
        self.owed.retain(|o| o.grams.abs() >= NONE);
    }

    fn gone(&mut self, spool: &str, say: &mut Vec<Say>) {
        let grams = self.owed.iter().filter(|o| o.spool == spool).map(|o| o.grams).sum();
        self.owed.retain(|o| o.spool != spool);
        let open = self.open.len();
        self.open.retain(|o| o.spool != spool);
        self.changed |= self.open.len() != open;
        say.push(Say::Gone { spool: spool.to_owned(), grams });
    }

    fn doubt(&mut self, from: usize) {
        if from < self.open.len() {
            self.at = At::Doubt(from);
        } else {
            self.look(0);
        }
    }

    fn look(&mut self, from: usize) {
        self.owed.retain(|o| o.grams.abs() >= NONE);
        self.at = if from < self.owed.len() { At::Look(from) } else { At::List };
    }
}

/// The next change for a spool. `None`: Spoolman has no place for it.
fn plan(owed: &Owed, spool: &Value) -> Option<Open> {
    let used = spool["used_weight"].as_f64().unwrap_or(0.0);
    let open = |field: &str, before: f64, after: f64, grams: f64| {
        Some(Open {
            spool: owed.spool.clone(),
            number: owed.number,
            field: field.to_owned(),
            before,
            after,
            grams,
            registered: owed.registered.clone(),
            sure: false,
        })
    };
    let grams = round(owed.grams);
    if grams > 0.0 {
        return open("used_weight", used, used + grams, owed.grams);
    }
    let back = -grams;
    // more comes back than was ever taken: only somebody with a scale can know that
    let set = owed.set.unwrap_or(back > used + NONE);
    let Some(full) = full(spool).filter(|_| set) else {
        // Spoolman does not count below nothing either
        return (used > 0.0).then(|| open("used_weight", used, (used - back).max(0.0), owed.grams)).flatten();
    };
    // what Spoolman shows never goes below nothing, whatever was used
    let shown = (full - used).max(0.0);
    let goal = shown + back;
    if goal <= full + NONE {
        open("used_weight", used, (full - goal).max(0.0), owed.grams)
    } else if used > 0.0 {
        open("used_weight", used, 0.0, -(full - shown))
    } else {
        // as Spoolman does it itself when a spool is weighed that is heavier than new
        open("initial_weight", full, round(goal), owed.grams)
    }
}

/// An address that is only used inside a network, or this computer itself.
pub fn is_home(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(ip) => ip.is_private() || ip.is_loopback() || ip.is_link_local(),
        std::net::IpAddr::V6(ip) => match ip.to_ipv4_mapped() {
            Some(ip) => is_home(ip.into()),
            None => ip.is_loopback() || ip.segments()[0] & 0xfe00 == 0xfc00 || ip.segments()[0] & 0xffc0 == 0xfe80,
        },
    }
}

/// Puts what a round has done to what is kept. What was [`heard`] meanwhile is gone from there and stays so.
pub fn keep(kept: &mut Vec<Open>, round: &mut Round) {
    kept.retain(|o| o.sure);
    kept.extend(round.sure());
    kept.extend(round.open().iter().cloned());
}

/// The person has written it down, so it need not be kept any longer.
pub fn heard(open: &mut Vec<Open>, spool: &str, grams: f64) -> bool {
    let which = open.iter().position(|o| o.sure && o.spool == spool && (o.grams - grams).abs() < NONE);
    which.map(|i| open.remove(i)).is_some()
}

/// What the spools of a person need, without the rest: some have long lists of their own fields.
pub fn trim(spool: &Value) -> Value {
    let some = |from: &Value, keys: &[&str]| {
        let kept = keys.iter().filter(|k| !from[**k].is_null()).map(|k| ((*k).to_owned(), from[*k].clone()));
        Value::Object(kept.collect())
    };
    let filament = &spool["filament"];
    let mut out = some(
        spool,
        &[
            "id",
            "archived",
            "price",
            "initial_weight",
            "spool_weight",
            "remaining_weight",
            "used_weight",
            "registered",
            "first_used",
            "location",
            "lot_nr",
        ],
    );
    if let Some(words) = spool["comment"].as_str() {
        out["comment"] = json!(words.chars().take(500).collect::<String>());
    }
    out["filament"] =
        some(filament, &["name", "material", "price", "density", "diameter", "weight", "spool_weight", "color_hex", "multi_color_hexes"]);
    out["filament"]["vendor"] = some(&filament["vendor"], &["name"]);
    out
}

/// A question as Moonraker passes it on.
pub fn through(ask: &Ask) -> Value {
    let mut out = json!({"use_v2_response": true, "request_method": ask.method, "path": ask.path});
    if let Some(query) = &ask.query {
        out["query"] = json!(query);
    }
    if let Some(body) = &ask.body {
        out["body"] = body.clone();
    }
    out
}

/// Status and body of Spoolman's answer in what Moonraker makes of it. The first form has nothing but the body.
pub fn passed(result: &Value) -> (u16, Value) {
    match (result.get("response"), result.get("error")) {
        (Some(body), Some(error)) => match error["status_code"].as_u64() {
            Some(status) => (u16::try_from(status).unwrap_or(500), json!({"message": error["message"]})),
            None => (200, body.clone()),
        },
        _ => (200, result.clone()),
    }
}

/// The address of Spoolman as somebody types or copies it: without the pages of its own screen, and with its usual port when
/// nothing but a name or a number was typed.
pub fn address(text: &str) -> String {
    let text = text.trim();
    let (scheme, rest) = text.split_once("://").map_or(("", text), |(s, r)| (s, r));
    let rest = rest.split(['?', '#']).next().unwrap_or_default();
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let pages = ["api", "home", "spool", "filament", "vendor", "locations", "settings", "help"];
    let kept: Vec<&str> = path.split('/').take_while(|p| !pages.contains(p)).filter(|p| !p.is_empty()).collect();
    let bare = scheme.is_empty() && !host.is_empty() && !host.trim_start_matches('[').contains(':') && !host.ends_with(']');
    let port = if bare { ":7912" } else { "" };
    let scheme = if scheme.is_empty() { "http" } else { scheme };
    kept.iter().fold(format!("{scheme}://{host}{port}"), |all, part| all + "/" + part)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_as_they_are_typed() {
        for (typed, want) in [
            ("192.168.1.10", "http://192.168.1.10:7912"),
            (" spoolman.local ", "http://spoolman.local:7912"),
            ("192.168.1.10:8000", "http://192.168.1.10:8000"),
            ("http://192.168.1.10:7912/spool/show/3", "http://192.168.1.10:7912"),
            ("http://nas.lan/spoolman/home?x=1#y", "http://nas.lan/spoolman"),
            ("https://nas.lan", "https://nas.lan"),
            ("http://nas.lan:7912/api/v1/", "http://nas.lan:7912"),
            ("[fd00::1]:7912", "http://[fd00::1]:7912"),
        ] {
            assert_eq!(address(typed), want, "{typed}");
        }
    }

    #[test]
    fn what_is_kept_comes_back() {
        let open = Open {
            spool: "s".into(),
            number: 3,
            field: "used_weight".into(),
            before: 1.5,
            after: 2.0,
            grams: 0.5,
            registered: Some("2026-12-31T08:57:33Z".into()),
            sure: true,
        };
        assert_eq!(Open::read(&open.json()), Some(open.clone()));
        assert_eq!(Open::read(&json!({"spool": "s", "spoolman": 3, "field": "price", "before": 1, "after": 2, "grams": 1})), None);
        let mut all = vec![open];
        assert!(!heard(&mut all, "s", 0.7) && heard(&mut all, "s", 0.5) && all.is_empty());
    }

    #[test]
    fn something_else_answers() {
        for (status, body, why) in [
            (200, json!({"status": "fine"}), Why::Other),
            (200, Value::Null, Why::Other),
            (404, json!({"detail": "Not Found"}), Why::Other),
            (401, Value::Null, Why::Locked),
            (503, json!({"message": "Spoolman server not available"}), Why::Away("HTTP 503: Spoolman server not available".into())),
        ] {
            let mut round = Round::new(vec![Owed { spool: "a".into(), number: 1, grams: 5.0, set: None, registered: None }], vec![]);
            assert_eq!(round.next().unwrap().path, "/v1/info");
            assert_eq!(round.answer(status, &body), Err(why));
        }
    }

    #[test]
    fn by_way_of_moonraker() {
        let ask = Ask { method: "PUT", path: "/v1/spool/3/use".into(), query: None, body: Some(json!({"use_weight": 5})) };
        assert_eq!(
            through(&ask),
            json!({"use_v2_response": true, "request_method": "PUT", "path": "/v1/spool/3/use", "body": {"use_weight": 5}})
        );
        assert_eq!(passed(&json!({"response": [1], "response_headers": {}, "error": null})), (200, json!([1])));
        let no = json!({"response": null, "error": {"status_code": 404, "message": "No spool"}});
        assert_eq!(passed(&no), (404, json!({"message": "No spool"})));
        // versions before the second form
        assert_eq!(passed(&json!({"id": 3})), (200, json!({"id": 3})));
    }

    #[test]
    fn only_what_is_needed() {
        let long = json!({"id": 1, "extra": {"x": "y"}, "comment": "c".repeat(9000), "lot_nr": null, "archived": false, "filament": {"id": 2, "name": "Galaxy", "vendor": {"id": 3, "name": "V", "comment": "x"}}});
        assert_eq!(
            trim(&long),
            json!({"id": 1, "archived": false, "comment": "c".repeat(500), "filament": {"name": "Galaxy", "vendor": {"name": "V"}}})
        );
    }
}
