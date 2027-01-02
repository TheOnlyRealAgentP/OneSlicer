//! The client in a web page.
//!
//! ```ignore
//! let pass = Station::pair("192.168.1.20", "123456", "Chrome on Windows").await?;   // once; keep `pass` as JSON
//! let (station, welcome) = Station::open(&pass, |heard| show(heard)).await?;
//! let job = station.print(order, &blob).await?;                                      // progress comes as News::Job
//! ```
//!
//! The browser asks the person once whether the page may use devices in the network. The first call that connects brings
//! that question up, so it belongs behind a tap and after a sentence that explains it. [`permission`] tells beforehand.

use crate::direct::{Act, Ask, Door, Sort};
use crate::spoolman::{self, Open, Round, Say};
use crate::talk::{Next, Pair, Talk};
use crate::wire::*;
use futures_channel::oneshot;
use js_sys::{ArrayBuffer, Function, Object, Promise, Reflect, Uint8Array};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::future::{Future, poll_fn};
use std::pin::pin;
use std::rc::Rc;
use std::task::{Poll, Waker};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::JsFuture;
use web_sys::{BinaryType, Blob, Event, MessageEvent, WebSocket};

/// Whether the page may use the person's network.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    Granted,
    /// The browser will ask at the first connection.
    Ask,
    /// Only the person can change it, in the settings of this page.
    Denied,
    /// The browser does not know this question. It may refuse, or connect without asking.
    Unknown,
}

/// What comes from the station without being asked for.
#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    News(News),
    /// The connection has ended. Open it again with the same pass; a print goes on without the page.
    Gone,
}

pub async fn permission() -> Permission {
    async fn state() -> Option<String> {
        let navigator = Reflect::get(&js_sys::global(), &"navigator".into()).ok()?;
        let permissions = Reflect::get(&navigator, &"permissions".into()).ok().filter(|p| p.is_object())?;
        let query: Function = Reflect::get(&permissions, &"query".into()).ok()?.dyn_into().ok()?;
        let about = Object::new();
        Reflect::set(&about, &"name".into(), &"local-network".into()).ok()?;
        let promise: Promise = query.call1(&permissions, &about).ok()?.dyn_into().ok()?;
        Reflect::get(&JsFuture::from(promise).await.ok()?, &"state".into()).ok()?.as_string()
    }
    match state().await.as_deref() {
        Some("granted") => Permission::Granted,
        Some("prompt") => Permission::Ask,
        Some("denied") => Permission::Denied,
        _ => Permission::Unknown,
    }
}

/// The person may take a while to answer the browser's question.
const PATIENCE: i32 = 90_000;
const ANSWER: i32 = 15_000;
/// So much waits in the browser at most before the next piece is made.
const BUFFER: u32 = 2 << 20;
const READ: f64 = (1 << 20) as f64;

fn forbidden() -> Trouble {
    Trouble::new(
        "permission",
        "The browser does not let this page use your network.",
        "Tap the sign before the page's address and allow \"Local network\".",
    )
}

fn gone() -> Trouble {
    Trouble::new("gone", "The connection to the station has ended.", "Check that the station is still on, then try again.")
}

async fn sleep(ms: i32) {
    let promise = Promise::new(&mut |done, _| {
        if let Ok(set) = Reflect::get(&js_sys::global(), &"setTimeout".into()).and_then(JsCast::dyn_into::<Function>) {
            let _ = set.call2(&JsValue::NULL, &done, &ms.into());
        }
    });
    let _ = JsFuture::from(promise).await;
}

/// `None` when it takes longer.
async fn within<T>(ms: i32, what: impl Future<Output = T>) -> Option<T> {
    let (mut what, mut end) = (pin!(what), pin!(sleep(ms)));
    poll_fn(|cx| match what.as_mut().poll(cx) {
        Poll::Ready(out) => Poll::Ready(Some(out)),
        Poll::Pending => end.as_mut().poll(cx).map(|()| None),
    })
    .await
}

/// A WebSocket whose messages can be waited for.
struct Wire {
    socket: WebSocket,
    state: Rc<Waiting>,
    _keep: (Closure<dyn FnMut(MessageEvent)>, Closure<dyn FnMut(Event)>),
}

#[derive(Default)]
struct Waiting {
    messages: RefCell<std::collections::VecDeque<Vec<u8>>>,
    open: Cell<bool>,
    closed: Cell<bool>,
    waker: RefCell<Option<Waker>>,
}

