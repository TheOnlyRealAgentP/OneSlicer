//! One conversation, from the first byte to the last.

use super::{Browser, Inner, MOST_BROWSERS, Mail, lock, now, trouble, work};
use crate::crypt::{Id, PROOF as PROOF_LENGTH, Paired, Pairing, Session, hex, random};
use crate::talk::{Given, gather, seal_text};
use crate::wire::*;
use serde_json::json;
use std::io::ErrorKind;
use std::net::TcpStream;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tungstenite::protocol::{Role, WebSocketConfig};
use tungstenite::{Error, Message, WebSocket};

/// Until the conversation is open, or the pairing done.
const PATIENCE: Duration = Duration::from_secs(20);
/// A page that is still there answers a ping.
const PING: Duration = Duration::from_secs(15);
const SILENCE: Duration = Duration::from_secs(50);
const TICK: Duration = Duration::from_millis(150);

enum Phase {
    New,
    /// and the code it was about
    Pairing(Paired, String),
    Open(Box<Open>),
}

struct Open {
    id: Id,
    session: Session,
    text: Vec<u8>,
    upload: Option<work::Upload>,
    /// what the page knows about the printers
    shown: Vec<Printer>,
    looked: Instant,
}

/// Ends the conversation, with a word if there is one to say.
enum End {
    Silent,
    Because(Refusal),
}

impl From<Error> for End {
    fn from(_: Error) -> Self {
        Self::Silent
    }
}
impl From<Trouble> for End {
    fn from(_: Trouble) -> Self {
        Self::Silent
    }
}

pub fn receive(inner: &Arc<Inner>, stream: TcpStream, rest: Vec<u8>, mail: &Mail) {
    if stream.set_read_timeout(Some(TICK)).is_err() {
        return;
    }
    let config = WebSocketConfig::default().max_message_size(Some(LONGEST)).max_frame_size(Some(LONGEST)).max_write_buffer_size(4 << 20);
    let mut socket = WebSocket::from_partially_read(stream, rest, Role::Server, Some(config));
    let mut phase = Phase::New;
    let end = converse(inner, &mut socket, mail, &mut phase);
    if let Err(End::Because(why)) = end {
        let text = json!({"why": why}).to_string();
        let _ = socket.send(Message::binary([&[REFUSED], text.as_bytes()].concat()));
    }
    let _ = socket.close(None);
    let _ = socket.flush();
    if let Phase::Open(open) = phase
        && let Some(upload) = open.upload
    {
        // the page went away in the middle of the file
        inner.finish(upload.job, Stage::Canceled, None);
    }
}

fn converse(inner: &Arc<Inner>, socket: &mut WebSocket<TcpStream>, mail: &Mail, phase: &mut Phase) -> Result<(), End> {
    let begin = Instant::now();
    let (mut heard, mut pinged) = (begin, begin);
    let end = loop {
        match socket.read() {
            Ok(Message::Binary(bytes)) => {
                heard = Instant::now();
                // removed or switched off in this moment
                if mail.over.load(Ordering::Relaxed) {
                    break Ok(());
                }
                if !take(inner, socket, mail, phase, &bytes)? {
                    break Ok(());
                }
            }
            Ok(Message::Ping(_) | Message::Pong(_)) => heard = Instant::now(),
            // texts are not part of the protocol
            Ok(_) => return Err(End::Silent),
            Err(Error::Io(e)) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(_) => return Err(End::Silent),
        }
        if let Phase::Open(open) = phase {
            tell(inner, socket, mail, open)?;
        } else if begin.elapsed() > PATIENCE {
            return Err(End::Silent);
        }
        if mail.over.load(Ordering::Relaxed) || heard.elapsed() > SILENCE {
            break Ok(());
        }
        if pinged.elapsed() > PING {
            pinged = Instant::now();
            socket.send(Message::Ping(Default::default()))?;
        }
    };
    // the last word, such as "Bye"
    if let Phase::Open(open) = phase {
        let _ = tell(inner, socket, mail, open);
    }
    end
}

/// What has happened since the last time.
fn tell(inner: &Inner, socket: &mut WebSocket<TcpStream>, mail: &Mail, open: &mut Open) -> Result<(), End> {
    let news: Vec<_> = lock(&mail.news).drain(..).collect();
    for n in news {
        if let News::Job(job) = &n
            && job.stage.is_end()
            && open.upload.as_ref().is_some_and(|u| u.job == job.job)
        {
            open.upload = None;
        }
        say(socket, open, &Reply::News(n))?;
    }
    if mail.queue.load(Ordering::Relaxed) && mail.queue_changed.swap(false, Ordering::Relaxed) {
        let queue = inner.queue(open.id);
        say(socket, open, &Reply::News(News::Queue(queue)))?;
    }
    if open.looked.elapsed() > Duration::from_secs(1) && mail.printers.swap(false, Ordering::Relaxed) {
        open.looked = Instant::now();
        let printers = inner.list(open.id);
        if printers != open.shown {
            open.shown.clone_from(&printers);
            say(socket, open, &Reply::News(News::Printers(printers)))?;
        }
    }
    Ok(())
}

