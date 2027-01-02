//! Keeps one printer connected: opens the connection, watches it, opens it again when it breaks, and passes orders on.
//!
//! Each session has one thread, which is the only one that touches the connection.

use crate::camera::Camera;
use crate::error::{Error, Kind, Result};
use crate::family::{self, Layout, Link, Stopper, Uploader};
use crate::fill::Entry;
use crate::model::{Action, Family, Info, Status, Target};
use crate::net::Net;
use crate::spoolman::Ask;
use serde_json::Value;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

/// How the connection is.
#[derive(Clone, Debug, PartialEq)]
pub enum LinkState {
    Connecting,
    Online,
    /// Broken. Tried again after this pause.
    Waiting {
        error: Error,
        pause: Duration,
    },
    /// A person has to do something first; [`Session::wake`] tries again.
    Refused {
        error: Error,
    },
    /// Put to sleep while nobody looks.
    Asleep,
}

impl LinkState {
    pub fn name(&self) -> &'static str {
        match self {
            LinkState::Connecting => "connecting",
            LinkState::Online => "online",
            LinkState::Waiting { .. } => "waiting",
            LinkState::Refused { .. } => "refused",
            LinkState::Asleep => "asleep",
        }
    }
}

/// What a session has to tell.
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    Link(LinkState, Info),
    /// Boxed because it is much larger than the rest.
    Status(Box<Status>),
}

pub type Tell = Box<dyn Fn(News) + Send>;
/// Opens a connection; tests bring their own.
pub type Opener = Box<dyn Fn(&Target, &Net) -> Result<Box<dyn Link>> + Send>;

/// Everything known right now.
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub link: LinkState,
    pub info: Info,
    pub status: Status,
}

type Done<T> = Box<dyn FnOnce(Result<T>) + Send>;

/// How an emergency stop goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Halt {
    /// It is on its way.
    Sent,
    /// The printer has said so.
    Stopped,
    /// No word from the printer yet. It is sent on and on, but a person has to do something now.
    Silent,
}

impl Halt {
    pub fn name(self) -> &'static str {
        match self {
            Self::Sent => "sent",
            Self::Stopped => "stopped",
            Self::Silent => "silent",
        }
    }
}

/// When an order was given, and how many emergency stops there had been by then.
#[derive(Clone, Copy)]
struct Given {
    at: Instant,
    stops: u64,
}

/// Somebody who touches a button looks at the printer now. What had to wait behind another order for longer than this comes as a surprise.
const STALE: Duration = Duration::from_secs(2);
/// So long an emergency stop is repeated, and after so long without an answer it is said.
const INSIST: Duration = Duration::from_secs(60);
const SILENT: Duration = Duration::from_secs(5);

enum Order {
    Act(Action, Given, Done<()>),
    Assured,
    Uploader(Net, Done<Box<dyn Uploader>>),
    Camera(Net, Done<Camera>),
    Parts(Net, Done<Layout>),
    Spoolman(Ask, Done<(u16, Value)>),
    Mesh(Done<Value>),
    Records(Done<crate::records::Records>),
    Filaments(Done<Vec<Entry>>),
    Wake,
    Sleep,
    Quit,
}

impl Order {
    fn refuse(self, error: Error) {
        match self {
            Order::Act(_, _, done) => done(Err(error)),
            Order::Uploader(_, done) => done(Err(error)),
            Order::Camera(_, done) => done(Err(error)),
            Order::Parts(_, done) => done(Err(error)),
            Order::Spoolman(_, done) => done(Err(error)),
            Order::Mesh(done) => done(Err(error)),
            Order::Records(done) => done(Err(error)),
            Order::Filaments(done) => done(Err(error)),
            Order::Assured | Order::Wake | Order::Sleep | Order::Quit => {}
        }
    }
}

