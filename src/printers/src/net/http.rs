//! A small HTTP/1.1 client: one request per connection, limits on everything that comes back, and uploads that notice
//! at once when the printer refuses them halfway.

use super::url::{self, Place};
use super::watch::Out;
use super::{Conn, Net, Shared, look, shared};
use crate::error::{Error, Kind, Result};
use crate::json::{self, Look};
use crate::secret::Secret;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use md5::{Digest, Md5};
use serde_json::Value;
use std::io::{Read, Seek, SeekFrom, Write};
use std::time::{Duration, Instant};

const HEAD_MAX: usize = 64 * 1024;
const HEADERS_MAX: usize = 100;
/// Enough for any status; lists of files ask for more themselves.
pub const BODY_MAX: usize = 4 * 1024 * 1024;
const PIECE: usize = 64 * 1024;

/// How to sign in.
#[derive(Clone, Debug, Default)]
pub enum Login {
    #[default]
    None,
    /// A header with a key in it, such as `X-Api-Key`.
    Header(&'static str, Secret),
    /// Name and password, by the method the printer asks for.
    Digest(String, Secret),
    Basic(String, Secret),
}

/// Talks to one printer.
#[derive(Clone, Debug)]
pub struct Http {
    pub net: Net,
    pub place: Place,
    pub login: Login,
    challenge: Shared<Option<Challenge>>,
}

pub trait Source: Read + Seek {}
impl<T: Read + Seek> Source for T {}

/// A file on its way out, with what stands before and after it in the request.
pub struct Feed<'a> {
    pub before: Vec<u8>,
    pub file: &'a mut dyn Source,
    /// Where in the file to begin.
    pub from: u64,
    pub size: u64,
    pub after: Vec<u8>,
    /// Told after every piece how much of the file is out.
    pub told: &'a mut dyn FnMut(u64),
}

enum Body<'a> {
    None,
    Bytes(Vec<u8>),
    File(Feed<'a>),
}

pub struct Request<'a> {
    http: &'a Http,
    method: &'static str,
    path: String,
    headers: Vec<(String, String)>,
    body: Body<'a>,
    wait: Duration,
    max: usize,
    signed: bool,
}

#[derive(Debug)]
pub struct Reply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    /// Where the printer sent us instead, on the same host.
    pub moved: Option<Place>,
}

impl Reply {
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        header(&self.headers, name)
    }

    pub fn json(&self) -> Result<Value> {
        json::parse(&self.body)
    }

    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    /// The usual meaning of an HTTP status, with the printer's own words as detail.
    pub fn error(&self) -> Error {
        let kind = match self.status {
            401 | 403 => Kind::Secret,
            404 | 410 => Kind::NotFound,
            408 | 504 => Kind::Timeout,
            409 | 423 | 429 | 503 => Kind::Busy,
            413 | 507 => Kind::Full,
            400..=499 => Kind::Refused,
            501 | 505 => Kind::Unsupported,
            500..=599 => Kind::Refused,
            _ => Kind::Protocol,
        };
        Error::new(kind).detail(format!("HTTP {}: {}", self.status, self.words()))
    }

    /// What the printer says about an error, from the usual places in JSON or from plain text.
    pub fn words(&self) -> String {
        let text = self.text();
        if let Ok(value) = self.json() {
            for path in ["error.message", "error", "message", "msg", "text", "title", "description", "detail"] {
                if let Some(words) = value.text(path) {
                    return json::clean(&words);
                }
            }
        }
        if text.trim_start().starts_with('<') {
            return "(a web page)".into();
        }
        json::clean(&text)
    }

    /// The reply if it is a good one, else its error.
    pub fn good(self) -> Result<Self> {
        if self.ok() { Ok(self) } else { Err(self.error()) }
    }
}

fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers.iter().find(|(key, _)| key.eq_ignore_ascii_case(name)).map(|(_, value)| value.as_str())
}

impl Http {
    pub fn new(net: Net, place: Place, login: Login) -> Self {
        Self { net, place, login, challenge: shared(None) }
    }