fn say(socket: &mut WebSocket<TcpStream>, open: &mut Open, reply: &Reply) -> Result<(), End> {
    let text = serde_json::to_vec(reply).map_err(|_| End::Silent)?;
    for m in seal_text(&mut open.session, &text)? {
        socket.send(Message::binary(m))?;
    }
    Ok(())
}

/// Takes one message. False: the conversation has come to its end.
fn take(inner: &Arc<Inner>, socket: &mut WebSocket<TcpStream>, mail: &Mail, phase: &mut Phase, bytes: &[u8]) -> Result<bool, End> {
    let (&kind, content) = bytes.split_first().ok_or(End::Silent)?;
    match (kind, std::mem::replace(phase, Phase::New)) {
        (PAIR, Phase::New) => {
            let digits = inner.try_code()?;
            let (pairing, share) = Pairing::new(&digits, false);
            *phase = Phase::Pairing(pairing.finish(content).map_err(|_| End::Because(Refusal::WrongCode))?, digits);
            socket.send(Message::binary([&[PAIR], share.as_slice()].concat()))?;
        }
        (PROOF, Phase::Pairing(paired, digits)) if content.len() >= PROOF_LENGTH => {
            let (proof, label) = content.split_at(PROOF_LENGTH);
            if paired.check(true, label, proof).is_err() {
                return Err(End::Because(inner.wrong_code()));
            }
            let given = inner.welcome(&paired, &digits, &String::from_utf8_lossy(label)).ok_or(End::Because(Refusal::NoCode))?;
            let about = serde_json::to_vec(&given).map_err(|_| End::Silent)?;
            socket.send(Message::binary([&[PROOF][..], &paired.prove(false, &about), &about].concat()))?;
            return Ok(false);
        }
        (OPEN, Phase::New) if content.len() > 16 => {
            let (id, first) = content.split_at(16);
            let id = Id(id.try_into().map_err(|_| End::Silent)?);
            let key =
                lock(&inner.state).browsers.iter().find(|b| b.id == id).map(|b| b.key.clone()).ok_or(End::Because(Refusal::Unknown))?;
            // the same answer for a wrong key: nobody learns which names exist with it
            let (session, answer) = Session::accept(&id, &key, first).map_err(|_| End::Because(Refusal::Unknown))?;
            socket.send(Message::binary([&[OPEN], answer.as_slice()].concat()))?;
            *phase = Phase::Open(Box::new(Open { id, session, text: Vec::new(), upload: None, shown: Vec::new(), looked: Instant::now() }));
        }
        (SEALED, Phase::Open(mut open)) => {
            let plain = open.session.open(content).map_err(|_| End::Silent)?;
            // only now it is certain that the key is there and this is no recording
            let first = lock(&mail.who).replace(open.id).is_none();
            if first {
                inner.seen(open.id);
            }
            let (&kind, content) = plain.split_first().ok_or(End::Silent)?;
            if kind == FILE {
                let upload = open.upload.as_mut().ok_or(End::Silent);
                // pieces that were on their way when the job ended
                if let Ok(upload) = upload {
                    let done = inner.piece(upload, content);
                    if let Some(bytes) = done {
                        let job = upload.job;
                        if upload.is_whole() {
                            let whole = open.upload.take();
                            say(socket, &mut open, &Reply::News(News::Taken { job, bytes }))?;
                            if let Some(whole) = whole {
                                inner.work(whole);
                            }
                        } else {
                            say(socket, &mut open, &Reply::News(News::Taken { job, bytes }))?;
                        }
                    }
                }
            } else if let Some(text) = gather(&mut open.text, kind, content).map_err(|()| End::Silent)? {
                let asked: Asked = serde_json::from_slice(&text).map_err(|_| End::Because(Refusal::Version))?;
                let is = answer(inner, &mut open, mail, asked.what);
                let bye = matches!(is, Outcome::Done) && mail.over.load(Ordering::Relaxed);
                say(socket, &mut open, &Reply::To { n: asked.n, is })?;
                if bye {
                    return Ok(false);
                }
            }
            *phase = Phase::Open(open);
        }
        (_, old) => {
            *phase = old;
            return Err(End::Silent);
        }
    }
    Ok(true)
}