/// The handle to one session. Dropping it ends the session.
pub struct Session {
    pub target: Target,
    pub net: Net,
    orders: Sender<Order>,
    known: Arc<Mutex<Snapshot>>,
    stopper: Arc<Mutex<Option<Arc<dyn Stopper>>>>,
    /// How often everything was stopped: what was ordered before that is thrown away.
    stops: Arc<AtomicU64>,
}

fn lock(known: &Mutex<Snapshot>) -> MutexGuard<'_, Snapshot> {
    known.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Session {
    pub fn start(target: Target, net: Net, tell: Tell) -> Result<Self> {
        Self::start_with(target, net, tell, Box::new(family::open))
    }

    pub fn start_with(target: Target, net: Net, tell: Tell, open: Opener) -> Result<Self> {
        let (orders, inbox) = channel();
        let known = Arc::new(Mutex::new(Snapshot { link: LinkState::Connecting, info: Info::default(), status: Status::default() }));
        let (stopper, stops) = (Arc::default(), Arc::new(AtomicU64::new(0)));
        let keeper = Keeper {
            target: target.clone(),
            net: net.clone(),
            tell,
            open,
            inbox,
            known: known.clone(),
            sent: None,
            told: Instant::now(),
            stopper: Arc::clone(&stopper),
            stops: stops.clone(),
        };
        thread::Builder::new()
            .name("printer".into())
            .spawn(move || keeper.run())
            .map_err(|e| Error::new(Kind::Internal).detail(e.to_string()))?;
        Ok(Self { target, net, orders, known, stopper, stops })
    }

    pub fn snapshot(&self) -> Snapshot {
        lock(&self.known).clone()
    }

    fn send(&self, order: Order) {
        if let Err(lost) = self.orders.send(order) {
            lost.0.refuse(Error::new(Kind::Canceled));
        }
    }

    fn given(&self) -> Given {
        Given { at: Instant::now(), stops: self.stops.load(Ordering::SeqCst) }
    }

    /// `done` is called from the thread of the session, or at once if that has ended.
    pub fn act(&self, action: Action, done: impl FnOnce(Result<()>) + Send + 'static) {
        self.send(Order::Act(action, self.given(), Box::new(done)));
    }

    /// Stops everything at once. Waits for nothing: it does not go through the thread of the session, throws away what still waits there, and is
    /// repeated until the printer has answered.
    pub fn emergency(&self, tell: impl Fn(Halt) + Send + 'static) -> Result<()> {
        let stopper = self.stopper.lock().unwrap_or_else(PoisonError::into_inner).clone().ok_or_else(|| {
            Error::new(Kind::Unsupported).say("OneSlicer can't stop this printer at once.").hint("Switch it off at the printer.")
        })?;
        self.stops.fetch_add(1, Ordering::SeqCst);
        // whoever waits hears after a few seconds that there is no answer, also while a try is still under way
        let tell = Arc::new(Mutex::new((tell, false)));
        let heard = tell.clone();
        fn say<F: Fn(Halt)>(tell: &Mutex<(F, bool)>, halt: Halt) {
            let mut tell = tell.lock().unwrap_or_else(PoisonError::into_inner);
            if !tell.1 {
                tell.1 = halt == Halt::Stopped;
                (tell.0)(halt);
            }
        }
        say(&tell, Halt::Sent);
        let spawn = |work: Box<dyn FnOnce() + Send>| {
            thread::Builder::new().name("stop".into()).spawn(work).map(drop).map_err(|e| Error::new(Kind::Internal).detail(e.to_string()))
        };
        spawn(Box::new(move || {
            let begun = Instant::now();
            while begun.elapsed() < INSIST {
                if guarded(|| stopper.stop()).unwrap_or(false) {
                    return say(&tell, Halt::Stopped);
                }
                thread::sleep(Duration::from_millis(200));
            }
        }))?;
        spawn(Box::new(move || {
            thread::sleep(SILENT);
            say(&heard, Halt::Silent);
        }))
    }

    /// A person says that nothing is printed there; comes before the order that needs this word.
    pub fn assured(&self) {
        self.send(Order::Assured);
    }

    /// Like [`act`](Self::act), but waits for the result.
    pub fn act_now(&self, action: Action) -> Result<()> {
        let given = self.given();
        self.wait(|done| Order::Act(action, given, done))
    }

    /// `net` belongs to the upload and may be stopped without touching the session.
    pub fn uploader(&self, net: Net) -> Result<Box<dyn Uploader>> {
        self.wait(|done| Order::Uploader(net, done))
    }

    pub fn camera(&self, net: Net) -> Result<Camera> {
        self.wait(|done| Order::Camera(net, done))
    }

    /// Must not be called from the thread of the session: fetching may take a while.
    pub fn parts(&self, net: Net) -> Result<crate::parts::Plan> {
        match self.wait(|done| Order::Parts(net, done))? {
            Layout::Known(plan) => Ok(plan),
            Layout::Fetch(fetch) => fetch(),
        }
        .map_err(|e| self.target.secrets().error(e))
    }

    /// Asks the Spoolman that this printer reports to.
    pub fn spoolman(&self, ask: Ask) -> Result<(u16, Value)> {
        self.wait(|done| Order::Spoolman(ask, done))
    }

    /// How high the plate is: Klipper's own object `bed_mesh`.
    pub fn mesh(&self) -> Result<Value> {
        self.wait(Order::Mesh)
    }

    /// Its files, the prints it remembers, and their films.
    pub fn records(&self) -> Result<crate::records::Records> {
        self.wait(Order::Records)
    }

    /// The filaments the printer knows.
    pub fn filaments(&self) -> Result<Vec<Entry>> {
        self.wait(Order::Filaments)
    }

    fn wait<T: Send + 'static>(&self, order: impl FnOnce(Done<T>) -> Order) -> Result<T> {
        let (tell, told) = channel();
        self.send(order(Box::new(move |result| drop(tell.send(result)))));
        // the sender is dropped without a word only if the session dies
        told.recv().unwrap_or_else(|_| Err(Error::new(Kind::Canceled)))
    }

    /// Waits until the printer is connected; an error when a person has to help, or after `time`.
    pub fn online(&self, net: &Net, time: Duration) -> Result<Snapshot> {
        let end = Instant::now() + time;
        loop {
            let now = self.snapshot();
            match now.link {
                LinkState::Online => return Ok(now),
                LinkState::Refused { error } => return Err(error),
                LinkState::Waiting { error, .. } if Instant::now() > end => return Err(error),
                _ if Instant::now() > end => return Err(Error::new(Kind::Unreachable)),
                _ => net.stop.wait(Duration::from_millis(50))?,
            }
        }
    }

    /// Tries at once instead of waiting, and makes sure that the connection is alive (after a change of the network).
    pub fn wake(&self) {
        {
            // whoever asks right after this must not get the old answer
            let mut known = lock(&self.known);
            if known.link != LinkState::Online {
                known.link = LinkState::Connecting;
            }
        }
        self.send(Order::Wake);
    }

    /// Hangs up until [`wake`](Self::wake).
    pub fn sleep(&self) {
        self.send(Order::Sleep);
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.orders.send(Order::Quit);
        self.net.stop.stop();
    }
}