impl Waiting {
    fn wake(&self) {
        if let Some(waker) = self.waker.borrow_mut().take() {
            waker.wake();
        }
    }
    fn wait<T>(&self, cx: &std::task::Context<'_>) -> Poll<T> {
        *self.waker.borrow_mut() = Some(cx.waker().clone());
        Poll::Pending
    }
}

impl Wire {
    async fn connect(address: &str) -> Result<Self, Trouble> {
        let (host, port) = place(address)?;
        let socket = WebSocket::new_with_str(&format!("ws://{host}:{port}/"), PROTOCOL)
            .map_err(|_| Trouble::new("browser", "This browser does not let a web page talk to devices in your network.", BROWSERS))?;
        socket.set_binary_type(BinaryType::Arraybuffer);
        let state = Rc::new(Waiting::default());
        let (a, b) = (state.clone(), state.clone());
        let message = Closure::<dyn FnMut(MessageEvent)>::new(move |e: MessageEvent| {
            // texts are not part of the protocol, an empty message ends the conversation
            let bytes = e.data().dyn_into::<ArrayBuffer>().map(|b| Uint8Array::new(&b).to_vec()).unwrap_or_default();
            a.messages.borrow_mut().push_back(bytes);
            a.wake();
        });
        let other = Closure::<dyn FnMut(Event)>::new(move |e: Event| {
            if e.type_() == "open" {
                b.open.set(true)
            } else {
                b.closed.set(true)
            }
            b.wake();
        });
        socket.set_onmessage(Some(message.as_ref().unchecked_ref()));
        for set in [WebSocket::set_onopen, WebSocket::set_onclose, WebSocket::set_onerror] {
            set(&socket, Some(other.as_ref().unchecked_ref()));
        }
        let wire = Self { socket, state, _keep: (message, other) };
        let opened = poll_fn(|cx| {
            if wire.state.closed.get() {
                Poll::Ready(false)
            } else if wire.state.open.get() {
                Poll::Ready(true)
            } else {
                wire.state.wait(cx)
            }
        });
        if within(PATIENCE, opened).await == Some(true) {
            return Ok(wire);
        }
        Err(match permission().await {
            Permission::Denied => forbidden(),
            _ => Trouble::new(
                "unreachable",
                "No print station answered.",
                "Is it switched on, and in the same network? Its address can change: compare it with the station's screen.",
            ),
        })
    }

    fn send(&self, bytes: &[u8]) -> Result<(), Trouble> {
        self.socket.send_with_u8_array(bytes).map_err(|_| gone())
    }

    /// The next message; `None` when the connection has ended.
    async fn next(&self) -> Option<Vec<u8>> {
        poll_fn(|cx| match self.state.messages.borrow_mut().pop_front() {
            Some(message) => Poll::Ready(Some(message)),
            None if self.state.closed.get() => Poll::Ready(None),
            None => self.state.wait(cx),
        })
        .await
    }
}

impl Drop for Wire {
    fn drop(&mut self) {
        self.socket.set_onmessage(None);
        for unset in [WebSocket::set_onopen, WebSocket::set_onclose, WebSocket::set_onerror] {
            unset(&self.socket, None);
        }
        let _ = self.socket.close();
    }
}

/// A printer that lets this page in, see [`crate::direct`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Direct(pub Door);

struct Answer {
    status: u16,
    value: serde_json::Value,
}

impl Direct {
    /// Looks who is at `address`. `key`: OctoPrint's API key, or Moonraker's if it wants one; else empty.
    ///
    /// The first call brings up the browser's question, like [`Station::pair`].
    pub async fn find(address: &str, key: &str) -> Result<(Self, Printer), Trouble> {
        let (host, given) = place_or(address, 0)?;
        let mut there = None;
        for sort in Sort::ALL {
            let given = [given];
            for port in if given == [0] { sort.ports() } else { &given } {
                let direct = Self(Door { sort, host: host.clone(), port: *port, key: key.trim().into() });
                match direct.look().await {
                    Ok(printer) => return Ok((direct, printer)),
                    // it speaks, but not to us: this is the one
                    Err(t) if t.kind == "key" => return Err(t),
                    Err(_) if there.is_none() && direct.is_there().await => there = Some(sort),
                    Err(_) => {}
                }
            }
        }
        if permission().await == Permission::Denied {
            return Err(forbidden());
        }
        Err(match there {
            // both listen on port 80, so both ways are named there
            Some(_) => {
                let origin = Reflect::get(&js_sys::global(), &"origin".into()).ok().and_then(|o| o.as_string()).unwrap_or_default();
                let ways: Vec<_> = Sort::ALL
                    .iter()
                    .map(|s| format!("{}: {}", if *s == Sort::Klipper { "Klipper" } else { "OctoPrint" }, s.how_to_allow(&origin)))
                    .collect();
                Trouble::new("not_allowed", "Something is there, but it does not let this page in.", ways.join(" "))
            }
            None => Trouble::new(
                "unreachable",
                "Nobody answered at this address.",
                "Check the address, and that the printer is switched on and in the same network.",
            ),
        })
    }

