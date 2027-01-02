//! A small web server for the stand-ins.

use super::Bench;
use serde_json::{Value, json};
use std::io::{self, Read, Write};
use std::thread;

/// Anything a connection can be: plain or encrypted.
pub trait Line: Read + Write {}
impl<T: Read + Write> Line for T {}

/// One request with its headers read; the body is still on the line.
pub struct Request<'a> {
    pub method: String,
    pub path: String,
    pub query: Vec<(String, String)>,
    pub headers: Vec<(String, String)>,
    pub size: u64,
    pub line: Body<'a>,
}

/// The body of a request, starting with what came along with the headers.
pub struct Body<'a> {
    line: &'a mut dyn Line,
    early: Vec<u8>,
    at: usize,
    left: u64,
}

impl Read for Body<'_> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let want = usize::try_from(self.left).unwrap_or(usize::MAX).min(out.len());
        if want == 0 {
            return Ok(0);
        }
        let count = if self.at < self.early.len() {
            let count = want.min(self.early.len() - self.at);
            out[..count].copy_from_slice(&self.early[self.at..self.at + count]);
            self.at += count;
            count
        } else {
            self.line.read(&mut out[..want])?
        };
        self.left -= count as u64;
        Ok(count)
    }
}

pub struct Reply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Reply {
    pub fn new(status: u16, kind: &str, body: impl Into<Vec<u8>>) -> Self {
        Self { status, headers: vec![("Content-Type".into(), kind.into())], body: body.into() }
    }

    pub fn json(status: u16, value: &Value) -> Self {
        Self::new(status, "application/json", value.to_string())
    }

    pub fn empty(status: u16) -> Self {
        Self { status, headers: Vec::new(), body: Vec::new() }
    }

    pub fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }
}

pub fn percent(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let code = bytes.get(i + 1..i + 3).and_then(|c| std::str::from_utf8(c).ok()).and_then(|c| u8::from_str_radix(c, 16).ok());
        match (bytes[i], code) {
            (b'%', Some(byte)) => {
                out.push(byte);
                i += 3;
            }
            (byte, _) => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

impl Request<'_> {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(key, _)| key.eq_ignore_ascii_case(name)).map(|(_, value)| value.as_str())
    }

    pub fn arg(&self, name: &str) -> Option<&str> {
        self.query.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str())
    }

    /// The whole body, for small ones.
    pub fn text(&mut self) -> io::Result<String> {
        let mut out = String::new();
        (&mut self.line).take(1 << 20).read_to_string(&mut out)?;
        Ok(out)
    }

    pub fn value(&mut self) -> io::Result<Value> {
        Ok(serde_json::from_str(&self.text()?).unwrap_or(Value::Null))
    }

    /// The fields and the one file of a form. `None`: a fault says to hang up.
    pub fn form(&mut self, bench: &Bench) -> io::Result<Option<Form>> {
        let bad = || io::Error::new(io::ErrorKind::InvalidData, "bad form");
        let mark = self
            .header("Content-Type")
            .and_then(|t| t.split_once("boundary="))
            .map(|(_, m)| m.trim_matches('"').to_owned())
            .ok_or_else(bad)?;
        let size = self.size;
        let Some(body) = super::take_file(&mut self.line, size, bench)? else { return Ok(None) };
        let mut out = Form::default();
        let first = format!("--{mark}");
        let between = format!("\r\n--{mark}");
        let mut rest = body.strip_prefix(first.as_bytes()).ok_or_else(bad)?;
        while !rest.starts_with(b"--") {
            rest = rest.strip_prefix(b"\r\n").ok_or_else(bad)?;
            let head_end = rest.windows(4).position(|w| w == b"\r\n\r\n").ok_or_else(bad)?;
            let head = String::from_utf8_lossy(&rest[..head_end]).into_owned();
            let data = &rest[head_end + 4..];
            let end = data.windows(between.len()).position(|w| w == between.as_bytes()).ok_or_else(bad)?;
            let value = &data[..end];
            let word = |key: &str| head.split_once(&format!("{key}=\"")).and_then(|(_, r)| r.split('"').next()).map(str::to_owned);
            let name = head.split_once(" name=\"").and_then(|(_, r)| r.split('"').next()).unwrap_or_default().to_owned();
            match word("filename") {
                Some(file) => out.file = Some((name, file, value.to_vec())),
                None => out.fields.push((name, String::from_utf8_lossy(value).into_owned())),
            }
            rest = &data[end + between.len()..];
        }
        Ok(Some(out))
    }
}

#[derive(Debug, Default)]
pub struct Form {
    pub fields: Vec<(String, String)>,
    /// Field, file name, contents.
    pub file: Option<(String, String, Vec<u8>)>,
}

impl Form {
    pub fn get(&self, name: &str) -> Option<&str> {
        self.fields.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str())
    }
}