/// Why the watch over a connection ended.
enum End {
    Broken(Error),
    Again,
    Asleep,
    Quit,
}

struct Keeper {
    target: Target,
    net: Net,
    tell: Tell,
    open: Opener,
    inbox: Receiver<Order>,
    known: Arc<Mutex<Snapshot>>,
    sent: Option<Status>,
    told: Instant,
    stopper: Arc<Mutex<Option<Arc<dyn Stopper>>>>,
    stops: Arc<AtomicU64>,
}

impl Keeper {
    fn run(mut self) {
        let mut pause = self.net.limits.retry;
        loop {
            self.link(LinkState::Connecting);
            let result = guarded(|| (self.open)(&self.target, &self.net));
            let end = match result {
                Ok(mut link) => {
                    self.learn(link.as_ref());
                    *self.stopper.lock().unwrap_or_else(PoisonError::into_inner) = link.stopper();
                    // whoever hears "online" may look at the status right away
                    lock(&self.known).status = self.offered(link.status());
                    self.link(LinkState::Online);
                    self.sent = None;
                    self.report(link.status(), true);
                    let since = Instant::now();
                    let end = guarded(|| Ok(self.watch(link.as_mut()))).unwrap_or_else(End::Broken);
                    // a printer that stayed for a while gets a quick new try
                    if since.elapsed() > Duration::from_secs(20) {
                        pause = self.net.limits.retry;
                    }
                    if !matches!(end, End::Broken(_)) {
                        let _ = guarded(|| {
                            link.close();
                            Ok(())
                        });
                    }
                    end
                }
                Err(error) => End::Broken(error),
            };
            let next = match end {
                End::Quit => return,
                End::Again => continue,
                End::Asleep => self.idle(LinkState::Asleep, None),
                End::Broken(error) if self.net.stop.is_stopped() || error.kind == Kind::Canceled => return,
                End::Broken(error) => {
                    let error = self.target.secrets().error(error);
                    // A cable is only opened when a person wants it: most boards restart with that, and somebody else's print
                    // may run from the card.
                    if error.needs_person() || self.target.family == Family::Usb {
                        self.idle(LinkState::Refused { error }, None)
                    } else {
                        // some difference, so that several printers do not all try at the same moment
                        let shake = u32::from(crate::net::random::<1>()[0]);
                        let time = pause + pause * shake / 1024;
                        pause = (pause * 2).min(self.net.limits.retry_max);
                        self.idle(LinkState::Waiting { error, pause: time }, Some(time))
                    }
                }
            };
            match next {
                End::Quit => return,
                End::Again => pause = self.net.limits.retry,
                _ => {}
            }
        }
    }

