//! The person's own Spoolman: where it is, one round of reporting and reading at a time, and what is open until the app has
//! heard of it. The rounds themselves are in [`crate::spoolman`].

use super::{Hub, Inner, lock, wrong};
use crate::error::{Error, Kind, Result};
use crate::json::{self, Look};
use crate::net::Net;
use crate::net::http::{Http, Login};
use crate::net::url::Place;
use crate::spoolman::{self, Ask, Open, Owed, Round, Say, Why};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// Whoever asked once and never came back is forgotten after so many seconds.
const KEEP: i64 = 31 * 86_400;
/// Hundreds of spools with long notes.
const LIST_MAX: usize = 32 << 20;

/// How to get there.
#[derive(Clone, Debug, Default, PartialEq)]
enum Way {
    #[default]
    None,
    Own(Place),
    /// Through a printer whose Moonraker reports to it.
    Printer(String),
}

/// Changes of one person or page whose arrival they have not heard of yet.
#[derive(Default)]
struct Pile {
    at: i64,
    open: Vec<Open>,
}

#[derive(Default)]
pub(super) struct Spools {
    path: Option<PathBuf>,
    way: Way,
    version: String,
    piles: BTreeMap<String, Pile>,
    /// Who has a round going on, and who was told something since the start and has not confirmed it.
    busy: BTreeSet<String>,
    told: BTreeSet<String>,
}

impl Spools {
    pub fn load(path: Option<PathBuf>) -> Self {
        let text = path.as_ref().and_then(|p| std::fs::read(p).ok()).unwrap_or_default();
        let kept = json::parse(&text).unwrap_or(Value::Null);
        let way = match (kept.raw("address").and_then(|a| Place::parse(a).ok()), kept.raw("printer")) {
            (Some(place), _) => Way::Own(place),
            (None, Some(id)) => Way::Printer(id.to_owned()),
            _ => Way::None,
        };
        let oldest = crate::journal::now() - KEEP;
        let piles = kept.at("open").as_object().into_iter().flatten().map(|(who, pile)| {
            (who.clone(), Pile { at: pile.int("at").unwrap_or(0), open: pile.list("changes").iter().filter_map(Open::read).collect() })
        });
        let piles = piles.filter(|(_, p)| p.at > oldest && !p.open.is_empty()).collect();
        Self { path, way, version: kept.text("version").unwrap_or_default(), piles, ..Self::default() }
    }

    fn save(&mut self) -> std::io::Result<()> {
        self.piles.retain(|_, pile| !pile.open.is_empty());
        let Some(path) = &self.path else { return Ok(()) };
        let mut out = self.json();
        out["open"] = self
            .piles
            .iter()
            .map(|(who, p)| (who.clone(), json!({"at": p.at, "changes": p.open.iter().map(Open::json).collect::<Vec<_>>()})))
            .collect();
        crate::journal::write(path, &out.to_string())
    }

    fn json(&self) -> Value {
        let (address, printer) = match &self.way {
            Way::None => (None, None),
            Way::Own(place) => (Some(place.text()), None),
            Way::Printer(id) => (None, Some(id.clone())),
        };
        json!({"address": address, "printer": printer, "version": self.version})
    }
}

/// One question on its way.
struct Door {
    way: Way,
    net: Net,
}