    /// Is there a server at all? The browser does not show its answer, only that there was one.
    async fn is_there(&self) -> bool {
        self.fetch("GET", "/", None, "no-cors").await.is_some()
    }

    async fn fetch(&self, method: &str, path: &str, body: Option<&serde_json::Value>, mode: &str) -> Option<JsValue> {
        let set = |o: &Object, k: &str, v: &JsValue| Reflect::set(o, &k.into(), v).is_ok();
        let (init, headers) = (Object::new(), Object::new());
        let home = matches!(self.0.host.as_str(), "localhost" | "[::1]") || self.0.host.starts_with("127.");
        for (k, v) in [
            ("method", method),
            ("mode", mode),
            ("cache", "no-store"),
            ("credentials", "omit"),
            ("redirect", "error"),
            ("targetAddressSpace", if home { "loopback" } else { "local" }),
        ] {
            set(&init, k, &v.into());
        }
        if mode == "no-cors" {
            set(&init, "redirect", &"follow".into());
        } else if !self.0.key.is_empty() {
            set(&headers, "X-Api-Key", &self.0.key.as_str().into());
        }
        if let Some(body) = body {
            set(&headers, "Content-Type", &"application/json".into());
            set(&init, "body", &body.to_string().into());
        }
        set(&init, "headers", &headers);
        let fetch: Function = Reflect::get(&js_sys::global(), &"fetch".into()).ok()?.dyn_into().ok()?;
        let promise: Promise =
            fetch.call2(&js_sys::global(), &format!("http://{}:{}{path}", self.0.host, self.0.port).into(), &init).ok()?.dyn_into().ok()?;
        // the first one waits for the person's answer to the browser
        within(PATIENCE, JsFuture::from(promise)).await?.ok()
    }

    async fn ask(&self, ask: &Ask) -> Result<Answer, Trouble> {
        let none = || Trouble::new("unreachable", "The printer does not answer.", "Check that it is switched on and in the same network.");
        let response = self.fetch(ask.method, &ask.path, ask.body.as_ref(), "cors").await.ok_or_else(none)?;
        let status = Reflect::get(&response, &"status".into()).ok().and_then(|s| s.as_f64()).unwrap_or(0.0) as u16;
        if matches!(status, 401 | 403) {
            return Err(Trouble::new(
                "key",
                "The printer wants its API key.",
                "It is in the printer's settings, in the part about the API.",
            ));
        }
        let text: Option<Promise> = Reflect::get(&response, &"text".into())
            .ok()
            .and_then(|f| f.dyn_into::<Function>().ok())
            .and_then(|f| f.call0(&response).ok()?.dyn_into().ok());
        let text = match text {
            Some(p) => within(ANSWER, JsFuture::from(p)).await.and_then(Result::ok).and_then(|t| t.as_string()).unwrap_or_default(),
            None => String::new(),
        };
        Ok(Answer { status, value: serde_json::from_str(&text).unwrap_or_default() })
    }

    /// How the printer is doing. Ask every few seconds while somebody looks.
    pub async fn look(&self) -> Result<Printer, Trouble> {
        let mut answers = Vec::new();
        for (i, question) in self.0.sort.questions().iter().enumerate() {
            let answer = self.ask(question).await?;
            // the first has to be right; later ones may be refused, for example while the printer is not connected
            if i == 0 && (answer.status != 200 || !answer.value.is_object()) {
                return Err(odd());
            }
            answers.push(if answer.status == 200 { answer.value } else { serde_json::Value::Null });
        }
        Ok(self.0.sort.read(&answers))
    }