    pub fn get(&self, path: &str) -> Request<'_> {
        self.request("GET", path)
    }

    pub fn post(&self, path: &str) -> Request<'_> {
        self.request("POST", path)
    }

    pub fn request(&self, method: &'static str, path: &str) -> Request<'_> {
        Request {
            http: self,
            method,
            path: format!("{}{path}", self.place.path),
            headers: Vec::new(),
            body: Body::None,
            wait: self.net.limits.reply,
            max: BODY_MAX,
            signed: true,
        }
    }

    fn connect(&self, place: &Place) -> Result<Conn> {
        if place.tls { self.net.tls(&place.host, place.port_or(443), None) } else { self.net.tcp(&place.host, place.port_or(80)) }
    }

    fn sign(&self, method: &str, path: &str) -> Option<(String, String)> {
        match &self.login {
            Login::None => None,
            Login::Header(_, secret) if secret.is_empty() => None,
            Login::Header(name, secret) => Some(((*name).to_owned(), secret.expose().to_owned())),
            Login::Basic(user, secret) => {
                Some(("Authorization".into(), format!("Basic {}", STANDARD.encode(format!("{user}:{}", secret.expose())))))
            }
            Login::Digest(user, secret) => {
                let mut challenge = look(&self.challenge);
                Some(("Authorization".into(), challenge.as_mut()?.answer(user, secret, method, path)))
            }
        }
    }
}

impl<'a> Request<'a> {
    pub fn header(mut self, name: &str, value: impl Into<String>) -> Self {
        self.headers.push((name.to_owned(), value.into()));
        self
    }

    /// How long the printer may think about its answer.
    pub fn wait(mut self, wait: Duration) -> Self {
        self.wait = wait;
        self
    }

    /// The largest answer that is read.
    pub fn max(mut self, max: usize) -> Self {
        self.max = max;
        self
    }

    /// Without the key, for finding out who answers before showing it.
    pub fn unsigned(mut self) -> Self {
        self.signed = false;
        self
    }

    pub fn json(self, value: &Value) -> Self {
        self.bytes("application/json", value.to_string().into_bytes())
    }

    pub fn form(self, pairs: &[(&str, &str)]) -> Self {
        self.bytes("application/x-www-form-urlencoded", url::query(pairs).into_bytes())
    }

    pub fn bytes(mut self, kind: &str, bytes: Vec<u8>) -> Self {
        self.body = Body::Bytes(bytes);
        self.header("Content-Type", kind)
    }

    pub fn file(mut self, feed: Feed<'a>) -> Self {
        self.body = Body::File(feed);
        self
    }

    /// Fields and one file the way a web page sends them.
    pub fn multipart(self, fields: &[(&str, &str)], field: &str, name: &str, mut feed: Feed<'a>) -> Self {
        let mark = format!("----printers{}", super::tls::hex(&super::random::<12>()));
        let mut before = String::new();
        for (key, value) in fields {
            before += &format!("--{mark}\r\nContent-Disposition: form-data; name=\"{}\"\r\n\r\n{value}\r\n", quoted(key));
        }
        before += &format!(
            "--{mark}\r\nContent-Disposition: form-data; name=\"{}\"; filename=\"{}\"\r\nContent-Type: application/octet-stream\r\n\r\n",
            quoted(field),
            quoted(name)
        );
        feed.before = before.into_bytes();
        feed.after = format!("\r\n--{mark}--\r\n").into_bytes();
        self.file(feed).header("Content-Type", format!("multipart/form-data; boundary={mark}"))
    }

    /// Sends it and reads the whole answer.
    pub fn send(self) -> Result<Reply> {
        let max = self.max;
        let (watch, from) = (self.http.net.watch.clone(), self.path.clone());
        let (head, mut stream, moved) = self.open()?;
        let mut body = Vec::new();
        let mut piece = [0; 16 * 1024];
        loop {
            let count = stream.read(&mut piece).map_err(Error::from)?;
            if count == 0 {
                break;
            }
            if body.len() + count > max {
                return Err(Error::new(Kind::Protocol).detail(format!("answer larger than {max} bytes")));
            }
            body.extend_from_slice(&piece[..count]);
        }
        watch.came(&from, head.status, &body);
        Ok(Reply { status: head.status, headers: head.headers, body, moved })
    }

