//! Sending a file and starting it, step by step, with a clear end in every case.

use crate::error::{Error, Kind, Result};
use crate::family::LocalFile;
use crate::model::{Action, Can, Family, Options, SentFile, State};
use crate::net::Net;
use crate::session::Session;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// What to send, and whether to print it.
#[derive(Clone, Debug)]
pub struct Wish {
    pub path: PathBuf,
    /// The name for the printer, with its ending.
    pub name: String,
    pub start: bool,
    pub options: Options,
}

/// Where the work is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Connecting,
    Sending {
        sent: u64,
        total: u64,
    },
    /// All bytes are out, the printer has to confirm them.
    Checking,
    /// From here on it cannot be canceled any more.
    Starting,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    /// The name on the printer.
    pub file: String,
    pub started: bool,
}

/// Some room to spare, because printers write other things, too.
const SPARE: u64 = 2 << 20;

/// Does everything. `net` belongs to this job: its switch cancels it.
pub fn send(session: &Session, net: &Net, wish: &Wish, tell: &mut dyn FnMut(Step)) -> Result<Outcome> {
    let scrub = session.target.secrets();
    work(session, net, wish, tell).map_err(|error| scrub.error(if net.stop.is_stopped() { Error::new(Kind::Canceled) } else { error }))
}

fn work(session: &Session, net: &Net, wish: &Wish, tell: &mut dyn FnMut(Step)) -> Result<Outcome> {
    let mut file = LocalFile::open(&wish.path)?;
    tell(Step::Connecting);
    let known = session.online(net, net.limits.connect * 3)?;
    let status = &known.status;
    if wish.start && !status.state.is_free() {
        let text = match status.state {
            State::Offline => "The printer is not ready.",
            _ => "The printer is not free right now.",
        };
        return Err(Error::new(Kind::Busy)
            .say(text)
            .hint("Wait until it is ready, or send the file without printing it.")
            .detail(status.state.name()));
    }
    // on a cable there is no place to put a file: it is printed from here or not at all
    let local = session.target.family == Family::Usb;
    if local && !wish.start {
        return Err(Error::new(Kind::Unsupported).say("This printer prints from this device; there is nowhere to send the file.").hint(""));
    }
    for (can, wanted) in [(Can::Upload, !local), (Can::Start, wish.start)] {
        if wanted && !status.able(can) {
            return Err(match status.problems.iter().find(|p| p.code == "developer-mode") {
                Some(problem) => Error::new(Kind::Locked).say(problem.text.clone()).hint(""),
                None => Error::new(Kind::Unsupported),
            });
        }
    }
    if let Some(free) = status.storage.and_then(|s| s.free)
        && free < file.size.saturating_add(SPARE)
    {
        return Err(Error::new(Kind::Full).detail(format!("{free} bytes free, {} needed", file.size)));
    }
    if let Some(number) = wish.options.spool.filter(|_| wish.start && status.able(Can::Spool))
        && status.spool.is_some_and(|s| s.number != number)
    {
        // before the print starts, or its first meters would go to the spool before
        session.act_now(Action::Spool { number })?;
    }
    let mut uploader = session.uploader(net.clone())?;
    let name = uploader.name(&wish.name);
    let total = file.size;
    let mut last: Option<Instant> = None;
    let mut told = |sent: u64| {
        // a few times a second is enough for a progress bar
        if sent >= total {
            tell(Step::Checking);
        } else if last.is_none_or(|t| t.elapsed() > Duration::from_millis(150)) {
            last = Some(Instant::now());
            tell(Step::Sending { sent, total });
        }
    };
    let sent = uploader.send(&mut file, &name, wish.start.then_some(&wish.options), &mut told);
    let sent = match sent {
        Err(_) if net.stop.is_stopped() => {
            let mut fresh = Net { stop: session.net.stop.child(), ..net.clone() };
            (fresh.limits.connect, fresh.limits.reply) = (Duration::from_secs(3), Duration::from_secs(5));
            uploader.clean_up(&fresh, &name);
            return Err(Error::new(Kind::Canceled));
        }
        sent => sent?,
    };
    if !wish.start || sent.started {
        return Ok(Outcome { file: sent.file, started: sent.started });
    }
    net.stop.check()?;
    tell(Step::Starting);
    let note = SentFile { name: wish.name.clone(), size: total };
    session.act_now(Action::Start { file: sent.file.clone(), options: wish.options.clone(), sent: Some(note) }).map_err(|error| {
        // the file is there, only the last step failed; say so
        let extra = serde_json::json!({"file": sent.file, "sent": true});
        let error = if matches!(error.kind, Kind::Lost | Kind::Timeout) {
            // trying again blindly could start it twice
            error
                .say("It is not clear whether the print has started.")
                .hint("The file is on the printer. Look at its screen before you try again.")
        } else {
            error
        };
        if error.extra.is_null() { error.extra(extra) } else { error }
    })?;
    Ok(Outcome { file: sent.file, started: true })
}