impl Door {
    fn ask(&self, inner: &Inner, ask: Ask) -> Result<(u16, Value)> {
        let gone = |e: Error| {
            let hint = "Look whether it is running, whether the address is right, and whether this device is in the same network.";
            if matches!(e.kind, Kind::Unreachable | Kind::Timeout | Kind::Lost) { e.say("Spoolman does not answer.").hint(hint) } else { e }
        };
        match &self.way {
            Way::None => Err(Error::new(Kind::NotFound).say("There is no address for Spoolman yet.").hint("")),
            Way::Own(place) => {
                let http = Http::new(self.net.clone(), place.clone(), Login::None);
                let path = format!("/api{}{}{}", ask.path, if ask.query.is_some() { "?" } else { "" }, ask.query.unwrap_or_default());
                let mut request = http.request(ask.method, &path).max(LIST_MAX);
                if let Some(body) = &ask.body {
                    request = request.json(body);
                }
                let reply = request.send().map_err(gone)?;
                Ok((reply.status, reply.json().unwrap_or(Value::Null)))
            }
            Way::Printer(id) => {
                let session = inner.printer(&json!({"id": id})).map_err(|e| {
                    e.say("The printer that leads to Spoolman is not connected.").hint("Connect it, or type the address of Spoolman.")
                })?;
                session.online(&self.net, self.net.limits.connect)?;
                session.spoolman(ask)
            }
        }
    }
}

fn why(why: &Why) -> Error {
    let (kind, text, hint) = why.words();
    let kind = [Kind::WrongPrinter, Kind::Secret, Kind::Unreachable].into_iter().find(|k| k.name() == kind).unwrap_or(Kind::Unreachable);
    let detail = if let Why::Away(words) = why { words.clone() } else { String::new() };
    Error::new(kind).say(text).hint(hint).detail(detail)
}

impl Hub {
    pub(super) fn spoolman(&self, command: &str, args: &Value) -> Result<Value> {
        let inner = &self.0;
        let who = args.raw("who").filter(|w| w.len() <= 100).unwrap_or_default().to_owned();
        match command {
            "printers.spoolman" => Ok(lock(&inner.spools).json()),
            "printers.spoolman_set" => {
                let way = match (args.raw("address"), args.raw("printer")) {
                    (Some(address), _) => Way::Own(Place::parse(&spoolman::address(address))?),
                    (None, Some(id)) => Way::Printer(inner.printer(&json!({"id": id}))?.target.id.clone()),
                    (None, None) => {
                        let mut spools = lock(&inner.spools);
                        (spools.way, spools.version) = (Way::None, String::new());
                        // it is somebody else's list from now on
                        spools.piles.clear();
                        let _ = spools.save();
                        return Ok(json!(true));
                    }
                };
                // only kept when Spoolman really is there
                self.0.job("", false, move |inner, job, net| {
                    let door = Door { way: way.clone(), net: home(net) };
                    let mut round = Round::new(Vec::new(), Vec::new());
                    let hello = round.next().expect("the first question");
                    let result = door.ask(inner, hello).and_then(|(status, body)| round.answer(status, &body).map_err(|e| why(&e)));
                    let mut out = json!({"job": job, "state": "set"});
                    match result {
                        Ok(_) => {
                            let mut spools = lock(&inner.spools);
                            if spools.way != way {
                                spools.piles.clear();
                            }
                            (spools.way, spools.version) = (way, round.version);
                            let _ = spools.save();
                            json::merge(&mut out, spools.json());
                        }
                        Err(error) => {
                            out["state"] = json!("error");
                            out["error"] = error.json();
                        }
                    }
                    inner.tell("spoolman", out);
                })
            }
            "printers.spoolman_sync" => {
                let owed = Owed::list(args.at("owed"));
                {
                    let mut spools = lock(&inner.spools);
                    if args.flag("fresh") == Some(true) {
                        spools.told.remove(&who);
                    }
                    if spools.way == Way::None {
                        return Err(Error::new(Kind::NotFound).say("There is no address for Spoolman yet.").hint(""));
                    }
                    // what is owed was worked out before the last round was written down: telling it again would count it twice
                    if spools.told.contains(&who) || !spools.busy.insert(who.clone()) {
                        return Err(Error::new(Kind::Busy).say("Spoolman is being asked right now.").hint(""));
                    }
                }
                let asker = who.clone();
                let out = self.0.job("", false, move |inner, job, net| {
                    let result = inner.round(&who, job, home(net), owed);
                    lock(&inner.spools).busy.remove(&who);
                    let mut out = result.unwrap_or_else(|error| json!({"state": "error", "error": error.json()}));
                    (out["job"], out["who"]) = (json!(job), json!(who));
                    inner.tell("spoolman", out);
                });
                if out.is_err() {
                    lock(&inner.spools).busy.remove(&asker);
                }
                out
            }
            "printers.spoolman_heard" => {
                let spool = args.raw("spool").ok_or_else(|| wrong("spool missing"))?;
                let grams = args.num("grams").ok_or_else(|| wrong("grams missing"))?;
                let mut spools = lock(&inner.spools);
                let pile = spools.piles.entry(who.clone()).or_default();
                let known = spoolman::heard(&mut pile.open, spool, grams);
                if !pile.open.iter().any(|o| o.sure) {
                    spools.told.remove(&who);
                }
                let _ = spools.save();
                Ok(json!(known))
            }
            _ => Err(wrong(format!("unknown command {}", json::clean_to(command, 60)))),
        }
    }
}