    /// Sends it and leaves the body to be read bit by bit (pictures from a camera).
    pub fn open(mut self) -> Result<(Head, Stream, Option<Place>)> {
        let mut place = self.http.place.clone();
        let mut moved = None;
        let mut again = false;
        for _ in 0..6 {
            let (head, stream) = self.once(&place)?;
            if head.status == 401 && self.signed && !again && self.http.challenged(&head) {
                again = true;
                if let Body::File(feed) = &mut self.body {
                    feed.file.seek(SeekFrom::Start(feed.from)).map_err(unreadable)?;
                }
                continue;
            }
            if self.method == "GET"
                && matches!(head.status, 301 | 302 | 303 | 307 | 308)
                && let Some(next) = head.header("Location").and_then(|to| self.follow(&place, to))
            {
                place = next;
                moved = Some(place.clone());
                continue;
            }
            return Ok((head, stream, moved));
        }
        Err(Error::new(Kind::Protocol).detail("sent around in circles"))
    }

    /// The place a redirect points to, if it is on the same host: a key must never go to somebody else.
    fn follow(&mut self, from: &Place, to: &str) -> Option<Place> {
        let (place, path) = if to.contains("://") {
            let (_, rest) = to.split_once("://")?;
            let cut = rest.find(['/', '?', '#']).unwrap_or(rest.len());
            let root = &to[..to.len() - rest.len() + cut];
            (Place::parse(root).ok()?, rest[cut..].to_owned())
        } else if to.starts_with('/') && !to.starts_with("//") {
            (from.with_port(from.tls, from.port_or(if from.tls { 443 } else { 80 })), to.to_owned())
        } else {
            return None;
        };
        // from encrypted to plain would show the key to everybody
        if place.host != from.host || (from.tls && !place.tls) || path.bytes().any(|b| b <= b' ' || b >= 0x7f) {
            return None;
        }
        let asked = self.path.strip_prefix(&self.http.place.path).unwrap_or(&self.path).to_owned();
        self.path = if path.is_empty() { "/".into() } else { path.split('#').next().unwrap_or("/").to_owned() };
        // what is left when the question is taken off the end is where the printer's pages begin
        let base = self.path.strip_suffix(&asked).unwrap_or_default().trim_end_matches('/').to_owned();
        Some(Place { path: base, ..place })
    }

    fn once(&mut self, place: &Place) -> Result<(Head, Stream)> {
        let (body, file): (&[u8], bool) = match &self.body {
            Body::None => (&[], false),
            Body::Bytes(bytes) => (bytes, false),
            Body::File(_) => (&[], true),
        };
        self.http.net.watch.goes(Out::Request { method: self.method, path: &self.path, body, file })?;
        let mut conn = self.http.connect(place)?;
        let mut head = format!("{} {} HTTP/1.1\r\n", self.method, if self.path.is_empty() { "/" } else { &self.path });
        let bare = place.host.split('%').next().unwrap_or_default();
        let host = url::host_text(bare);
        head += &match place.port {
            Some(port) if port != if place.tls { 443 } else { 80 } => format!("Host: {host}:{port}\r\n"),
            _ => format!("Host: {host}\r\n"),
        };
        let mut add = |name: &str, value: &str| -> Result<()> {
            if value.bytes().any(|b| b < b' ' && b != b'\t' || b == 0x7f) {
                return Err(Error::new(Kind::Argument)
                    .say("The code, key or name has characters that cannot be sent.")
                    .hint("Type it again without line breaks.")
                    .detail(format!("header {name}")));
            }
            head += &format!("{name}: {value}\r\n");
            Ok(())
        };
        for (name, value) in [("User-Agent", &*self.http.net.client), ("Accept", "*/*"), ("Connection", "close")] {
            if header(&self.headers, name).is_none() {
                add(name, value)?;
            }
        }
        if let Some((name, value)) = self.signed.then(|| self.http.sign(self.method, &self.path)).flatten() {
            add(&name, &value)?;
        }
        for (name, value) in &self.headers {
            add(name, value)?;
        }
        let size = match &self.body {
            Body::None => None,
            Body::Bytes(bytes) => Some(bytes.len() as u64),
            Body::File(feed) => Some(feed.before.len() as u64 + feed.size + feed.after.len() as u64),
        };
        match size {
            Some(size) => add("Content-Length", &size.to_string())?,
            None if self.method != "GET" && self.method != "HEAD" => add("Content-Length", "0")?,
            None => {}
        }
        head += "\r\n";
        conn.set_idle(self.http.net.limits.stall);
        let sent = self.write(&mut conn, head.as_bytes());
        if let Err(e) = &sent
            && matches!(e.kind, Kind::File | Kind::Canceled)
        {
            return Err(e.clone());
        }
        conn.set_idle(self.wait);
        conn.set_until(Some(Instant::now() + self.wait));
        let answer = Stream::start(conn, self.method == "HEAD");
        match (sent, answer) {
            // an answer counts even if the printer stopped listening halfway: it says why
            (Ok(true), Ok(answer)) => Ok(answer),
            (_, Ok((head, stream))) if head.status >= 400 => Ok((head, stream)),
            (Err(e), _) if e.kind == Kind::Lost && matches!(self.body, Body::File(_)) => {
                Err(e.hint("Try again. If it happens again, check that there is enough room on the printer."))
            }
            (Err(e), _) => Err(e),
            // it calls this a success, but it cannot have the whole file
            (Ok(false), Ok((head, stream))) => {
                let mut body = Vec::new();
                let _ = stream.take(4096).read_to_end(&mut body);
                let words = Reply { status: head.status, headers: Vec::new(), body, moved: None }.words();
                let full = ["space", "full", "storage"].iter().any(|w| words.to_lowercase().contains(w));
                Err(Error::new(if full { Kind::Full } else { Kind::Lost })
                    .detail(format!("answer before the end of the file: HTTP {}: {words}", head.status)))
            }
            (Ok(false), Err(_)) => Err(Error::new(Kind::Lost).detail("the printer hung up during the upload")),
            (Ok(true), Err(e)) => Err(e),
        }
    }

