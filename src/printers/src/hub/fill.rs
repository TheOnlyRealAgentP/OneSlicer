//! "Put into slot": looks up what the printer knows, asks what has to be asked, writes the slot and keeps in mind what hangs there.

use super::{Hub, Inner, lock, wrong};
use crate::error::{Error, Kind, Result};
use crate::fill::{self, Entry, Spool, Told};
use crate::json::Look;
use crate::model::{Action, Slot, Status};
use crate::session::{LinkState, Session};
use crate::slots::{Known, of_all};
use serde_json::{Value, json};

/// What came of it, for the person.
enum Out {
    /// Nothing was written yet.
    Ask {
        lines: Vec<String>,
        entry: Entry,
    },
    Done(String),
}

fn status(session: &Session) -> Result<Status> {
    let now = session.snapshot();
    if now.link != LinkState::Online {
        return Err(Error::new(Kind::Unreachable));
    }
    Ok(now.status)
}

fn called(entry: &Entry) -> String {
    fill::title(&entry.brand, &entry.name, &entry.material)
}

fn color_of(slot: &Slot) -> String {
    slot.colors.first().cloned().unwrap_or_default()
}

/// Only what the printer shows afterwards counts.
fn write(session: &Session, slot: &str, entry: &Entry, color: &str) -> Result<()> {
    session.act_now(Action::Fill { slot: slot.to_owned(), entry: entry.clone(), color: color.to_owned() })
}

impl Inner {
    /// The state of a printer, with the spools that hang in its slots.
    pub(super) fn status_json(&self, id: &str, status: &Status) -> Value {
        let mut out = status.json();
        lock(&self.filled).mark(id, status, &mut out);
        // so many seconds until the heat from here goes off; null: nobody here watches over it
        out["warm"] = json!(lock(&self.warm).left(id, crate::warm::Moment::now()).map(|left| left.as_secs()));
        // after so many minutes without a touch it goes off; 0: never
        out["heat_off"] = json!(lock(&self.warm).minutes());
        out
    }

    /// Tells it once more after something was written down here.
    pub(super) fn tell_status(&self, session: &Session) {
        let id = &session.target.id;
        let mut status = session.snapshot().status;
        self.count_parts(id, &mut status);
        self.tell("printer_status", json!({"id": id, "status": self.status_json(id, &status)}));
    }

