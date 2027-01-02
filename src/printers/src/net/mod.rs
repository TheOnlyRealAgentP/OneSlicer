//! Everything that touches the network. Every wait has a time limit and ends when the [`Stop`] switch goes off.

pub mod ftps;
pub mod http;
pub mod mqtt;
pub mod stop;
pub mod tls;
pub mod url;
pub mod watch;
pub mod ws;

use crate::error::{Error, Kind, Result};
use rustls::pki_types::ServerName;
use std::io::{self, ErrorKind, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};
use stop::{Guard, Stop};
use tls::{Certificate, Trust};

/// How long to wait for what.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Until a printer picks up.
    pub connect: Duration,
    /// Until it answers a question.
    pub reply: Duration,
    /// Until it takes the next piece of a file.
    pub stall: Duration,
    /// Until it is done with a file it got.
    pub digest: Duration,
    /// Silence on an open connection before it is asked for a sign of life; twice this and it is dead.
    pub silence: Duration,
    /// Between two questions to printers that do not report by themselves.
    pub poll: Duration,
    /// First pause before a new try; doubles up to `retry_max`.
    pub retry: Duration,
    pub retry_max: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            connect: Duration::from_secs(6),
            reply: Duration::from_secs(12),
            stall: Duration::from_secs(45),
            digest: Duration::from_secs(180),
            silence: Duration::from_secs(12),
            poll: Duration::from_secs(2),
            retry: Duration::from_secs(1),
            retry_max: Duration::from_secs(30),
        }
    }
}

/// What every connection needs to know.
#[derive(Clone, Debug)]
pub struct Net {
    /// Whose certificates these are: the name under which the app knows the printer.
    pub id: String,
    pub trust: Trust,
    pub stop: Stop,
    pub limits: Limits,
    /// What this program calls itself when a printer asks.
    pub client: Arc<str>,
    /// Only addresses that stay inside a network, whatever a name leads to.
    pub home: bool,
    /// A folder of our own for files that are being printed from here.
    pub folder: Option<PathBuf>,
    /// Nobody in the app; see [`watch`].
    pub watch: watch::Watcher,
}

impl std::fmt::Debug for Trust {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Trust")
    }
}

impl Net {
    pub fn new(id: &str, trust: Trust, stop: Stop) -> Self {
        Self { id: id.to_owned(), trust, stop, limits: Limits::default(), client: crate::CLIENT.into(), home: false, folder: None, watch: watch::Watcher::default() }
    }

    /// The same, with a switch of its own that also goes off with this one.
    pub fn child(&self) -> Self {
        Self { stop: self.stop.child(), ..self.clone() }
    }

    pub fn tcp(&self, host: &str, port: u16) -> Result<Conn> {
        let (tcp, guard) = self.open(host, port)?;
        Ok(Conn { line: Line::Plain(tcp), idle: self.limits.reply, until: None, stop: self.stop.clone(), _guard: guard })
    }

    /// `name` is what the printer calls itself in its certificate, when it has to be told (Bambu Lab: the serial number).
    pub fn tls(&self, host: &str, port: u16, name: Option<&str>) -> Result<Conn> {
        self.encrypt(self.tcp(host, port)?, host, port, name)
    }