    /// Sends the file, and starts it if `order.start`. `told` hears how much is there, from 0 to 1.
    ///
    /// Only after the person has said that the plate is empty.
    pub async fn print(&self, order: &Order, file: &Blob, told: impl Fn(f64) + 'static) -> Result<Job, Trouble> {
        let now = self.look().await?;
        if order.start && !now.is_free() {
            return Err(Trouble::new(
                "busy",
                format!("{} is still busy.", now.name),
                "Wait until its print is done and the plate is empty.",
            ));
        }
        let failed = |text: &str| Trouble::new("lost", text, "Check the connection, then try again.");
        let name = crate::direct::file_name(&order.name);
        let (path, fields) = self.0.sort.upload(order.start);
        let form = web_sys::FormData::new().map_err(|_| failed("The browser could not send the file."))?;
        for (k, v) in fields {
            let _ = form.append_with_str(k, v);
        }
        let _ = form.append_with_blob_and_filename("file", file, &name);
        // fetch does not tell how far it is
        let send = web_sys::XmlHttpRequest::new().map_err(|_| failed("The browser could not send the file."))?;
        send.open_with_async("POST", &format!("http://{}:{}{path}", self.0.host, self.0.port), true)
            .map_err(|_| failed("The browser could not send the file."))?;
        if !self.0.key.is_empty() {
            let _ = send.set_request_header("X-Api-Key", &self.0.key);
        }
        let progress = Closure::<dyn FnMut(web_sys::ProgressEvent)>::new(move |e: web_sys::ProgressEvent| {
            if e.length_computable() && e.total() > 0.0 {
                told(e.loaded() / e.total());
            }
        });
        if let Ok(upload) = send.upload() {
            upload.set_onprogress(Some(progress.as_ref().unchecked_ref()));
        }
        let (sender, receiver) = oneshot::channel();
        let mut sender = Some(sender);
        let end = Closure::<dyn FnMut()>::new(move || {
            if let Some(s) = sender.take() {
                let _ = s.send(());
            }
        });
        send.set_onloadend(Some(end.as_ref().unchecked_ref()));
        send.send_with_opt_form_data(Some(&form)).map_err(|_| failed("The browser could not send the file."))?;
        // giving up stops the sending
        struct Stop(web_sys::XmlHttpRequest);
        impl Drop for Stop {
            fn drop(&mut self) {
                self.0.set_onloadend(None);
                let _ = self.0.abort();
            }
        }
        let stop = Stop(send);
        let _ = receiver.await;
        let status = stop.0.status().unwrap_or(0);
        let answer: serde_json::Value =
            stop.0.response_text().ok().flatten().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let job = |stage| Job { job: 0, printer: now.id.clone(), name: name.clone(), stage, percent: None, trouble: None };
        match (status, self.0.sort.started(&answer)) {
            (200..=299, Some(true)) => Ok(job(Stage::Started)),
            (200..=299, Some(false)) if !order.start => Ok(job(Stage::Stored)),
            (200..=299, _) => Err(Trouble::new(
                "not_started",
                "The file is on the printer, but the print did not start.",
                "Look at the printer. You can start the file there.",
            )),
            (0, _) => Err(failed("The file did not get to the printer.")),
            (507 | 413, _) => Err(Trouble::new("full", "The printer has no room for the file.", "Delete old files on it, then try again.")),
            (401 | 403, _) => Err(Trouble::new(
                "refused",
                "The printer did not take the file.",
                "It may be printing a file of the same name, or want its API key.",
            )),
            _ => Err(failed("The printer did not take the file.")),
        }
    }

    async fn act(&self, act: Act) -> Result<(), Trouble> {
        match self.ask(&self.0.sort.act(act)).await?.status {
            200..=299 => Ok(()),
            _ => Err(Trouble::new("refused", "The printer did not do it.", "Look at the printer.")),
        }
    }
    pub async fn pause(&self) -> Result<(), Trouble> {
        self.act(Act::Pause).await
    }
    pub async fn resume(&self) -> Result<(), Trouble> {
        self.act(Act::Resume).await
    }
    pub async fn stop(&self) -> Result<(), Trouble> {
        self.act(Act::Stop).await
    }

    /// The parts of the running print, and which of them are left out.
    pub async fn parts(&self) -> Result<(Plate, PartsNow), Trouble> {
        let ask = self.0.sort.parts().ok_or_else(cannot)?;
        let answer = self.ask(&ask).await?;
        if answer.status != 200 { Err(cannot()) } else { Ok(crate::direct::read_parts(&answer.value)) }
    }