    /// Between two connections: answers orders with the reason until it is time for a new try.
    fn idle(&mut self, state: LinkState, time: Option<Duration>) -> End {
        let reason = match &state {
            LinkState::Waiting { error, .. } | LinkState::Refused { error } => error.clone(),
            _ => Error::new(Kind::Unreachable).say("The connection to the printer is resting."),
        };
        let mut asleep = state == LinkState::Asleep;
        let fixed = self.target.family == Family::Usb && matches!(state, LinkState::Refused { .. });
        self.link(state.clone());
        let end = time.map(|time| Instant::now() + time);
        loop {
            let order = match end.filter(|_| !asleep) {
                Some(end) => match self.inbox.recv_timeout(end.saturating_duration_since(Instant::now())) {
                    Ok(order) => order,
                    Err(RecvTimeoutError::Timeout) => return End::Broken(reason),
                    Err(RecvTimeoutError::Disconnected) => return End::Quit,
                },
                None => match self.inbox.recv() {
                    Ok(order) => order,
                    Err(_) => return End::Quit,
                },
            };
            match order {
                Order::Quit => return End::Quit,
                Order::Sleep if fixed => {}
                Order::Wake if fixed => self.link(state.clone()),
                Order::Wake => return End::Again,
                Order::Sleep if asleep => {}
                Order::Sleep => {
                    asleep = true;
                    self.link(LinkState::Asleep);
                }
                order => order.refuse(reason.clone()),
            }
        }
    }