fn answer(inner: &Arc<Inner>, open: &mut Open, mail: &Mail, what: Request) -> Outcome {
    let done = |r: Result<(), Trouble>| r.map_or_else(Outcome::No, |()| Outcome::Done);
    match what {
        Request::Hello => {
            let printers = inner.list(open.id);
            open.shown.clone_from(&printers);
            let (name, jobs) = inner.jobs_of(open.id);
            // a program without a folder of its own keeps none
            let queue = inner.printers.call("printers.queue", &json!({})).is_ok_and(|q| q["kept"] == json!(true));
            let shelf = inner.printers.call("printers.spoolman", &json!({})).unwrap_or_default();
            let spools = shelf["address"].is_string() || shelf["printer"].is_string();
            let version = lock(&inner.state).version.clone();
            Outcome::Welcome(Welcome { name, printers, jobs, largest: inner.config.largest, queue, prints: true, spools, version })
        }
        Request::Print(order) => {
            if open.upload.is_some() {
                return Outcome::No(Trouble::new("busy", "Another file is on its way.", "Wait until it is there."));
            }
            match inner.take_order(open.id, order) {
                Ok((upload, job)) => {
                    open.upload = Some(upload);
                    Outcome::Job(job)
                }
                Err(trouble) => Outcome::No(trouble),
            }
        }
        Request::Cancel { job } => done(inner.cancel(open.id, job)),
        Request::Pause { printer } => done(inner.act(open.id, &printer, "pause")),
        Request::Resume { printer } => done(inner.act(open.id, &printer, "resume")),
        Request::Stop { printer } => done(inner.act(open.id, &printer, "stop")),
        Request::Parts { printer } => done(inner.parts(open.id, &printer, None)),
        Request::Skip { printer, parts } => done(inner.parts(open.id, &printer, Some(parts))),
        Request::Queue => {
            mail.queue.store(true, Ordering::Relaxed);
            Outcome::Queue(inner.queue(open.id))
        }
        Request::Start(start) => match inner.start_waiting(open.id, start) {
            Ok(job) => Outcome::Job(job),
            Err(trouble) => Outcome::No(trouble),
        },
        Request::Move { id, to } => done(inner.change_queue(open.id, &id, "printers.queue_move", json!({"to": to}))),
        Request::Remove { id } => done(inner.change_queue(open.id, &id, "printers.queue_remove", json!({}))),
        Request::Time { id, at, with } => done(inner.set_time(open.id, &id, at, with)),
        Request::Records { printer } => done(inner.records(open.id, &printer)),
        Request::Mesh { printer, name } => done(inner.mesh(open.id, &printer, name)),
        Request::Camera { printer, sdp } => done(inner.camera(open.id, &printer, &sdp)),
        Request::Light { printer, on } => done(inner.light(open.id, &printer, on)),
        Request::Hand { printer, order, at } => done(mail.on_time(&order, at, work::clock()).and_then(|()| inner.hand(open.id, &printer, order))),
        Request::Fill { printer, slot, what } => done(inner.fill(open.id, &printer, &slot, what)),
        Request::Prints => {
            mail.prints.store(true, Ordering::Relaxed);
            Outcome::Prints(inner.prints_of(open.id))
        }
        Request::Spools { owed, fresh } => {
            let wish = json!({"who": hex(&open.id.0), "owed": owed, "fresh": fresh});
            done(inner.printers.call("printers.spoolman_sync", &wish).map(drop).map_err(|e| trouble(&e)))
        }
        Request::Heard { spool, grams } => {
            let wish = json!({"who": hex(&open.id.0), "spool": spool, "grams": grams});
            done(inner.printers.call("printers.spoolman_heard", &wish).map(drop).map_err(|e| trouble(&e)))
        }
        Request::Forget => {
            inner.remove(open.id);
            mail.over.store(true, Ordering::Relaxed);
            inner.changed();
            Outcome::Done
        }
    }
}

impl Inner {
    /// Uses up one try. Every try costs, also one that is broken off, so that nobody gets a guess for free.
    fn try_code(&self) -> Result<String, End> {
        let mut state = lock(&self.state);
        let code = state.code.as_mut().filter(|c| c.until > Instant::now()).ok_or(End::Because(Refusal::NoCode))?;
        if code.left == 0 {
            return Err(End::Because(Refusal::TooManyTries));
        }
        code.left -= 1;
        Ok(code.digits.clone())
    }

    fn wrong_code(&self) -> Refusal {
        let out = if lock(&self.state).code.as_ref().is_some_and(|c| c.left > 0) { Refusal::WrongCode } else { Refusal::TooManyTries };
        self.changed();
        out
    }

    /// The code was right: it is used up, and the browser gets its place in the list.
    fn welcome(&self, paired: &Paired, digits: &str, label: &str) -> Option<Given> {
        let (id, name) = {
            let mut state = lock(&self.state);
            // somebody else was faster, or it was taken back
            let good = |c: &super::Code| c.until > Instant::now() && c.digits == digits;
            state.code.take_if(|c| good(c))?;
            if state.browsers.len() >= MOST_BROWSERS {
                return None;
            }
            let id = Id(random());
            let label = Some(tidy(label, 40)).filter(|l| !l.is_empty()).unwrap_or_else(|| "Web page".into());
            state.browsers.push(Browser { id, label, key: paired.key(), paired: now(), seen: now(), prints: 0 });
            (id, state.name.clone())
        };
        self.keep();
        self.changed();
        Some(Given { id, name })
    }

    fn seen(&self, id: Id) {
        if let Some(b) = lock(&self.state).browsers.iter_mut().find(|b| b.id == id) {
            b.seen = now();
        }
        self.keep();
        self.changed();
    }
}