    /// Leaves these parts out while the rest goes on. Only after the person has agreed.
    pub async fn skip(&self, wanted: &[String]) -> Result<(), Trouble> {
        // the newest word on what is there and what is out already
        let (plate, now) = self.parts().await?;
        if let Some(trouble) = plate.trouble {
            return Err(trouble);
        }
        let all: Vec<String> = plate.parts.into_iter().map(|p| p.id).collect();
        let fresh = crate::objects::choose(&all, &now.skipped, wanted).map_err(|why| {
            let (kind, text, hint) = why.words();
            Trouble::new(kind, text, hint)
        })?;
        if fresh.is_empty() {
            return Ok(());
        }
        let order = self.0.sort.skip(&fresh).ok_or_else(cannot)?;
        match self.ask(&order).await?.status {
            200..=299 => Ok(()),
            _ => Err(Trouble::new("refused", "The printer did not do it.", "Look at the printer.")),
        }
    }
}

impl Direct {
    /// Whether the printer reports to a Spoolman by itself: the spool, and whether it reaches it.
    pub async fn reports(&self) -> Option<(Option<i64>, bool)> {
        let answer = self.ask(&self.0.sort.reports()?).await.ok()?;
        crate::direct::read_reports(&answer.value).filter(|_| answer.status == 200)
    }

    /// How high the plate is, and how large it is.
    pub async fn mesh(&self, name: Option<&str>) -> Result<(crate::mesh::Mesh, Option<[f64; 4]>), Trouble> {
        let ask = self.0.sort.mesh().ok_or_else(|| Trouble::new("unsupported", "This printer does not measure its plate.", ""))?;
        let answer = self.ask(&ask).await?;
        crate::direct::read_mesh(&answer.value, name)
    }

    /// Tells the printer from which spool of its Spoolman it prints. Before the print starts.
    pub async fn choose_spool(&self, number: Option<i64>) -> Result<(), Trouble> {
        match self.ask(&self.0.sort.choose_spool(number)).await?.status {
            200..=299 => Ok(()),
            _ => Err(Trouble::new("refused", "The printer did not take the spool.", "Look at the printer.")),
        }
    }

    /// Tells the Spoolman behind the printer what is owed, and asks for its list. `kept` is what the page has stored from
    /// before; `keep` stores it and says whether that worked: nothing goes out without it, or it could count twice.
    ///
    /// What was told comes back even when the round broke off; the page writes it down and takes it out with
    /// [`crate::spoolman::heard`].
    pub async fn spools(
        &self,
        owed: Vec<Owed>,
        kept: &mut Vec<Open>,
        keep: impl Fn(&[Open]) -> bool,
    ) -> (Vec<Say>, Result<Round, Trouble>) {
        let owed = owed.into_iter().map(Into::into).collect();
        let mut round = Round::new(owed, kept.clone());
        let mut said = Vec::new();
        while let Some(ask) = round.next() {
            if round.changed() {
                spoolman::keep(kept, &mut round);
                if !keep(kept) {
                    let trouble =
                        Trouble::new("full", "The browser does not keep anything for this page.", "Has private browsing been switched on?");
                    return (said, Err(trouble));
                }
            }
            let answer = match self.ask(&self.0.sort.spoolman(&ask)).await {
                Ok(answer) => answer,
                Err(trouble) => return (said, Err(trouble)),
            };
            let (status, body) = crate::direct::read_spoolman(answer.status, &answer.value);
            let result = round.answer(status, &body);
            if round.changed() {
                spoolman::keep(kept, &mut round);
                // if this fails it is only looked up once more
                keep(kept);
            }
            match result {
                Ok(mut more) => said.append(&mut more),
                Err(why) => {
                    let (kind, text, hint) = why.words();
                    return (said, Err(Trouble::new(kind, text, hint)));
                }
            }
        }
        (said, Ok(round))
    }
}

fn cannot() -> Trouble {
    Trouble::new("unsupported", "This printer cannot leave out a part.", "Look at the screen of the printer.")
}

fn odd() -> Trouble {
    Trouble::new("protocol", "This is no printer the page knows.", "Check the address.")
}

type News_ = Box<dyn Fn(Heard)>;

struct Inner {
    wire: Wire,
    talk: RefCell<Talk>,
    answers: RefCell<HashMap<u64, oneshot::Sender<Outcome>>>,
    news: News_,
    /// how much of which job's file the station has
    taken: Cell<(u64, u64)>,
    moved: RefCell<Option<Waker>>,
    over: Cell<bool>,
}