    fn watch(&mut self, link: &mut dyn Link) -> End {
        let mut clock = Clock::now();
        loop {
            if self.net.stop.is_stopped() {
                return End::Quit;
            }
            // the device was asleep: nothing on the old connection can be trusted any more
            if clock.jumped() && !link.stays() {
                return End::Again;
            }
            let rest = match link.step() {
                Ok(rest) => rest,
                Err(error) => return End::Broken(error),
            };
            self.learn(link);
            self.report(link.status(), false);
            let until = Instant::now() + rest;
            loop {
                let left = until.saturating_duration_since(Instant::now());
                let order = if left.is_zero() { self.inbox.try_recv().ok() } else { self.inbox.recv_timeout(left).ok() };
                let Some(order) = order else { break };
                match order {
                    Order::Quit => return End::Quit,
                    Order::Wake | Order::Sleep if link.stays() => {}
                    Order::Wake => return End::Again,
                    Order::Sleep => return End::Asleep,
                    Order::Assured => link.assured(),
                    Order::Act(action, given, done) => {
                        let result = if given.stops != self.stops.load(Ordering::SeqCst) {
                            Err(Error::new(Kind::Canceled).say("Everything was stopped before this order.").hint(""))
                        } else if given.at.elapsed() > STALE && crate::hands::startles(&action) {
                            Err(Error::new(Kind::Busy).say("This had to wait too long behind another order, so it was left out.").hint("Touch it again."))
                        } else if action.needs().is_some_and(|can| !self.offered(link.status()).able(can)) {
                            // not "it can't" when it only can't right now
                            let state = link.status().state;
                            let hands = matches!(action, Action::Move { .. } | Action::Home { .. }) && (state.has_job() || state == crate::model::State::Busy);
                            Err(if hands { crate::hands::busy() } else { not_now(link.status()) })
                        } else {
                            guarded(|| link.act(&careful(action, link.status())?))
                        };
                        self.learn(link);
                        self.report(link.status(), true);
                        // orders fail for many reasons; only some of them mean that the connection is gone
                        let over =
                            result.as_ref().err().filter(|e| matches!(e.kind, Kind::Lost | Kind::Unreachable | Kind::Internal)).cloned();
                        done(result.map_err(|e| self.target.secrets().error(e)));
                        if let Some(error) = over {
                            return End::Broken(error);
                        }
                    }
                    Order::Uploader(net, done) => done(link.uploader(net).map_err(|e| self.target.secrets().error(e))),
                    Order::Camera(net, done) => done(link.camera(net).map_err(|e| self.target.secrets().error(e))),
                    Order::Spoolman(ask, done) => {
                        let result = guarded(|| link.spoolman(&ask));
                        let over = result.as_ref().err().filter(|e| matches!(e.kind, Kind::Lost | Kind::Unreachable)).cloned();
                        done(result.map_err(|e| self.target.secrets().error(e)));
                        if let Some(error) = over {
                            return End::Broken(error);
                        }
                    }
                    Order::Mesh(done) => {
                        let result = guarded(|| link.mesh());
                        let over = result.as_ref().err().filter(|e| matches!(e.kind, Kind::Lost | Kind::Unreachable)).cloned();
                        done(result.map_err(|e| self.target.secrets().error(e)));
                        if let Some(error) = over {
                            return End::Broken(error);
                        }
                    }
                    Order::Records(done) => {
                        let result = guarded(|| link.records());
                        let over = result.as_ref().err().filter(|e| matches!(e.kind, Kind::Lost | Kind::Unreachable)).cloned();
                        done(result.map_err(|e| self.target.secrets().error(e)));
                        if let Some(error) = over {
                            return End::Broken(error);
                        }
                    }
                    Order::Filaments(done) => {
                        let result = guarded(|| link.filaments());
                        let over = result.as_ref().err().filter(|e| matches!(e.kind, Kind::Lost | Kind::Unreachable)).cloned();
                        done(result.map_err(|e| self.target.secrets().error(e)));
                        if let Some(error) = over {
                            return End::Broken(error);
                        }
                    }
                    Order::Parts(net, done) => {
                        let result = guarded(|| link.parts(net));
                        self.report(link.status(), true);
                        let over = result.as_ref().err().filter(|e| matches!(e.kind, Kind::Lost | Kind::Unreachable)).cloned();
                        done(result.map_err(|e| self.target.secrets().error(e)));
                        if let Some(error) = over {
                            return End::Broken(error);
                        }
                    }
                }
            }
        }
    }