    /// `Ok(false)`: the other side answered or hung up before everything was sent.
    fn write(&mut self, conn: &mut Conn, head: &[u8]) -> Result<bool> {
        conn.write_all(head).map_err(Error::from)?;
        match &mut self.body {
            Body::None => {}
            Body::Bytes(bytes) => conn.write_all(bytes).map_err(Error::from)?,
            Body::File(feed) => {
                conn.write_all(&feed.before).map_err(Error::from)?;
                feed.file.seek(SeekFrom::Start(feed.from)).map_err(unreadable)?;
                let mut piece = vec![0; PIECE];
                let mut sent = 0;
                (feed.told)(0);
                while sent < feed.size {
                    let want = usize::try_from(feed.size - sent).unwrap_or(PIECE).min(PIECE);
                    let count = feed.file.read(&mut piece[..want]).map_err(unreadable)?;
                    if count == 0 {
                        return Err(Error::new(Kind::File).say("The file became shorter while it was sent."));
                    }
                    if conn.has_early_answer() {
                        return Ok(false);
                    }
                    conn.write_all(&piece[..count]).map_err(Error::from)?;
                    sent += count as u64;
                    (feed.told)(sent);
                }
                conn.write_all(&feed.after).map_err(Error::from)?;
            }
        }
        conn.flush().map_err(Error::from)?;
        Ok(true)
    }
}

pub fn unreadable(e: std::io::Error) -> Error {
    Error::new(Kind::File).say("The file cannot be read.").detail(e.to_string())
}

fn quoted(name: &str) -> String {
    name.replace('"', "%22").replace(['\r', '\n'], " ")
}

/// Status and headers of an answer.
#[derive(Debug)]
pub struct Head {
    pub status: u16,
    pub headers: Vec<(String, String)>,
}

impl Head {
    pub fn header(&self, name: &str) -> Option<&str> {
        header(&self.headers, name)
    }

    /// `Ok(None)`: more is needed. The number is the length of the head.
    pub fn read(bytes: &[u8]) -> Result<Option<(Self, usize)>> {
        let mut lines = [httparse::EMPTY_HEADER; HEADERS_MAX];
        let mut head = httparse::Response::new(&mut lines);
        let mut config = httparse::ParserConfig::default();
        // small web servers are sloppy
        config.allow_spaces_after_header_name_in_responses(true);
        config.ignore_invalid_headers_in_responses(true);
        config.allow_multiple_spaces_in_response_status_delimiters(true);
        match config.parse_response(&mut head, bytes) {
            Ok(httparse::Status::Complete(length)) => {
                let headers =
                    head.headers.iter().map(|h| (h.name.to_owned(), String::from_utf8_lossy(h.value).trim().to_owned())).collect();
                Ok(Some((Self { status: head.code.unwrap_or(0), headers }, length)))
            }
            Ok(httparse::Status::Partial) => Ok(None),
            Err(e) => Err(Error::new(Kind::WrongPrinter)
                .say("Something else than a printer answers at this address.")
                .detail(format!("not HTTP: {e}"))),
        }
    }
}

