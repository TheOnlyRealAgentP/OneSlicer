//! Heat from here goes off again when nobody touches anything for a while: `warm.rs` counts, this gives the orders and says how they went.

use super::{Hub, Inner, lock, wrong};
use crate::error::{Error, Kind, Result};
use crate::hands;
use crate::json::Look;
use crate::model::{Can, State, Status};
use crate::session::{LinkState, Session};
use crate::warm::{Heater, Moment, heaters, rests};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// So long the program waits for the printers when it is closed, or when one is removed.
const LEAVE: Duration = Duration::from_secs(5);

/// Every heater it has, because what it said last may be from before the last order.
fn all(status: &Status) -> Vec<Heater> {
    heaters(status).into_iter().map(|(heater, _)| heater).filter(|h| *h != Heater::Chamber || status.able(Can::Chamber)).collect()
}

/// Switches these off; the first error is told, but the others are tried all the same. `ours`: what is watched here, so nobody has to be asked whose
/// heat that is. A connection that broke meanwhile has forgotten it.
fn cool(session: &Session, which: Vec<Heater>, ours: bool) -> Result<()> {
    if ours {
        session.assured();
    }
    let results: Vec<Result<()>> = which.into_iter().map(|heater| session.act_now(heater.off())).collect();
    results.into_iter().collect()
}

/// The same with an end: who has closed the program or removed the printer does not wait for long. Gives those that have not confirmed it.
fn cool_within(time: Duration, hot: Vec<(Arc<Session>, Vec<Heater>)>) -> Vec<String> {
    let (tell, told) = std::sync::mpsc::channel();
    let mut left: Vec<String> = hot.iter().map(|(session, _)| session.target.id.clone()).collect();
    for (session, which) in hot {
        let tell = tell.clone();
        std::thread::spawn(move || {
            let done = cool(&session, which, true).is_ok();
            let _ = tell.send((session.target.id.clone(), done));
        });
    }
    drop(tell);
    let end = Instant::now() + time;
    while let Ok((id, done)) = told.recv_timeout(end.saturating_duration_since(Instant::now())) {
        left.retain(|one| !done || *one != id);
    }
    left
}

const LATER: &str = "The printer is working right now. Its heat goes off as soon as it stands still.";

fn still_hot() -> Error {
    Error::new(Kind::Timeout).say("The printer doesn't say that its heat is off.").hint("Go there and switch it off.")
}

impl Inner {
    /// Somebody did something with this printer just now.
    pub(super) fn someone_is_there(&self, id: &str) {
        if !lock(&self.warm).touch(id, Moment::now()) {
            return;
        }
        let session = lock(&self.printers).get(id).cloned();
        if let Some(session) = session {
            self.tell_status(&session);
        }
    }

    /// A printer is removed, or another one takes its place. What is hot because of us is switched off before that.
    pub(super) fn let_go(&self, id: &str) {
        let hot = lock(&self.warm).hot(id);
        let session = lock(&self.printers).get(id).cloned();
        if let Some(session) = session.filter(|_| !hot.is_empty())
            && !cool_within(LEAVE, vec![(session, hot)]).is_empty()
        {
            let error = Error::new(Kind::Timeout).say("The printer that was removed may still be hot.").hint("Switch it off at the printer.");
            self.tell("printer_heat", json!({"id": id, "removed": true, "off": false, "error": error.json()}));
        }
        lock(&self.warm).forget(id);
    }

    /// Takes in what a printer says of its heat. True: from now on nothing is watched there any more.
    pub(super) fn follow_heat(&self, id: &str, status: &Status, now: Moment) -> bool {
        let (before, after) = {
            let mut warm = lock(&self.warm);
            let before = warm.tried(id);
            warm.follow(id, status, now);
            (before, warm.tried(id))
        };
        let Some((tried, wanted)) = before.filter(|_| after.is_none()) else { return false };
        // the printer has said itself that it is off, after it was told so from here
        if (tried || wanted) && !status.state.has_job() {
            self.tell("printer_heat", json!({"id": id, "due": true, "off": true, "wanted": wanted, "later": tried}));
        }
        true
    }