    fn learn(&mut self, link: &dyn Link) {
        let changed = {
            let mut known = lock(&self.known);
            let changed = known.info != *link.info();
            if changed {
                known.info = link.info().clone();
            }
            changed && known.link == LinkState::Online
        };
        if changed {
            self.link(LinkState::Online);
        }
    }

    fn link(&self, state: LinkState) {
        let info = {
            let mut known = lock(&self.known);
            known.link = state.clone();
            known.info.clone()
        };
        (self.tell)(News::Link(state, info));
    }

    /// What is switched off for now is not offered, see `hands.rs`.
    fn offered(&self, status: &Status) -> Status {
        let mut out = status.clone();
        out.can.retain(|can| crate::hands::there(*can, self.target.family, crate::hands::BY_HAND));
        out
    }

    /// Tells about a new state at once, and about new numbers about twice a second.
    fn report(&mut self, status: &Status, now: bool) {
        let status = &self.offered(status);
        if self.sent.as_ref() == Some(status) {
            return;
        }
        let large = self.sent.as_ref().is_none_or(|old| {
            let name = |s: &Status| s.job.as_ref().map(|j| j.file.clone());
            (old.state, &old.stage, name(old), &old.problems) != (status.state, &status.stage, name(status), &status.problems)
        });
        if now || large || self.told.elapsed() > Duration::from_millis(500) {
            lock(&self.known).status = status.clone();
            self.sent = Some(status.clone());
            self.told = Instant::now();
            (self.tell)(News::Status(Box::new(status.clone())));
        }
    }
}

/// The rules for what a person does by hand, the same for every printer: see `hands.rs`.
fn careful(action: Action, status: &Status) -> Result<Action> {
    use crate::hands;
    Ok(match action {
        Action::Move { axis: 'E', .. } | Action::Home { .. } => {
            hands::free(status.state)?;
            action
        }
        Action::Move { axis, mm, own } => {
            let axes = status.axes.clone().unwrap_or_default();
            Action::Move { axis, mm: hands::step(&axes, status.state, axis, mm, own)?, own }
        }
        // the print has its own heat; its parts come loose or the nozzle clogs when somebody changes it from far away
        Action::Nozzle { degrees, .. } | Action::Bed { degrees } | Action::Chamber { degrees } => {
            if degrees > 0.0 {
                hands::free(status.state).map_err(|e| if status.state.has_job() { hands::sliced_heat() } else { e })?;
            } else {
                hands::may_cool(status.state)?;
            }
            let (heat, usual) = match &action {
                Action::Nozzle { index, .. } => (status.nozzles.get(*index), hands::HOT[0]),
                Action::Bed { .. } => (status.bed.as_ref(), hands::HOT[1]),
                _ => (status.chamber.as_ref(), hands::HOT[2]),
            };
            hands::hot(degrees, heat.and_then(|h| h.max), usual)?;
            action
        }
        Action::Line { text } => {
            hands::beside_a_print(&text, status.state)?;
            if !status.state.has_job() && hands::needs_it_alone(&action_line(&text)) {
                hands::free(status.state)?;
            }
            Action::Line { text }
        }
        // without a print nobody sees what it does, and the nozzle may stand on the plate
        Action::Offset { .. } if !status.state.has_job() => {
            return Err(Error::new(Kind::Busy).say("This is for a print that runs.").hint("The height is tuned while the first layer is printed."));
        }
        Action::Offset { mm } => {
            hands::nudge(status.tune.offset.unwrap_or(0.0), mm)?;
            action
        }
        other => other,
    })
}

fn action_line(text: &str) -> Action {
    Action::Line { text: text.to_owned() }
}

/// The printer cannot do this in its present state, or never.
fn not_now(status: &Status) -> Error {
    match status.problems.first() {
        Some(problem) if problem.code == "developer-mode" => Error::new(Kind::Locked).say(problem.text.clone()).hint(""),
        Some(problem) if status.state == crate::model::State::Offline => Error::new(Kind::Busy).say(problem.text.clone()).hint(""),
        _ => Error::new(Kind::Unsupported),
    }
}