/// Answers one request. `handle` returns `None` to hang up without an answer.
pub fn serve(line: &mut dyn Line, bench: &Bench, handle: impl FnOnce(&mut Request<'_>) -> io::Result<Option<Reply>>) -> io::Result<()> {
    let mut buf = Vec::new();
    let mut piece = [0; 4096];
    let end = loop {
        if let Some(end) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break end + 4;
        }
        let count = line.read(&mut piece)?;
        if count == 0 || buf.len() > 100_000 {
            return Ok(());
        }
        buf.extend_from_slice(&piece[..count]);
    };
    let head = String::from_utf8_lossy(&buf[..end]).into_owned();
    let mut lines = head.lines();
    let mut first = lines.next().unwrap_or_default().split(' ');
    let (method, target) = (first.next().unwrap_or_default().to_owned(), first.next().unwrap_or_default());
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let pairs = query.split('&').filter(|p| !p.is_empty()).map(|p| p.split_once('=').unwrap_or((p, "")));
    let query = pairs.map(|(k, v)| (percent(k), percent(v))).collect();
    let path = percent(path);
    let headers: Vec<(String, String)> =
        lines.filter_map(|l| l.split_once(':')).map(|(k, v)| (k.to_owned(), v.trim().to_owned())).collect();
    let size = headers.iter().find(|(k, _)| k.eq_ignore_ascii_case("Content-Length")).and_then(|(_, v)| v.parse().ok()).unwrap_or(0);
    let mut request = Request { method, path, query, headers, size, line: Body { line, early: buf.split_off(end), at: 0, left: size } };
    let faults = bench.faults();
    if let Some(slow) = faults.slow {
        thread::sleep(slow);
    }
    // a page of another address: only the one that was allowed, everybody else is refused before anything happens
    let origin = request.header("Origin").map(str::to_owned);
    let allowed = origin.is_none() || origin == faults.page;
    let wanted = request.header("Access-Control-Request-Headers").unwrap_or_default().to_owned();
    let reply = if !allowed {
        Some(Reply::json(403, &json!({"error": {"code": 403, "message": "Cross Origin Requests Forbidden"}})))
    } else if origin.is_some() && request.method == "OPTIONS" {
        Some(
            Reply::empty(204)
                .header("Access-Control-Allow-Methods", "GET, POST, PUT, DELETE, OPTIONS")
                .header("Access-Control-Allow-Headers", &wanted),
        )
    } else {
        handle(&mut request)?
    };
    let Some(mut reply) = reply else { return Ok(()) };
    if let Some(origin) = origin.filter(|_| allowed) {
        reply = reply.header("Access-Control-Allow-Origin", &origin);
    }
    let body = if faults.huge { vec![b' '; 64 << 20] } else { reply.body };
    let left = request.line.left;
    let Request { line: Body { line, .. }, .. } = request;
    let mut out = format!("HTTP/1.1 {} Whatever\r\n", reply.status);
    for (name, value) in &reply.headers {
        out += &format!("{name}: {value}\r\n");
    }
    out += &format!("Content-Length: {}\r\nConnection: close\r\n\r\n", body.len());
    line.write_all(out.as_bytes())?;
    line.write_all(&body)?;
    line.flush()?;
    // an answer in the middle of a file would get lost if the door was shut on the rest; good servers read on for a while
    let mut rest = [0; 16 * 1024];
    let mut gone = 0;
    while left > gone {
        match line.read(&mut rest) {
            Ok(count) if count > 0 => gone += count as u64,
            _ => break,
        }
    }
    Ok(())
}

/// Real pictures for screens that show them: every `.jpg` in the folder `STANDIN_PICTURES`, one after the other.
fn real_pictures() -> Vec<Vec<u8>> {
    let Some(folder) = std::env::var_os("STANDIN_PICTURES") else { return Vec::new() };
    let mut names: Vec<_> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path()).collect();
    names.retain(|n| n.extension().is_some_and(|e| e == "jpg"));
    names.sort();
    names.iter().filter_map(|n| std::fs::read(n).ok()).collect()
}

/// An endless row of pictures, as many small web cameras send it.
pub fn pictures(line: &mut dyn Line, bench: &Bench, mark: &str) -> io::Result<()> {
    line.write_all(
        format!("HTTP/1.0 200 OK\r\nServer: Pictures\r\nContent-Type: multipart/x-mixed-replace;boundary={mark}\r\n\r\n").as_bytes(),
    )?;
    let real = real_pictures();
    for id in 0.. {
        let picture = if real.is_empty() { crate::camera::test_picture(id) } else { real[id as usize % real.len()].clone() };
        line.write_all(format!("--{mark}\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n", picture.len()).as_bytes())?;
        line.write_all(&picture)?;
        line.write_all(b"\r\n")?;
        line.flush()?;
        if bench.stop.wait(std::time::Duration::from_millis(if real.is_empty() { 20 } else { 120 })).is_err() {
            break;
        }
    }
    Ok(())
}