#[derive(Debug, PartialEq)]
enum Left {
    Known(u64),
    /// Inside a chunk with this much left; 0 when its size comes next.
    Chunk(u64),
    UntilClosed,
    Nothing,
}

/// The body of an answer.
pub struct Stream {
    conn: Conn,
    buf: Vec<u8>,
    at: usize,
    left: Left,
}

impl Stream {
    fn start(mut conn: Conn, only_head: bool) -> Result<(Head, Self)> {
        let mut buf = Vec::new();
        loop {
            if let Some((head, length)) = Head::read(&buf)? {
                if (100..200).contains(&head.status) && head.status != 101 {
                    // "go on" and the like, the real answer comes after it
                    buf.drain(..length);
                    continue;
                }
                let left = if only_head || matches!(head.status, 101 | 204 | 304) {
                    Left::Nothing
                } else if head.header("Transfer-Encoding").is_some_and(|t| t.to_ascii_lowercase().contains("chunked")) {
                    Left::Chunk(0)
                } else {
                    match head.header("Content-Length").map(|l| l.trim().parse::<u64>()) {
                        Some(Ok(length)) => Left::Known(length),
                        Some(Err(_)) => return Err(Error::new(Kind::Protocol).detail("bad Content-Length")),
                        None => Left::UntilClosed,
                    }
                };
                return Ok((head, Self { conn, buf, at: length, left }));
            }
            if buf.len() > HEAD_MAX {
                return Err(Error::new(Kind::Protocol).detail("endless headers"));
            }
            let mut piece = [0; 4096];
            match conn.read(&mut piece).map_err(Error::from)? {
                0 if buf.is_empty() => return Err(Error::new(Kind::Lost).detail("hung up without an answer")),
                0 => return Err(Error::new(Kind::Protocol).detail("the answer ends in its headers")),
                count => buf.extend_from_slice(&piece[..count]),
            }
        }
    }

    /// The connection for another protocol, with the bytes that came after the headers.
    pub fn into_parts(mut self) -> (Conn, Vec<u8>) {
        self.buf.drain(..self.at);
        self.conn.set_until(None);
        (self.conn, self.buf)
    }

    pub fn conn(&mut self) -> &mut Conn {
        &mut self.conn
    }

    fn some(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if self.at < self.buf.len() {
            let count = out.len().min(self.buf.len() - self.at);
            out[..count].copy_from_slice(&self.buf[self.at..self.at + count]);
            self.at += count;
            return Ok(count);
        }
        self.buf.clear();
        self.at = 0;
        self.conn.read(out)
    }

    /// One line of the chunk frame, without its end.
    fn line(&mut self) -> std::io::Result<String> {
        let mut line = Vec::new();
        loop {
            let mut byte = [0];
            if self.some(&mut byte)? == 0 {
                return Err(std::io::ErrorKind::UnexpectedEof.into());
            }
            match byte[0] {
                b'\n' => return Ok(String::from_utf8_lossy(&line).trim().to_owned()),
                _ if line.len() > 1000 => return Err(std::io::ErrorKind::InvalidData.into()),
                byte => line.push(byte),
            }
        }
    }
}

impl Read for Stream {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        loop {
            let (max, chunk) = match self.left {
                Left::Nothing | Left::Known(0) => return Ok(0),
                Left::UntilClosed => return self.some(out),
                Left::Known(left) => (left, false),
                Left::Chunk(0) => {
                    let line = self.line()?;
                    let size = line.split(';').next().unwrap_or_default().trim();
                    let size = u64::from_str_radix(size, 16).map_err(|_| std::io::Error::from(std::io::ErrorKind::InvalidData))?;
                    if size == 0 {
                        self.left = Left::Nothing;
                        return Ok(0);
                    }
                    self.left = Left::Chunk(size);
                    continue;
                }
                Left::Chunk(left) => (left, true),
            };
            let want = out.len().min(usize::try_from(max).unwrap_or(usize::MAX));
            let count = self.some(&mut out[..want])?;
            if count == 0 {
                return Err(std::io::ErrorKind::UnexpectedEof.into());
            }
            let left = max - count as u64;
            self.left = if chunk { Left::Chunk(left) } else { Left::Known(left) };
            if chunk && left == 0 {
                // the empty line behind each chunk; if it is missing the size line will not fit either
                self.line()?;
            }
            return Ok(count);
        }
    }
}