/// A fault in our code must not take the app down, and must not leave anybody waiting.
fn guarded<T>(work: impl FnOnce() -> Result<T>) -> Result<T> {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|fault| {
        let words = fault.downcast_ref::<&str>().map(|s| (*s).to_owned()).or_else(|| fault.downcast_ref::<String>().cloned());
        Err(Error::new(Kind::Internal).detail(words.unwrap_or_default()))
    })
}

/// Notices when the device slept: one clock stands still then, the other goes on.
struct Clock {
    awake: Instant,
    all: SystemTime,
}

impl Clock {
    fn now() -> Self {
        Self { awake: Instant::now(), all: SystemTime::now() }
    }

    fn jumped(&mut self) -> bool {
        let last = std::mem::replace(self, Self::now());
        let all = self.all.duration_since(last.all).unwrap_or_default();
        all > self.awake.duration_since(last.awake) + Duration::from_secs(20)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Can, Family, State};
    use crate::net::url::Place;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Toy {
        info: Info,
        status: Status,
        steps: Vec<Result<State>>,
    }

    impl Link for Toy {
        fn info(&self) -> &Info {
            &self.info
        }
        fn status(&self) -> &Status {
            &self.status
        }
        fn step(&mut self) -> Result<Duration> {
            if self.steps.is_empty() {
                return Ok(Duration::from_millis(20));
            }
            self.status.state = self.steps.remove(0)?;
            Ok(Duration::ZERO)
        }
        fn act(&mut self, action: &Action) -> Result<()> {
            match action {
                Action::Pause => Err(Error::new(Kind::Refused).detail("the code is hunter22")),
                Action::Stop => panic!("a fault"),
                _ => Ok(()),
            }
        }
        fn uploader(&self, _: Net) -> Result<Box<dyn Uploader>> {
            Err(Error::new(Kind::Unsupported))
        }
        fn camera(&mut self, _: Net) -> Result<Camera> {
            Err(Error::new(Kind::Unsupported))
        }
    }

    fn target() -> Target {
        let login = crate::model::Login { code: crate::secret::Secret::new("hunter22"), ..Default::default() };
        Target {
            id: "t".into(),
            family: Family::Bambu,
            address: Place::parse("127.0.0.1").unwrap(),
            login,
            unit: String::new(),
            ports: Default::default(),
        }
    }

    fn net() -> Net {
        let mut net = Net::new("t", Default::default(), Default::default());
        net.limits.retry = Duration::from_millis(20);
        net.limits.retry_max = Duration::from_millis(60);
        net
    }

    type Log = Arc<Mutex<Vec<String>>>;

    fn start(plans: Vec<Result<Vec<Result<State>>>>) -> (Session, Log, Arc<AtomicUsize>) {
        let log = Log::default();
        let count = Arc::new(AtomicUsize::new(0));
        let plans = Mutex::new(plans);
        let (heard, opened) = (log.clone(), count.clone());
        let tell = Box::new(move |news| {
            heard.lock().unwrap().push(match news {
                News::Link(state, _) => state.name().to_owned(),
                News::Status(status) => format!("={}", status.state.name()),
            });
        });
        let open = Box::new(move |_: &Target, _: &Net| {
            opened.fetch_add(1, Ordering::SeqCst);
            let mut plans = plans.lock().unwrap();
            let steps = if plans.is_empty() { Ok(vec![]) } else { plans.remove(0) }?;
            let status = Status { can: vec![Can::Pause, Can::Stop, Can::Bed], ..Status::default() };
            Ok(Box::new(Toy { info: Info::default(), status, steps }) as Box<dyn Link>)
        });
        (Session::start_with(target(), net(), tell, open).unwrap(), log, count)
    }