/// An open conversation with a station. Closes when the last copy is dropped.
#[derive(Clone)]
pub struct Station(Rc<Handle>);

struct Handle(Rc<Inner>);

impl Drop for Handle {
    fn drop(&mut self) {
        self.0.end();
        let _ = self.0.wire.socket.close();
    }
}

impl Inner {
    fn end(&self) {
        self.over.set(true);
        self.answers.borrow_mut().clear();
        if let Some(waker) = self.moved.borrow_mut().take() {
            waker.wake();
        }
    }

    async fn listen(self: Rc<Self>) {
        while !self.over.get() {
            let Some(bytes) = self.wire.next().await else { break };
            let reply = self.talk.borrow_mut().take(&bytes);
            match reply {
                Ok(Some(Reply::To { n, is })) => {
                    let answer = self.answers.borrow_mut().remove(&n);
                    if let Some(answer) = answer {
                        let _ = answer.send(is);
                    }
                }
                Ok(Some(Reply::News(news))) => {
                    if let News::Taken { job, bytes } = &news {
                        self.taken.set((*job, *bytes));
                    }
                    if let News::Job(job) = &news
                        && job.stage.is_end()
                    {
                        // no more pieces of a file that nobody wants
                        self.taken.set((job.job, u64::MAX));
                    }
                    if let Some(waker) = self.moved.borrow_mut().take() {
                        waker.wake();
                    }
                    (self.news)(Heard::News(news));
                }
                Ok(None) => {}
                Err(_) => break,
            }
        }
        if !self.over.get() {
            self.end();
            (self.news)(Heard::Gone);
        }
    }

    async fn ask(&self, what: Request) -> Result<Outcome, Trouble> {
        if self.over.get() {
            return Err(gone());
        }
        let (n, messages) = self.talk.borrow_mut().ask(what)?;
        let (sender, receiver) = oneshot::channel();
        self.answers.borrow_mut().insert(n, sender);
        for m in messages {
            self.wire.send(&m)?;
        }
        match within(ANSWER, receiver).await {
            Some(Ok(Outcome::No(trouble))) => Err(trouble),
            Some(Ok(outcome)) => Ok(outcome),
            Some(Err(_)) => Err(gone()),
            None => Err(Trouble::new("timeout", "The station does not answer.", "Try again.")),
        }
    }
}

impl Station {
    /// Pairs this browser with the code on the station's screen. `label` is how the station lists it.
    pub async fn pair(address: &str, code: &str, label: &str) -> Result<Pass, Trouble> {
        let wire = Wire::connect(address).await?;
        let (mut pair, first) = Pair::new(address, code, label);
        wire.send(&first)?;
        let talk = async {
            loop {
                match pair.take(&wire.next().await.ok_or_else(gone)?)? {
                    Next::Send(bytes) => wire.send(&bytes)?,
                    Next::Done(pass) => return Ok(pass),
                }
            }
        };
        within(ANSWER, talk).await.unwrap_or_else(|| Err(gone()))
    }

    /// Opens the encrypted conversation. `news` hears what the station says by itself, until this station is dropped.
    pub async fn open(pass: &Pass, news: impl Fn(Heard) + 'static) -> Result<(Self, Welcome), Trouble> {
        let wire = Wire::connect(&pass.address).await?;
        let (mut talk, first) = Talk::new(pass)?;
        wire.send(&first)?;
        let opening = async {
            while !talk.is_open() {
                talk.take(&wire.next().await.ok_or_else(gone)?)?;
            }
            Ok(())
        };
        within(ANSWER, opening).await.unwrap_or_else(|| Err(gone()))?;
        let inner = Rc::new(Inner {
            wire,
            talk: RefCell::new(talk),
            answers: RefCell::default(),
            news: Box::new(news),
            taken: Cell::default(),
            moved: RefCell::default(),
            over: Cell::new(false),
        });
        wasm_bindgen_futures::spawn_local(inner.clone().listen());
        let station = Self(Rc::new(Handle(inner)));
        match station.0.0.ask(Request::Hello).await? {
            Outcome::Welcome(welcome) => Ok((station, welcome)),
            _ => Err(Refusal::Version.into()),
        }
    }