    /// Encrypts an open connection. `port` says which of the printer's keys to expect.
    pub fn encrypt(&self, conn: Conn, host: &str, port: u16, name: Option<&str>) -> Result<Conn> {
        let Conn { line: Line::Plain(mut tcp), idle, until, stop, _guard } = conn else {
            return Err(Error::new(Kind::Internal).detail("encrypted twice"));
        };
        let (config, checker) = self.trust.config(&self.id, port)?;
        let server = match name.and_then(|name| ServerName::try_from(name.to_owned()).ok()) {
            Some(name) => name,
            None => {
                let bare = host.split('%').next().unwrap_or_default().to_owned();
                ServerName::try_from(bare).map_err(|_| Error::new(Kind::Argument).detail("no usable server name"))?
            }
        };
        let mut session = rustls::ClientConnection::new(config, server).map_err(|e| Error::new(Kind::Internal).detail(e.to_string()))?;
        let end = Instant::now() + self.limits.reply;
        set_times(&tcp, self.limits.reply)?;
        session.write_tls(&mut tcp).map_err(Error::from)?;
        let mut first = [0; 1];
        if matches!(tcp.peek(&mut first), Ok(1)) && !(0x14..=0x17).contains(&first[0]) {
            return Err(plain_words(&mut tcp));
        }
        while session.is_handshaking() {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(Error::new(Kind::Timeout).detail("no encrypted connection in time"));
            }
            set_times(&tcp, left)?;
            if let Err(e) = session.complete_io(&mut tcp) {
                stop.check()?;
                if let Some(complaint) = checker.complaint(port) {
                    return Err(complaint);
                }
                return Err(match e.kind() {
                    ErrorKind::InvalidData => not_encrypted(&e),
                    ErrorKind::TimedOut | ErrorKind::WouldBlock => Error::new(Kind::Timeout).detail("no encrypted connection in time"),
                    _ => Error::from(e),
                });
            }
        }
        let certificate = session.peer_certificates().and_then(|list| list.first()).and_then(|der| Certificate::read(der));
        if let Some(certificate) = &certificate {
            self.trust.met(&self.id, port, certificate, &checker);
        }
        let line = Line::Tls(Box::new(rustls::StreamOwned::new(session, tcp)), certificate);
        Ok(Conn { line, idle, until, stop, _guard })
    }

    fn open(&self, host: &str, port: u16) -> Result<(TcpStream, Guard)> {
        let mut places = self.resolve(host, port)?;
        if self.home {
            places.retain(|place| crate::spoolman::is_home(place.ip()));
            if places.is_empty() {
                return Err(Error::new(Kind::Argument)
                    .say("This address is not in your own network.")
                    .hint("Type the address it has at home, for example 192.168.1.10:7912."));
            }
        }
        let mut problem = Error::new(Kind::Unreachable).detail(format!("{host}:{port}"));
        let end = Instant::now() + self.limits.connect;
        for (i, place) in places.iter().enumerate() {
            self.stop.check()?;
            self.watch.goes(watch::Out::Open(*place))?;
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            // leaves some time for the other addresses of the same name
            let share = left / u32::try_from(places.len() - i).unwrap_or(1);
            match TcpStream::connect_timeout(place, share.max(Duration::from_millis(10))) {
                Ok(tcp) => {
                    // small commands go out at once; it works without, too
                    let _ = tcp.set_nodelay(true);
                    let guard = self.stop.guard(&tcp)?;
                    return Ok((tcp, guard));
                }
                Err(e) => problem = Error::new(Kind::Unreachable).detail(format!("{place}: {e}")),
            }
        }
        self.stop.check()?;
        Err(problem)
    }

    /// Finds the addresses of a name, IPv4 first (many printers announce an IPv6 address that does not work).
    pub fn resolve(&self, host: &str, port: u16) -> Result<Vec<SocketAddr>> {
        if let Ok(ip) = host.parse::<IpAddr>() {
            return Ok(vec![SocketAddr::new(ip, port)]);
        }
        let unknown = |why: String| {
            Error::new(Kind::Unreachable)
                .say("No device with this name was found.")
                .hint("Check the name, or type the printer's IP address instead.")
                .detail(why)
        };
        // the system has no time limit for this, so it gets a thread of its own
        let (tell, told) = mpsc::channel();
        let name = host.to_owned();
        thread::Builder::new()
            .name("printer-name".into())
            .spawn(move || {
                let found = (name.as_str(), port).to_socket_addrs().map(Iterator::collect::<Vec<_>>);
                // nobody listens any more when it took too long
                let _ = tell.send(found);
            })
            .map_err(|e| Error::new(Kind::Internal).detail(e.to_string()))?;
        let end = Instant::now() + self.limits.connect;
        let found = loop {
            self.stop.check()?;
            match told.recv_timeout(Duration::from_millis(100)) {
                Ok(found) => break found,
                Err(mpsc::RecvTimeoutError::Timeout) if Instant::now() < end => {}
                Err(_) => break Err(io::Error::from(ErrorKind::TimedOut)),
            }
        };
        let mut places = match found {
            Ok(places) if !places.is_empty() => places,
            Ok(_) => Vec::new(),
            Err(e) if !host.ends_with(".local") => return Err(unknown(format!("{host}: {e}"))),
            Err(_) => Vec::new(),
        };
        if places.is_empty() && host.ends_with(".local") {
            // some systems (older Android) do not know these names
            places = crate::find::mdns::host(host, &self.stop).into_iter().map(|ip| SocketAddr::new(ip, port)).collect();
        }
        places.sort_by_key(SocketAddr::is_ipv6);
        places.truncate(8);
        if places.is_empty() { Err(unknown(host.to_owned())) } else { Ok(places) }
    }
}