    fn until(what: &str, done: impl Fn() -> bool) {
        let end = Instant::now() + Duration::from_secs(10);
        while !done() {
            assert!(Instant::now() < end, "waited in vain: {what}");
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn comes_back_after_errors() {
        let lost = || Error::new(Kind::Lost);
        let (session, log, count) = start(vec![
            Err(Error::new(Kind::Unreachable)),
            Ok(vec![Ok(State::Idle), Ok(State::Printing), Err(lost())]),
            Ok(vec![Ok(State::Paused)]),
        ]);
        until("the third connection", || session.snapshot().status.state == State::Paused);
        assert_eq!(count.load(Ordering::SeqCst), 3);
        let log = log.lock().unwrap().join(" ");
        assert_eq!(log, "connecting waiting connecting online =unknown =idle =printing waiting connecting online =unknown =paused");
    }

    #[test]
    fn waits_for_a_person_and_answers_meanwhile() {
        let (session, _, count) = start(vec![Err(Error::new(Kind::Secret).detail("hunter22 is wrong"))]);
        until("refused", || session.snapshot().link.name() == "refused");
        let error = session.act_now(Action::Refresh).unwrap_err();
        assert_eq!((error.kind, error.detail.as_str()), (Kind::Secret, "*** is wrong"));
        assert_eq!(session.online(&net(), Duration::ZERO).unwrap_err().kind, Kind::Secret);
        thread::sleep(Duration::from_millis(150));
        assert_eq!(count.load(Ordering::SeqCst), 1, "no tries by itself");
        session.wake();
        assert_eq!(session.online(&net(), Duration::from_secs(5)).unwrap().link, LinkState::Online);
    }

    #[test]
    fn orders() {
        let (session, _, count) = start(vec![Ok(vec![Ok(State::Idle)])]);
        session.online(&net(), Duration::from_secs(5)).unwrap();
        until("its state", || session.snapshot().status.state == State::Idle);
        assert!(session.act_now(Action::Bed { degrees: 50.0 }).is_ok());
        assert_eq!(session.act_now(Action::Light { on: true }).unwrap_err().kind, Kind::Unsupported, "not in its list");
        let error = session.act_now(Action::Pause).unwrap_err();
        assert_eq!((error.kind, error.detail.as_str()), (Kind::Refused, "the code is ***"));
        assert_eq!(count.load(Ordering::SeqCst), 1, "a refusal does not end the connection");
        // a fault in the code answers, too, and the session tells about it
        assert_eq!(session.act_now(Action::Stop).unwrap_err().kind, Kind::Internal);
        until(
            "refused",
            || matches!(session.snapshot().link, LinkState::Refused { error } if error.kind == Kind::Internal && error.detail == "a fault"),
        );
    }

    #[test]
    fn sleeps_and_wakes() {
        let (session, _, count) = start(vec![]);
        session.online(&net(), Duration::from_secs(5)).unwrap();
        session.sleep();
        until("asleep", || session.snapshot().link == LinkState::Asleep);
        assert_eq!(session.act_now(Action::Refresh).unwrap_err().kind, Kind::Unreachable);
        session.wake();
        session.online(&net(), Duration::from_secs(5)).unwrap();
        assert_eq!(count.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn ends_with_its_handle() {
        let (session, log, _) = start(vec![]);
        session.online(&net(), Duration::from_secs(5)).unwrap();
        drop(session);
        thread::sleep(Duration::from_millis(100));
        let before = log.lock().unwrap().len();
        thread::sleep(Duration::from_millis(100));
        assert_eq!(log.lock().unwrap().len(), before);
        // stopped while it waits
        let (session, _, _) = start((0..100).map(|_| Err(Error::new(Kind::Unreachable))).collect());
        drop(session);
    }

    #[test]
    fn a_sleeping_device_is_noticed() {
        let mut clock = Clock::now();
        assert!(!clock.jumped());
        clock.all -= Duration::from_secs(3600);
        assert!(clock.jumped());
        clock.all += Duration::from_secs(3600);
        assert!(!clock.jumped(), "a clock that was set back");
    }
}