    /// Sends the file and returns once the station has all of it. `order.size` is set here. What happens then (looking at
    /// it, sending it to the printer, starting) comes as [`News::Job`]. Dropping the future cancels the job.
    ///
    /// Only after the person has said that the plate is empty.
    pub async fn print(&self, mut order: Order, file: &Blob) -> Result<Job, Trouble> {
        let inner = &self.0.0;
        order.size = file.size() as u64;
        let size = order.size;
        let Outcome::Job(mut job) = inner.ask(Request::Print(order)).await? else { return Err(Refusal::Version.into()) };
        let mut guard = Guard(Some((self.clone(), job.job)));
        inner.taken.set((job.job, 0));
        let broken = || Trouble::new("file", "The browser could not read the print file.", "Slice again, then print.");
        let mut at = 0;
        while at < size {
            let end = (at as f64 + READ).min(size as f64);
            let part = file.slice_with_f64_and_f64(at as f64, end).map_err(|_| broken())?;
            let bytes = JsFuture::from(part.array_buffer()).await.ok().and_then(|b| b.dyn_into::<ArrayBuffer>().ok()).ok_or_else(broken)?;
            let bytes = Uint8Array::new(&bytes).to_vec();
            if bytes.len() as f64 != end - at as f64 {
                return Err(broken());
            }
            for piece in bytes.chunks(Talk::PIECE) {
                self.room(job.job, at).await?;
                if inner.taken.get().1 == u64::MAX {
                    guard.0 = None;
                    return Ok(job); // ended meanwhile; the news said why
                }
                let sealed = inner.talk.borrow_mut().piece(piece)?;
                inner.wire.send(&sealed)?;
                at += piece.len() as u64;
            }
        }
        // the last word about it
        poll_fn(|cx| {
            if inner.over.get() || inner.taken.get().1 >= size {
                return Poll::Ready(());
            }
            *inner.moved.borrow_mut() = Some(cx.waker().clone());
            Poll::Pending
        })
        .await;
        if inner.over.get() {
            return Err(gone());
        }
        guard.0 = None;
        job.stage = Stage::Checking;
        Ok(job)
    }

    /// Waits until the station has caught up.
    async fn room(&self, job: u64, sent: u64) -> Result<(), Trouble> {
        let inner = &self.0.0;
        loop {
            let (of, taken) = inner.taken.get();
            if inner.over.get() {
                return Err(gone());
            }
            if of != job || taken == u64::MAX || sent.saturating_sub(taken) < WINDOW && inner.wire.socket.buffered_amount() < BUFFER {
                return Ok(());
            }
            let moved = poll_fn(|cx| {
                if inner.over.get() || inner.taken.get() != (of, taken) {
                    return Poll::Ready(());
                }
                *inner.moved.borrow_mut() = Some(cx.waker().clone());
                Poll::Pending
            });
            within(50, moved).await;
        }
    }

