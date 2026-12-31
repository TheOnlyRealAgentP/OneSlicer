//! Listens in the home network and lets in only what may come in: from a private address, from our web page, and not too
//! many at once.

use super::{Inner, MOST_GUESTS, Mail, guest, lock};
use crate::wire::{PROTOCOL, Trouble, is_home};
use socket2::{Domain, Protocol, SockRef, Socket, Type};
use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

/// A request is short, and a browser sends it at once.
const LONGEST_HEAD: usize = 8 << 10;
const HEAD_TIME: Duration = Duration::from_secs(5);
/// Connections that have not said yet what they want.
const MOST_AT_THE_DOOR: usize = 24;
/// Conversations that are not open yet: they must not take all the chairs of those who are paired.
const MOST_STRANGERS: usize = MOST_GUESTS - 4;

pub struct Door {
    listener: TcpListener,
    shut: Arc<AtomicBool>,
    pub port: u16,
}

/// The addresses of this device that a browser in the same network can use, the likely one first.
pub fn addresses() -> Vec<String> {
    let mut all: Vec<_> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter(|i| !i.is_loopback() && !virtual_one(&i.name))
        .filter_map(|i| match i.ip() {
            IpAddr::V4(ip) if ip.is_private() => Some((!ip.octets().starts_with(&[192, 168]), ip.to_string())),
            _ => None,
        })
        .collect();
    all.sort();
    all.dedup();
    all.into_iter().map(|(_, ip)| ip).collect()
}

/// Networks inside this device, of containers and tunnels.
fn virtual_one(name: &str) -> bool {
    ["docker", "br-", "veth", "virbr", "tun", "tap", "wg", "zt", "tailscale", "rmnet", "ccmni", "lo"].iter().any(|p| name.starts_with(p))
}

impl Door {
    pub fn open(inner: &Arc<Inner>, port: u16) -> Result<Self, Trouble> {
        let listen = |port: u16| -> io::Result<TcpListener> {
            let socket = Socket::new(Domain::IPV4, Type::STREAM, Some(Protocol::TCP))?;
            socket.set_reuse_address(true)?;
            socket.bind(&SocketAddr::from((Ipv4Addr::UNSPECIFIED, port)).into())?;
            socket.listen(16)?;
            Ok(socket.into())
        };
        // the next ones when another program is there already
        let listener = (port..=port.saturating_add(if port == 0 { 0 } else { 9 })).find_map(|p| listen(p).ok());
        let listener = listener.ok_or_else(|| {
            Trouble::new(
                "port",
                "The print station can't be reached from outside.",
                "Another program is in the way. Start this device again.",
            )
        })?;
        let port = listener.local_addr().map_or(port, |a| a.port());
        let shut = Arc::new(AtomicBool::new(false));
        let (ear, inner, end) = (listener.try_clone(), Arc::downgrade(inner), shut.clone());
        let ear = ear.map_err(|e| Trouble::new("internal", "The print station could not start.", e.kind().to_string()))?;
        let started = std::thread::Builder::new().name("station-door".into()).spawn(move || wait(&ear, &inner, &end));
        started.map_err(|e| Trouble::new("internal", "The print station could not start.", e.kind().to_string()))?;
        Ok(Self { listener, shut, port })
    }

    pub fn close(self) {
        self.shut.store(true, Ordering::Relaxed);
        // wakes the thread that waits for the next guest
        let _ = SockRef::from(&self.listener).shutdown(Shutdown::Both);
    }
}

/// Counts itself off when it goes.
struct Counted(Arc<AtomicUsize>);
impl Drop for Counted {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

fn wait(ear: &TcpListener, inner: &Weak<Inner>, shut: &AtomicBool) {
    let at_the_door = Arc::new(AtomicUsize::new(0));
    while !shut.load(Ordering::Relaxed) {
        match ear.accept() {
            Ok((stream, from)) => {
                let Some(inner) = inner.upgrade() else { return };
                if shut.load(Ordering::Relaxed) {
                    return;
                }
                let here = stream.local_addr().is_ok_and(|a| is_home(a.ip()));
                let place = Counted(at_the_door.clone());
                let many = at_the_door.fetch_add(1, Ordering::Relaxed) >= MOST_AT_THE_DOOR;
                if here && is_home(from.ip()) && !many {
                    let _ = std::thread::Builder::new().name("station-guest".into()).spawn(move || greet(&inner, stream, place));
                }
            }
            // too many open files, a guest who left at once: wait a little, do not spin
            Err(_) if !shut.load(Ordering::Relaxed) => std::thread::sleep(Duration::from_millis(200)),
            Err(_) => return,
        }
    }
}

/// A stream that ends at a certain time, however slowly the other side sends.
struct Timed<'a> {
    stream: &'a TcpStream,
    until: Instant,
}

impl Read for Timed<'_> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let left = self.until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        self.stream.set_read_timeout(Some(left))?;
        (&mut &*self.stream).read(out)
    }
}

struct Head {
    method: String,
    path: String,
    /// names in small letters; a name that comes twice is refused before it gets here
    fields: Vec<(String, String)>,
    /// what came after the head
    rest: Vec<u8>,
}

impl Head {
    fn get(&self, name: &str) -> Option<&str> {
        self.fields.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }
    /// `name: a, B` has "b"
    fn has(&self, name: &str, word: &str) -> bool {
        self.get(name).is_some_and(|v| v.split(',').any(|w| w.trim().eq_ignore_ascii_case(word)))
    }
}