fn not_encrypted(e: &io::Error) -> Error {
    Error::new(Kind::WrongPrinter)
        .say("The encrypted connection to the printer failed.")
        .hint("Check the address and the kind of printer. If both are right, restart the printer.")
        .detail(e.to_string())
}

/// A door for encrypted connections answers in plain text: some printers do that when too many programs are connected.
fn plain_words(tcp: &mut TcpStream) -> Error {
    let mut words = [0; 200];
    let count = tcp.read(&mut words).unwrap_or(0);
    let words = crate::json::clean(&String::from_utf8_lossy(&words[..count]));
    if words.starts_with("421") || words.contains("too many connections") {
        Error::new(Kind::Busy)
            .say("Too many programs are connected to the printer.")
            .hint("Close other slicers and apps that use this printer, wait a minute and try again.")
            .detail(words)
    } else {
        not_encrypted(&io::Error::other(format!("plain text: {words}")))
    }
}

fn set_times(tcp: &TcpStream, time: Duration) -> io::Result<()> {
    let time = Some(time.max(Duration::from_millis(1)));
    tcp.set_read_timeout(time)?;
    tcp.set_write_timeout(time)
}

enum Line {
    Plain(TcpStream),
    Tls(Box<rustls::StreamOwned<rustls::ClientConnection, TcpStream>>, Option<Certificate>),
}

/// An open connection, plain or encrypted. Reading and writing give up after `idle`, and at `until` in any case.
pub struct Conn {
    line: Line,
    idle: Duration,
    until: Option<Instant>,
    stop: Stop,
    _guard: Guard,
}

impl Conn {
    /// The longest silence during one read or write.
    pub fn set_idle(&mut self, idle: Duration) {
        self.idle = idle;
    }

    /// The end of all patience, however busy the other side looks.
    pub fn set_until(&mut self, until: Option<Instant>) {
        self.until = until;
    }

    pub fn is_tls(&self) -> bool {
        matches!(self.line, Line::Tls(..))
    }

    /// The certificate the other side showed.
    pub fn certificate(&self) -> Option<&Certificate> {
        match &self.line {
            Line::Tls(_, certificate) => certificate.as_ref(),
            Line::Plain(_) => None,
        }
    }

    fn tcp(&self) -> &TcpStream {
        match &self.line {
            Line::Plain(tcp) => tcp,
            Line::Tls(tls, _) => &tls.sock,
        }
    }

    pub fn peer(&self) -> Option<SocketAddr> {
        self.tcp().peer_addr().ok()
    }

    pub fn local(&self) -> Option<SocketAddr> {
        self.tcp().local_addr().ok()
    }

    /// True if the other side said something although it is not its turn (or hung up). Only for plain connections.
    pub fn has_early_answer(&self) -> bool {
        let Line::Plain(tcp) = &self.line else { return false };
        if tcp.set_nonblocking(true).is_err() {
            return false;
        }
        let early = !matches!(tcp.peek(&mut [0; 1]), Err(e) if e.kind() == ErrorKind::WouldBlock);
        tcp.set_nonblocking(false).is_err() || early
    }