    /// Gives up a file that is on its way. A print that has begun is stopped with [`Station::stop`].
    pub async fn cancel(&self, job: u64) -> Result<(), Trouble> {
        self.0.0.ask(Request::Cancel { job }).await.map(drop)
    }
    pub async fn pause(&self, printer: &str) -> Result<(), Trouble> {
        self.0.0.ask(Request::Pause { printer: printer.into() }).await.map(drop)
    }
    pub async fn resume(&self, printer: &str) -> Result<(), Trouble> {
        self.0.0.ask(Request::Resume { printer: printer.into() }).await.map(drop)
    }
    pub async fn stop(&self, printer: &str) -> Result<(), Trouble> {
        self.0.0.ask(Request::Stop { printer: printer.into() }).await.map(drop)
    }
    /// Asks for the parts of the print this browser started; they come as [`News::Plate`].
    pub async fn parts(&self, printer: &str) -> Result<(), Trouble> {
        self.0.0.ask(Request::Parts { printer: printer.into() }).await.map(drop)
    }
    /// Leaves these parts out. The printer's word comes as [`News::Skipped`]. Only after the person has agreed.
    pub async fn skip(&self, printer: &str, parts: Vec<String>) -> Result<(), Trouble> {
        self.0.0.ask(Request::Skip { printer: printer.into(), parts }).await.map(drop)
    }
    /// What waits on the station; from then on [`News::Queue`] tells every change.
    pub async fn queue(&self) -> Result<Queue, Trouble> {
        match self.0.0.ask(Request::Queue).await? {
            Outcome::Queue(queue) => Ok(queue),
            _ => Err(Refusal::Version.into()),
        }
    }
    /// Starts one that waits. Only after the person has said that the plate is empty. The rest comes as [`News::Job`].
    pub async fn start(&self, start: Start) -> Result<Job, Trouble> {
        match self.0.0.ask(Request::Start(start)).await? {
            Outcome::Job(job) => Ok(job),
            _ => Err(Refusal::Version.into()),
        }
    }
    pub async fn move_to(&self, id: &str, to: usize) -> Result<(), Trouble> {
        self.0.0.ask(Request::Move { id: id.into(), to }).await.map(drop)
    }
    pub async fn remove(&self, id: &str) -> Result<(), Trouble> {
        self.0.0.ask(Request::Remove { id: id.into() }).await.map(drop)
    }
    /// It starts by itself then. Only after the person has said that the plate is empty and stays so.
    pub async fn set_time(&self, id: &str, at: Option<i64>, with: Option<Start>) -> Result<(), Trouble> {
        self.0.0.ask(Request::Time { id: id.into(), at, with }).await.map(drop)
    }
    /// What lies on the printer; comes as [`News::Records`]. Only for one with [`Printer::hands`]: an older station ends the connection when it is
    /// asked something it does not know.
    pub async fn records(&self, printer: &str) -> Result<(), Trouble> {
        self.0.0.ask(Request::Records { printer: printer.into() }).await.map(drop)
    }
    /// How high the plate is; comes as [`News::Mesh`].
    pub async fn mesh(&self, printer: &str, name: Option<String>) -> Result<(), Trouble> {
        self.0.0.ask(Request::Mesh { printer: printer.into(), name }).await.map(drop)
    }
    /// The greeting of a player for the camera; the answer comes as [`News::Camera`]. Only for printers that tell [`Printer::camera`]: an
    /// older station ends the connection when it is asked something it does not know.
    pub async fn camera(&self, printer: &str, sdp: String) -> Result<(), Trouble> {
        self.0.0.ask(Request::Camera { printer: printer.into(), sdp }).await.map(drop)
    }
    pub async fn light(&self, printer: &str, on: bool) -> Result<(), Trouble> {
        self.0.0.ask(Request::Light { printer: printer.into(), on }).await.map(drop)
    }
    /// Something a person does to the printer by hand; the answer comes as [`News::Hand`]. Only for a printer that tells [`Printer::hands`].
    /// `at`: the two clocks of the page, see [`Request::Hand`].
    pub async fn hand(&self, printer: &str, order: serde_json::Value, at: [f64; 2]) -> Result<(), Trouble> {
        self.0.0.ask(Request::Hand { printer: printer.into(), order, at: Some(at) }).await.map(drop)
    }
    /// Which spool hangs in a slot; the answer comes as [`News::Filled`]. Only for a printer that can `fill`.
    pub async fn fill(&self, printer: &str, slot: &str, what: Fill) -> Result<(), Trouble> {
        self.0.0.ask(Request::Fill { printer: printer.into(), slot: slot.into(), what }).await.map(drop)
    }
    /// This browser's prints; from then on [`News::Print`] tells every change.
    pub async fn prints(&self) -> Result<Vec<Print>, Trouble> {
        match self.0.0.ask(Request::Prints).await? {
            Outcome::Prints(prints) => Ok(prints),
            _ => Err(Refusal::Version.into()),
        }
    }
    /// Tells the station's Spoolman what is owed and asks for its list, which comes as [`News::Spools`].
    pub async fn spools(&self, owed: Vec<Owed>, fresh: bool) -> Result<(), Trouble> {
        self.0.0.ask(Request::Spools { owed, fresh }).await.map(drop)
    }
    /// The page has written it down.
    pub async fn heard(&self, spool: &str, grams: f64) -> Result<(), Trouble> {
        self.0.0.ask(Request::Heard { spool: spool.into(), grams }).await.map(drop)
    }
    /// The station forgets this browser. The page deletes its pass, too.
    pub async fn forget(&self) -> Result<(), Trouble> {
        self.0.0.ask(Request::Forget).await.map(drop)
    }
}

/// Cancels a job whose file did not get there.
struct Guard(Option<(Station, u64)>);
impl Drop for Guard {
    fn drop(&mut self) {
        if let Some((station, job)) = self.0.take() {
            wasm_bindgen_futures::spawn_local(async move {
                let _ = station.cancel(job).await;
            });
        }
    }
}