fn read_head(stream: &TcpStream) -> Option<Head> {
    let mut stream = Timed { stream, until: Instant::now() + HEAD_TIME };
    let (mut bytes, mut piece) = (Vec::new(), [0; 2048]);
    loop {
        let n = stream.read(&mut piece).ok().filter(|n| *n > 0)?;
        bytes.extend_from_slice(&piece[..n]);
        let mut fields = [httparse::EMPTY_HEADER; 40];
        let mut request = httparse::Request::new(&mut fields);
        match request.parse(&bytes) {
            Ok(httparse::Status::Complete(length)) => {
                let mut out =
                    Head { method: request.method?.into(), path: request.path?.into(), fields: Vec::new(), rest: bytes[length..].to_vec() };
                for f in request.headers {
                    let name = f.name.to_ascii_lowercase();
                    // two hosts, two origins: somebody hopes that two programs read different ones
                    if matches!(name.as_str(), "host" | "origin" | "sec-websocket-key") && out.get(&name).is_some() {
                        return None;
                    }
                    out.fields.push((name, std::str::from_utf8(f.value).ok()?.trim().into()));
                }
                return Some(out);
            }
            Ok(httparse::Status::Partial) if bytes.len() < LONGEST_HEAD => {}
            _ => return None,
        }
    }
}

/// The page typed the station's own address. With another name in it, somebody has made a name point here.
fn is_own(host: &str) -> bool {
    crate::wire::place(host).is_ok()
}

fn answer(mut stream: &TcpStream, status: &str, fields: &str, text: &str) {
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\n{fields}Content-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n{text}",
        text.len()
    );
    let _ = stream.shutdown(Shutdown::Write);
    // read what is left, so that the answer is not thrown away together with it
    let _ = Timed { stream, until: Instant::now() + Duration::from_millis(500) }.read(&mut [0; 1024]);
}

/// (Whoever asks from another page may get another answer.)
const PLAIN: &str = "Content-Type: text/plain; charset=utf-8\r\nVary: Origin\r\n";

fn greet(inner: &Arc<Inner>, stream: TcpStream, place: Counted) {
    let _ = stream.set_nodelay(true);
    let Some(head) = read_head(&stream) else { return };
    let origin = head.get("origin").and_then(|o| inner.config.origins.iter().find(|a| *a == o));
    if !head.get("host").is_some_and(is_own) || head.path != "/" {
        return answer(&stream, "404 Not Found", PLAIN, "Nothing here.\n");
    }
    // the page looks whether somebody is there before it opens the conversation
    let allow = |o: &str| format!("Access-Control-Allow-Origin: {o}\r\nVary: Origin\r\nAccess-Control-Allow-Private-Network: true\r\n");
    if !head.has("upgrade", "websocket") {
        return match (head.method.as_str(), origin) {
            ("GET", Some(o)) => answer(
                &stream,
                "200 OK",
                &format!("Content-Type: application/json\r\n{}", allow(o)),
                &format!("{{\"print_station\":\"{PROTOCOL}\"}}"),
            ),
            ("OPTIONS", Some(o)) => answer(&stream, "204 No Content", &allow(o), ""),
            ("GET", None) if head.get("origin").is_none() => {
                answer(
                    &stream,
                    "200 OK",
                    PLAIN,
                    "This is a print station. It has no page of its own: open the slicer in the browser, slice, and choose your printer there.\n",
                );
            }
            _ => answer(&stream, "403 Forbidden", PLAIN, "Not for this page.\n"),
        };
    }
    if origin.is_none() {
        return answer(&stream, "403 Forbidden", PLAIN, "Not for this page.\n");
    }
    let key = head.get("sec-websocket-key").filter(|k| k.len() == 24);
    let (Some(key), true) =
        (key, head.method == "GET" && head.has("connection", "upgrade") && head.get("sec-websocket-version") == Some("13"))
    else {
        return answer(&stream, "400 Bad Request", PLAIN, "Not understood.\n");
    };
    if !head.has("sec-websocket-protocol", PROTOCOL) {
        return answer(&stream, "400 Bad Request", PLAIN, "Page and station do not fit together.\n");
    }
    let mail = Arc::new(Mail::default());
    {
        let mut state = lock(&inner.state);
        let strangers = state.guests.iter().filter(|g| lock(&g.who).is_none()).count();
        if state.door.is_none() || state.guests.len() >= MOST_GUESTS || strangers >= MOST_STRANGERS {
            drop(state);
            return answer(&stream, "503 Service Unavailable", PLAIN, "Too many guests.\n");
        }
        state.guests.push(mail.clone());
    }
    drop(place);
    let hello = format!(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\nSec-WebSocket-Protocol: {PROTOCOL}\r\n\r\n",
        tungstenite::handshake::derive_accept_key(key.as_bytes())
    );
    let _ = stream.set_write_timeout(Some(Duration::from_secs(20)));
    if (&stream).write_all(hello.as_bytes()).is_ok() {
        guest::receive(inner, stream, head.rest, &mail);
    }
    lock(&inner.state).guests.retain(|g| !Arc::ptr_eq(g, &mail));
    if lock(&mail.who).is_some() {
        inner.changed();
    }
}