    /// The filament setting for a slot, and true if it is not switched on: first of all that of the spool which the person has put there.
    pub(super) fn setting<'a>(&self, id: &str, slot: &Slot, on: &'a [Known], off: &'a [Known]) -> Option<(&'a Known, bool)> {
        let filled = lock(&self.filled);
        let Some(spool) = filled.spool(id, slot) else { return of_all(slot, on, off) };
        let own = |list: &'a [Known]| list.iter().find(|k| !spool.preset.is_empty() && k.name == spool.preset);
        let like = Slot { material: spool.material.clone(), name: spool.name.clone(), ..Slot::default() };
        own(on).map(|k| (k, false)).or_else(|| own(off).map(|k| (k, true))).or_else(|| of_all(&like, on, off))
    }

    pub(super) fn spool_in(&self, id: &str, slot: &Slot) -> Option<Spool> {
        lock(&self.filled).spool(id, slot).cloned()
    }

    /// What the printer shows after a slot was written.
    fn color_now(&self, session: &Session, slot: &str) -> Option<String> {
        session.snapshot().status.slots.iter().find(|s| s.id == slot)?.colors.first().cloned()
    }

    /// `yes`: the number of the entry the person has agreed to.
    fn put(&self, session: &Session, slot: &str, spool: &Spool, yes: Option<&str>) -> Result<Out> {
        let id = &session.target.id;
        fill::ready(&status(session)?, slot)?;
        let known = session.filaments()?;
        let found = fill::closest(&known, spool).ok_or_else(|| {
            Error::new(Kind::NotFound)
                .say(format!("The printer knows no filament of the kind {}.", spool.material))
                .hint("Choose something for this slot at its screen.")
        })?;
        let entry = &known[found.at];
        // as it is now, after the list has taken its time
        let now = status(session)?;
        let now = fill::ready(&now, slot)?;
        let lines = fill::question(now, spool, entry, found.exact);
        if !lines.is_empty() && yes != Some(entry.number.as_str()) {
            return Ok(Out::Ask { lines, entry: entry.clone() });
        }
        let before = (Entry::of(now), color_of(now));
        // the same again: a printer that made another color of it has nothing new to say
        let told = |t: &Told| t.entry == *entry && t.spool.color == spool.color && t.entry.shown(&t.color, now);
        let there = lock(&self.filled).get(id, slot).is_some_and(told);
        if !there && !entry.shown(&spool.color, now) {
            write(session, slot, entry, &spool.color)?;
        }
        let own = fill::title(&spool.brand, &spool.name, &spool.material);
        let text = if found.exact {
            format!("Slot {} is now {own}.", now.label)
        } else {
            format!("Slot {} is now {} at the printer. OneSlicer slices it as {own}.", now.label, called(entry))
        };
        let color = self.color_now(session, slot).unwrap_or_else(|| spool.color.clone());
        lock(&self.filled).put(id, slot, Told { spool: spool.clone(), entry: entry.clone(), color, before });
        Ok(Out::Done(text))
    }

    /// The same once more, after the printer has forgotten it.
    fn again(&self, session: &Session, slot: &str) -> Result<Out> {
        let id = &session.target.id;
        let told = lock(&self.filled).get(id, slot).cloned().ok_or_else(|| wrong("nothing was put there"))?;
        let now = status(session)?;
        let now = fill::ready(&now, slot)?;
        let before = (Entry::of(now), color_of(now));
        write(session, slot, &told.entry, &told.spool.color)?;
        let text = format!("Slot {} is {} again.", now.label, called(&told.entry));
        let color = self.color_now(session, slot).unwrap_or_else(|| told.spool.color.clone());
        lock(&self.filled).put(id, slot, Told { before, color, ..told });
        Ok(Out::Done(text))
    }

    /// What the printer said of the slot before.
    fn back(&self, session: &Session, slot: &str) -> Result<Out> {
        let id = &session.target.id;
        let told = lock(&self.filled).get(id, slot).cloned().ok_or_else(|| wrong("nothing was put there"))?;
        let now = status(session)?;
        let now = fill::ready(&now, slot)?;
        if !told.entry.shown(&told.color, now) {
            return Err(Error::new(Kind::Refused)
                .say(format!("Somebody has changed slot {} since then.", now.label))
                .hint("It stays as the printer shows it now."));
        }
        let (entry, color) = &told.before;
        write(session, slot, entry, color)?;
        lock(&self.filled).forget(id, slot);
        let what = called(entry);
        Ok(Out::Done(format!("Slot {} is as it was before: {}.", now.label, if what.is_empty() { "nothing entered" } else { &what })))
    }
}

impl Hub {
    pub(super) fn fill(&self, command: &str, args: &Value) -> Result<Value> {
        let inner = &self.0;
        let session = inner.printer(args)?;
        let slot = args.raw("slot").filter(|s| !s.is_empty()).ok_or_else(|| wrong("slot missing"))?.to_owned();
        if command == "printers.fill_forget" {
            let gone = lock(&inner.filled).forget(&session.target.id, &slot);
            if gone {
                inner.tell_status(&session);
            }
            return Ok(json!(gone));
        }
        let command = command.to_owned();
        let spool = if command == "printers.fill" { Some(Spool::read(args.at("spool"))?) } else { None };
        let yes = args.raw("yes").map(str::to_owned);
        if !matches!(command.as_str(), "printers.fill" | "printers.fill_back" | "printers.fill_again") {
            return Err(wrong("unknown command"));
        }
        inner.job("", false, move |inner, job, _| {
            let result = match (&spool, command.as_str()) {
                (Some(spool), _) => inner.put(&session, &slot, spool, yes.as_deref()),
                (_, "printers.fill_back") => inner.back(&session, &slot),
                _ => inner.again(&session, &slot),
            };
            let mut out = json!({"id": session.target.id, "job": job, "slot": slot});
            match result {
                Ok(Out::Ask { lines, entry }) => {
                    out["state"] = json!("ask");
                    out["lines"] = json!(lines);
                    out["number"] = json!(entry.number);
                    out["name"] = json!(called(&entry));
                }
                Ok(Out::Done(text)) => {
                    inner.tell_status(&session);
                    out["state"] = json!("done");
                    out["text"] = json!(text);
                    out["back"] = json!(command != "printers.fill_back");
                }
                Err(error) => {
                    out["state"] = json!("error");
                    out["error"] = session.target.secrets().error(error).json();
                }
            }
            inner.tell("printer_fill", out);
        })
    }
}