    /// Called by the clock every few seconds.
    pub(super) fn cool_down(self: &Arc<Self>) {
        let now = Moment::now();
        let (mut free, mut there) = (Vec::new(), Vec::new());
        for session in lock(&self.printers).values().cloned().collect::<Vec<_>>() {
            let known = session.snapshot();
            if known.link != LinkState::Online {
                continue;
            }
            let id = &session.target.id;
            // a cold printer may have nothing new to say
            if self.follow_heat(id, &known.status, now) {
                self.tell_status(&session);
            }
            there.push(id.clone());
            if rests(known.status.state) {
                free.push(id.clone());
            }
        }
        for id in lock(&self.warm).lost(now, |id| there.iter().any(|o| o == id)) {
            let error = Error::new(Kind::Unreachable).say("The printer can't be reached, and it may still be hot.").hint("Go there and switch it off.");
            self.tell("printer_heat", json!({"id": id, "due": true, "off": false, "error": error.json()}));
        }
        let due = lock(&self.warm).due(now, |id| free.iter().any(|o| o == id));
        for (id, which, often) in due {
            let Some(session) = lock(&self.printers).get(&id).cloned() else { continue };
            // in a thread of its own: a printer that does not answer must not hold up the clock
            let done = self.job("", false, move |inner, job, _| {
                let result = cool(&session, which, true);
                lock(&inner.warm).finished(&id);
                // "off" is only said when the printer has said it
                if often {
                    let error = result.err().filter(|e| e.kind != Kind::Timeout).map_or_else(still_hot, |e| still_hot().detail(e.to_string()));
                    inner.tell("printer_heat", json!({"id": id, "job": job, "due": true, "off": false, "error": error.json()}));
                }
            });
            drop(done);
        }
    }
}

impl Hub {
    pub(super) fn heat(&self, command: &str, args: &Value) -> Result<Value> {
        let inner = &self.0;
        match command {
            // without a number it only tells
            "printers.heat_off" => {
                if args.has("minutes") {
                    let minutes = args.num("minutes").filter(|m| m.is_finite() && *m >= 0.0).ok_or_else(|| wrong("odd minutes"))?;
                    lock(&inner.warm).set(minutes);
                }
                Ok(json!({"minutes": lock(&inner.warm).minutes()}))
            }
            // the program ends: whatever was heated from here is switched off, for a few seconds at most. Whoever could not be told so is named
            "printers.leave" => {
                let sessions: Vec<Arc<Session>> = lock(&inner.printers).values().cloned().collect();
                let warm = lock(&inner.warm);
                let hot = sessions.into_iter().map(|s| { let hot = warm.hot(&s.target.id); (s, hot) }).filter(|(_, hot)| !hot.is_empty()).collect();
                drop(warm);
                Ok(json!({"hot": cool_within(LEAVE, hot)}))
            }
            "printers.touch" => {
                let id = inner.printer(args)?.target.id.clone();
                inner.someone_is_there(&id);
                Ok(json!(true))
            }
            // everything off, whoever has switched it on: a person wants it
            _ => {
                let session = inner.printer(args)?;
                let status = session.snapshot().status;
                if args.flag("nothing_prints") == Some(true) {
                    session.assured();
                }
                let later = hands::may_cool(status.state).is_err();
                if later && (status.state.has_job() || matches!(status.state, State::Offline | State::Unknown)) {
                    return Err(hands::may_cool(status.state).err().unwrap_or_default());
                }
                inner.job("", false, move |inner, job, _| {
                    let id = session.target.id.clone();
                    if later {
                        // what moves now may be a print of somebody else; as soon as it is still, it goes off
                        lock(&inner.warm).switch_off(&id, &status, Moment::now(), false);
                        return inner.tell("printer_heat", json!({"id": id, "job": job, "off": false, "later": true, "text": LATER}));
                    }
                    let result = cool(&session, all(&status), false);
                    // refused: nothing has changed. Else it is looked after until the printer says that it is off
                    if result.as_ref().err().is_none_or(|e| matches!(e.kind, Kind::Timeout | Kind::Lost | Kind::Unreachable)) {
                        lock(&inner.warm).switch_off(&id, &session.snapshot().status, Moment::now(), true);
                    }
                    inner.tell("printer_heat", json!({"id": id, "job": job, "off": result.is_ok(), "error": result.err().map(|e: Error| e.json())}));
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Action, Heat};

    #[test]
    fn what_everything_is() {
        let heat = || Heat::new(Some(20.0), Some(0.0), None);
        let mut status = Status { nozzles: vec![heat(), heat()], bed: Some(heat()), chamber: Some(heat()), ..Status::default() };
        assert_eq!(all(&status), [Heater::Nozzle(0), Heater::Nozzle(1), Heater::Bed]);
        status.can.push(Can::Chamber);
        assert_eq!(all(&status).len(), 4);
        assert_eq!(Heater::Nozzle(1).off(), Action::Nozzle { index: 1, degrees: 0.0 });
    }
}