/// What a printer wants to see from someone with a name and a password (RFC 7616 and its older forms).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Challenge {
    realm: String,
    nonce: String,
    opaque: Option<String>,
    sha256: bool,
    qop: bool,
    count: u32,
}

impl Http {
    /// Remembers the new riddle of a 401 answer. False if it is of no use (another method, or our answer was wrong).
    fn challenged(&self, head: &Head) -> bool {
        if !matches!(self.login, Login::Digest(..)) {
            return false;
        }
        let new = head
            .headers
            .iter()
            .filter(|(name, _)| name.eq_ignore_ascii_case("WWW-Authenticate"))
            .filter_map(|(_, value)| Challenge::read(value))
            .max_by_key(|c| c.sha256);
        let mut known = look(&self.challenge);
        let useful = new.is_some();
        *known = new;
        useful
    }
}

impl Challenge {
    pub fn read(value: &str) -> Option<Self> {
        let rest = value.trim_start();
        let rest = rest.get(..6).filter(|w| w.eq_ignore_ascii_case("digest")).and(rest.get(6..))?;
        let mut out = Self::default();
        let mut chars = rest.chars().peekable();
        loop {
            while chars.next_if(|c| c.is_whitespace() || *c == ',').is_some() {}
            let mut key = String::new();
            while let Some(c) = chars.next_if(|c| *c != '=' && *c != ',') {
                key.push(c);
            }
            if chars.next_if_eq(&'=').is_none() {
                break;
            }
            let mut text = String::new();
            while chars.next_if(|c| c.is_whitespace()).is_some() {}
            if chars.next_if_eq(&'"').is_some() {
                while let Some(c) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' => text.extend(chars.next()),
                        c => text.push(c),
                    }
                }
            } else {
                while let Some(c) = chars.next_if(|c| *c != ',') {
                    text.push(c);
                }
                text = text.trim().to_owned();
            }
            match key.trim().to_ascii_lowercase().as_str() {
                "realm" => out.realm = text,
                "nonce" => out.nonce = text,
                "opaque" => out.opaque = Some(text),
                "qop" => out.qop = text.split(',').any(|q| q.trim().eq_ignore_ascii_case("auth")),
                "algorithm" => match text.to_ascii_uppercase().as_str() {
                    "MD5" => {}
                    "SHA-256" => out.sha256 = true,
                    _ => return None,
                },
                _ => {}
            }
        }
        (!out.nonce.is_empty()).then_some(out)
    }

    fn answer(&mut self, user: &str, secret: &Secret, method: &str, path: &str) -> String {
        self.count += 1;
        self.answer_with(user, secret, method, path, &super::tls::hex(&super::random::<8>()))
    }

    fn answer_with(&self, user: &str, secret: &Secret, method: &str, path: &str, cnonce: &str) -> String {
        let hash = |text: String| if self.sha256 { super::tls::sha256(text.as_bytes()) } else { md5(text.as_bytes()) };
        let who = hash(format!("{user}:{}:{}", self.realm, secret.expose()));
        let what = hash(format!("{method}:{path}"));
        let count = format!("{:08x}", self.count);
        let response = if self.qop {
            hash(format!("{who}:{}:{count}:{cnonce}:auth:{what}", self.nonce))
        } else {
            hash(format!("{who}:{}:{what}", self.nonce))
        };
        let plain = |text: &str| text.replace('\\', "\\\\").replace('"', "\\\"");
        let mut out = format!(
            "Digest username=\"{}\", realm=\"{}\", nonce=\"{}\", uri=\"{path}\", response=\"{response}\"",
            plain(user),
            plain(&self.realm),
            plain(&self.nonce)
        );
        if self.sha256 {
            out += ", algorithm=SHA-256";
        }
        if self.qop {
            out += &format!(", qop=auth, nc={count}, cnonce=\"{cnonce}\"");
        }
        if let Some(opaque) = &self.opaque {
            out += &format!(", opaque=\"{}\"", plain(opaque));
        }
        out
    }
}