fn home(net: Net) -> Net {
    Net { home: true, id: "spoolman".into(), ..net }
}

impl Inner {
    /// Reports what is owed and reads the list. What became certain on the way is told at once.
    fn round(&self, who: &str, job: u64, net: Net, owed: Vec<Owed>) -> Result<Value> {
        let (way, open) = {
            let spools = lock(&self.spools);
            (spools.way.clone(), spools.piles.get(who).map(|p| p.open.clone()).unwrap_or_default())
        };
        let door = Door { way, net };
        let mut round = Round::new(owed, open);
        while let Some(ask) = round.next() {
            self.keep(who, &mut round, &door.way)?;
            door.net.stop.check()?;
            let (status, body) = door.ask(self, ask)?;
            let said = round.answer(status, &body);
            // kept before anybody hears of it: a confirmation may come at once
            self.keep(who, &mut round, &door.way)?;
            for one in said.map_err(|e| why(&e))? {
                let mut out = json!({"job": job, "who": who});
                match one {
                    Say::Told { spool, grams } => {
                        let mut spools = lock(&self.spools);
                        // some things need no confirmation: nothing was written down for them
                        if spools.piles.get(who).is_some_and(|p| p.open.iter().any(|o| o.sure)) {
                            spools.told.insert(who.to_owned());
                        }
                        drop(spools);
                        json::merge(&mut out, json!({"state": "told", "spool": spool, "grams": grams}));
                    }
                    Say::Gone { spool, grams } => json::merge(&mut out, json!({"state": "gone", "spool": spool, "grams": grams})),
                    Say::Refused { spool, words } => {
                        let error = Error::new(Kind::Refused).say("Spoolman did not take this.").hint("").detail(json::clean(&words));
                        json::merge(&mut out, json!({"state": "refused", "spool": spool, "error": error.json()}));
                    }
                }
                self.tell("spoolman", out);
            }
        }
        let mut spools = lock(&self.spools);
        if spools.version != round.version {
            spools.version = round.version.clone();
            let _ = spools.save();
        }
        Ok(json!({"state": "done", "spools": round.spools, "currency": round.currency, "version": round.version}))
    }

    /// Writes down what is open. Without that nothing goes out: it could count twice.
    fn keep(&self, who: &str, round: &mut Round, way: &Way) -> Result<()> {
        if !round.changed() {
            return Ok(());
        }
        let mut spools = lock(&self.spools);
        if spools.way != *way {
            return Err(Error::new(Kind::Canceled));
        }
        let pile = spools.piles.entry(who.to_owned()).or_default();
        pile.at = crate::journal::now();
        spoolman::keep(&mut pile.open, round);
        spools.save().map_err(|e| {
            Error::new(Kind::Internal)
                .say("What goes to Spoolman cannot be written down on this device.")
                .hint("Is it full?")
                .detail(e.to_string())
        })
    }
}