    /// Reads what is there within `wait`. `Ok(None)`: nothing came, the connection is still fine.
    pub fn read_within(&mut self, buf: &mut [u8], wait: Duration) -> Result<Option<usize>> {
        let idle = std::mem::replace(&mut self.idle, wait);
        let out = self.read(buf);
        self.idle = idle;
        match out {
            Ok(count) => Ok(Some(count)),
            Err(e) if matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock) && self.stop.check().is_ok() => match self.until {
                Some(until) if until <= Instant::now() => Err(Error::from(e)),
                _ => Ok(None),
            },
            Err(e) => Err(Error::from(e)),
        }
    }

    fn before(&self) -> io::Result<()> {
        self.stop.check().map_err(io::Error::from)?;
        let mut time = self.idle;
        if let Some(until) = self.until {
            time = time.min(until.saturating_duration_since(Instant::now()));
            if time.is_zero() {
                return Err(io::Error::from(Error::new(Kind::Timeout).detail("took too long in all")));
            }
        }
        set_times(self.tcp(), time)
    }

    /// Turns the system's words into ours.
    fn after<T>(&self, out: io::Result<T>) -> io::Result<T> {
        out.map_err(|e| match self.stop.check() {
            Err(stopped) => io::Error::from(stopped),
            Ok(()) if e.kind() == ErrorKind::WouldBlock => io::Error::from(ErrorKind::TimedOut),
            Ok(()) => e,
        })
    }

    /// Says that nothing more will come. The other side can still talk, and has time to read everything: if the
    /// connection were dropped now, anything unread on our side would make the system tear it down at once.
    pub fn finish(&mut self) -> Result<()> {
        if let Line::Tls(tls, _) = &mut self.line {
            tls.conn.send_close_notify();
            set_times(&tls.sock, self.idle)?;
            while tls.conn.wants_write() {
                tls.conn.write_tls(&mut tls.sock).map_err(Error::from)?;
            }
        }
        self.tcp().shutdown(std::net::Shutdown::Write).map_err(Error::from)
    }

    /// Says goodbye politely, without waiting for an answer.
    pub fn close(mut self) {
        self.idle = Duration::from_millis(500);
        let _ = self.finish();
    }
}

impl Read for Conn {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            self.before()?;
            let out = match &mut self.line {
                Line::Plain(tcp) => tcp.read(buf),
                Line::Tls(tls, _) => tls.read(buf),
            };
            match out {
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                // many small devices hang up without the closing words of TLS
                Err(e) if e.kind() == ErrorKind::UnexpectedEof => return self.after(Ok(0)),
                // a socket that was shut by our own switch reads as an ordinary end
                Ok(0) if !buf.is_empty() => return self.stop.check().map(|()| 0).map_err(io::Error::from),
                out => return self.after(out),
            }
        }
    }
}

impl Write for Conn {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        loop {
            self.before()?;
            let out = match &mut self.line {
                Line::Plain(tcp) => tcp.write(buf),
                Line::Tls(tls, _) => tls.write(buf),
            };
            match out {
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                out => return self.after(out),
            }
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        self.before()?;
        let out = match &mut self.line {
            Line::Plain(tcp) => tcp.flush(),
            Line::Tls(tls, _) => tls.flush(),
        };
        self.after(out)
    }
}

/// Random bytes for ids and masks.
pub fn random<const N: usize>() -> [u8; N] {
    use ring::rand::SecureRandom;
    let mut out = [0; N];
    if ring::rand::SystemRandom::new().fill(&mut out).is_err() {
        // never seen on Linux or Android; ids only have to differ, so the clock will do
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_nanos());
        for (i, byte) in out.iter_mut().enumerate() {
            *byte = (now >> (i % 16 * 8)) as u8;
        }
    }
    out
}

/// A new random name of `2 * N` letters and digits.
pub fn hex_id<const N: usize>() -> String {
    tls::hex(&random::<N>())
}

/// Something shared that several connections of one printer need, such as a session key.
pub type Shared<T> = Arc<std::sync::Mutex<T>>;

pub fn shared<T>(value: T) -> Shared<T> {
    Arc::new(std::sync::Mutex::new(value))
}

pub fn look<T>(value: &Shared<T>) -> std::sync::MutexGuard<'_, T> {
    value.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}