/// MD5 as lower case hex. Printers ask for it; it protects nothing.
pub fn md5(bytes: &[u8]) -> String {
    super::tls::hex(&Md5::digest(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn digest_examples_of_the_standards() {
        // RFC 2617, 3.5
        let challenge = Challenge {
            count: 1,
            ..Challenge::read(
                r#"Digest realm="testrealm@host.com", qop="auth,auth-int", nonce="dcd98b7102dd2f0e8b11d0f600bfb0c093", opaque="5ccc069c403ebaf9f0171e9517f40e41""#,
            )
            .unwrap()
        };
        let out = challenge.answer_with("Mufasa", &Secret::new("Circle Of Life"), "GET", "/dir/index.html", "0a4f113b");
        assert!(out.contains(r#"response="6629fae49393a05397450978507c4ef1""#), "{out}");
        assert!(out.contains("nc=00000001, cnonce=\"0a4f113b\"") && out.contains("opaque=\"5ccc069c403ebaf9f0171e9517f40e41\""));
        // RFC 7616, 3.9.1
        for (algorithm, response) in
            [("MD5", "8ca523f5e9506fed4657c9700eebdbec"), ("SHA-256", "753927fa0e85d155564e2e272a28d1802ca10daf4496794697cf8db5856cb6c1")]
        {
            let text = format!(
                r#"Digest realm="http-auth@example.org", qop="auth, auth-int", algorithm={algorithm}, nonce="7ypf/xlj9XXwfDPEoM4URrv/xwf94BcCAzFZH4GiTo0v", opaque="FQhe/qaU925kfnzjCev0ciny7QMkPqMAFRtzCUYo5tdS""#
            );
            let challenge = Challenge { count: 1, ..Challenge::read(&text).unwrap() };
            let out = challenge.answer_with(
                "Mufasa",
                &Secret::new("Circle of Life"),
                "GET",
                "/dir/index.html",
                "f2/wE4q74E6zIJEtWaHKaf5wv/H5QzzpXusqGemxURZJ",
            );
            assert!(out.contains(&format!("response=\"{response}\"")), "{out}");
        }
    }

    #[test]
    fn odd_challenges() {
        assert!(Challenge::read("Basic realm=\"x\"").is_none());
        assert!(Challenge::read("Digest realm=\"x\"").is_none());
        assert!(Challenge::read("Digest algorithm=SHA-512-256, nonce=a").is_none());
        assert!(Challenge::read("").is_none());
        let c = Challenge::read("digest nonce=abc , realm = \"a \\\" b\",stale=false").unwrap();
        assert_eq!((c.nonce.as_str(), c.realm.as_str(), c.qop), ("abc", "a \" b", false));
    }

    #[test]
    fn heads() {
        assert!(Head::read(b"HTTP/1.1 200 OK\r\nA: b\r\n").unwrap().is_none());
        let (head, length) = Head::read(b"HTTP/1.1 200 OK\r\nContent-Length : 5\r\nbad header\r\nX:\r\n\r\nhello").unwrap().unwrap();
        assert_eq!((head.status, head.header("content-length"), length), (200, Some("5"), 17 + 20 + 12 + 4 + 2));
        assert_eq!(Head::read(b"SSH-2.0-OpenSSH\r\n\r\n").unwrap_err().kind, Kind::WrongPrinter);
    }

    #[test]
    fn words_of_printers() {
        let say = |status, body: &str| Reply { status, headers: vec![], body: body.into(), moved: None }.error();
        let error = say(409, r#"{"error":{"code":409,"message":"Printer is busy","traceback":"x"}}"#);
        assert_eq!((error.kind, error.detail.as_str()), (Kind::Busy, "HTTP 409: Printer is busy"));
        assert_eq!(say(404, "<html>x</html>").detail, "HTTP 404: (a web page)");
        assert_eq!(say(403, "").kind, Kind::Secret);
        assert_eq!(say(507, r#"{"title":"Full"}"#).kind, Kind::Full);
        assert_eq!(say(999, "").kind, Kind::Protocol);
    }

    proptest! {
        #[test]
        fn heads_and_challenges_never_panic(bytes in proptest::collection::vec(any::<u8>(), 0..300), text in ".{0,200}") {
            let _ = Head::read(&bytes);
            let _ = Head::read(&[b"HTTP/1.1 200 OK\r\n", bytes.as_slice()].concat());
            let _ = Challenge::read(&text);
            let _ = Challenge::read(&format!("Digest {text}"));
        }
    }
}
