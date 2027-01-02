//! WebSocket client (RFC 6455), as much as printers need: text and binary messages, in pieces or whole.

use super::http::{Head, Http};
use super::watch::{Out, Watcher};
use super::{Conn, tls};
use crate::error::{Error, Kind, Result};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use std::io::Write;
use std::time::{Duration, Instant};

const MARK: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    Text(String),
    Binary(Vec<u8>),
}

pub struct Ws {
    conn: Conn,
    buf: Vec<u8>,
    /// The parts of a message that came in pieces: first code, bytes so far.
    part: Option<(u8, Vec<u8>)>,
    max: usize,
    watch: Watcher,
    pub heard: Instant,
}

/// One frame as it is on the wire.
#[derive(Debug, PartialEq)]
pub struct Frame {
    pub last: bool,
    pub code: u8,
    pub body: Vec<u8>,
}

fn broken(why: impl Into<String>) -> Error {
    Error::new(Kind::Protocol).detail(format!("WebSocket: {}", why.into()))
}

impl Frame {
    /// Takes one frame off the front of `buf`. `Ok(None)`: more is needed.
    pub fn take(buf: &mut Vec<u8>, max: usize) -> Result<Option<Self>> {
        let [first, second, ..] = buf[..] else { return Ok(None) };
        if first & 0x70 != 0 {
            return Err(broken("unknown extension"));
        }
        let (code, last) = (first & 0x0f, first & 0x80 != 0);
        let masked = second & 0x80 != 0;
        let (length, mut at) = match second & 0x7f {
            126 => match buf.get(2..4) {
                Some(b) => (u64::from(u16::from_be_bytes([b[0], b[1]])), 4),
                None => return Ok(None),
            },
            127 => match buf.get(2..10).and_then(|b| b.try_into().ok()) {
                Some(b) => (u64::from_be_bytes(b), 10),
                None => return Ok(None),
            },
            short => (u64::from(short), 2),
        };
        if code >= 8 && (length > 125 || !last) {
            return Err(broken("control message too long"));
        }
        if length > max as u64 {
            return Err(broken(format!("message of {length} bytes")));
        }
        let mut mask = [0; 4];
        if masked {
            match buf.get(at..at + 4) {
                Some(b) => mask.copy_from_slice(b),
                None => return Ok(None),
            }
            at += 4;
        }
        let end = at + length as usize;
        if buf.len() < end {
            return Ok(None);
        }
        let mut body = buf[at..end].to_vec();
        if masked {
            body.iter_mut().enumerate().for_each(|(i, b)| *b ^= mask[i % 4]);
        }
        buf.drain(..end);
        Ok(Some(Self { last, code, body }))
    }

    /// A whole frame with a mask, as clients have to send them.
    pub fn write(code: u8, body: &[u8], mask: [u8; 4]) -> Vec<u8> {
        let mut out = Vec::with_capacity(body.len() + 14);
        out.push(0x80 | code);
        match body.len() {
            n if n < 126 => out.push(0x80 | n as u8),
            n if n <= 0xffff => {
                out.push(0x80 | 126);
                out.extend_from_slice(&(n as u16).to_be_bytes());
            }
            n => {
                out.push(0x80 | 127);
                out.extend_from_slice(&(n as u64).to_be_bytes());
            }
        }
        out.extend_from_slice(&mask);
        out.extend(body.iter().enumerate().map(|(i, b)| b ^ mask[i % 4]));
        out
    }
}

impl Ws {
    /// Opens `path` on the place `http` talks to, with its sign-in. `max` limits the size of one message.
    pub fn open(http: &Http, path: &str, protocol: Option<&str>, max: usize) -> Result<Self> {
        let key = STANDARD.encode(super::random::<16>());
        let mut request = http
            .get(path)
            .header("Upgrade", "websocket")
            .header("Connection", "Upgrade")
            .header("Sec-WebSocket-Version", "13")
            .header("Sec-WebSocket-Key", key.as_str());
        if let Some(protocol) = protocol {
            request = request.header("Sec-WebSocket-Protocol", protocol);
        }
        let (head, stream, _) = request.open()?;
        if head.status != 101 {
            return Err(refused(&head));
        }
        if head.header("Sec-WebSocket-Accept") != Some(accept(&key).as_str()) {
            return Err(Error::new(Kind::WrongPrinter).detail("WebSocket: wrong answer to the greeting"));
        }
        let (conn, buf) = stream.into_parts();
        Ok(Self { conn, buf, part: None, max, watch: http.net.watch.clone(), heard: Instant::now() })
    }

    pub fn send_text(&mut self, text: &str) -> Result<()> {
        self.watch.goes(Out::Words(text))?;
        self.send(1, text.as_bytes())
    }

    /// Asks for a sign of life.
    pub fn ping(&mut self) -> Result<()> {
        self.send(9, b"")
    }

    fn send(&mut self, code: u8, body: &[u8]) -> Result<()> {
        self.conn.write_all(&Frame::write(code, body, super::random())).map_err(Error::from)?;
        self.conn.flush().map_err(Error::from)
    }

    /// The next message, if one comes within `wait`.
    pub fn next(&mut self, wait: Duration) -> Result<Option<Message>> {
        let end = Instant::now() + wait;
        loop {
            while let Some(frame) = Frame::take(&mut self.buf, self.max)? {
                if let Some(message) = self.handle(frame)? {
                    self.watch.came("ws", 0, match &message {
                        Message::Text(text) => text.as_bytes(),
                        Message::Binary(bytes) => bytes,
                    });
                    return Ok(Some(message));
                }
            }
            let mut piece = [0; 16 * 1024];
            match self.conn.read_within(&mut piece, end.saturating_duration_since(Instant::now()))? {
                Some(0) => return Err(Error::new(Kind::Lost).detail("WebSocket: the printer hung up")),
                Some(count) => {
                    self.heard = Instant::now();
                    self.buf.extend_from_slice(&piece[..count]);
                }
                None => return Ok(None),
            }
        }
    }

    fn handle(&mut self, frame: Frame) -> Result<Option<Message>> {
        let (code, body) = match frame.code {
            0 => {
                let Some((code, mut body)) = self.part.take() else { return Err(broken("a piece without a beginning")) };
                if body.len() + frame.body.len() > self.max {
                    return Err(broken("message too long"));
                }
                body.extend_from_slice(&frame.body);
                (code, body)
            }
            1 | 2 => {
                if self.part.is_some() {
                    return Err(broken("a new message inside another"));
                }
                (frame.code, frame.body)
            }
            8 => {
                let code = frame.body.get(..2).map_or(0, |b| u16::from_be_bytes([b[0], b[1]]));
                let _ = self.send(8, frame.body.get(..2).unwrap_or_default());
                return Err(Error::new(Kind::Lost).detail(format!("WebSocket: closed by the printer ({code})")));
            }
            9 => {
                self.send(10, &frame.body)?;
                return Ok(None);
            }
            10 => return Ok(None),
            code => return Err(broken(format!("unknown code {code}"))),
        };
        if !frame.last {
            self.part = Some((code, body));
            return Ok(None);
        }
        Ok(Some(if code == 1 {
            // wrong letters in one name must not cost the connection
            Message::Text(String::from_utf8(body).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned()))
        } else {
            Message::Binary(body)
        }))
    }

    pub fn conn(&mut self) -> &mut Conn {
        &mut self.conn
    }

    pub fn close(mut self) {
        let _ = self.send(8, &1000u16.to_be_bytes());
        self.conn.close();
    }
}

fn refused(head: &Head) -> Error {
    let kind = match head.status {
        401 | 403 => Kind::Secret,
        503 => Kind::Busy,
        _ => Kind::WrongPrinter,
    };
    Error::new(kind).detail(format!("WebSocket: HTTP {}", head.status))
}

/// What a server has to say to `key`.
pub fn accept(key: &str) -> String {
    let digest = ring::digest::digest(&ring::digest::SHA1_FOR_LEGACY_USE_ONLY, format!("{key}{MARK}").as_bytes());
    debug_assert_eq!(tls::hex(digest.as_ref()).len(), 40);
    STANDARD.encode(digest.as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn example_of_the_standard() {
        assert_eq!(accept("dGhlIHNhbXBsZSBub25jZQ=="), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
        let hello = Frame::write(1, b"Hello", [0x37, 0xfa, 0x21, 0x3d]);
        assert_eq!(hello, [0x81, 0x85, 0x37, 0xfa, 0x21, 0x3d, 0x7f, 0x9f, 0x4d, 0x51, 0x58]);
        let mut plain = vec![0x81, 0x05, 0x48, 0x65, 0x6c, 0x6c, 0x6f, 0x99];
        assert_eq!(Frame::take(&mut plain, 100).unwrap().unwrap().body, b"Hello");
        assert_eq!(plain, [0x99]);
    }

    #[test]
    fn what_is_not_accepted() {
        assert!(Frame::take(&mut vec![0xc1, 0], 100).is_err(), "extension bits");
        assert!(Frame::take(&mut vec![0x09, 0], 100).is_err(), "ping in pieces");
        assert!(Frame::take(&mut vec![0x89, 126, 0, 126], 1000).is_err(), "long ping");
        assert!(Frame::take(&mut vec![0x82, 127, 0xff, 0, 0, 0, 0, 0, 0, 0], 1000).is_err(), "huge");
        assert!(Frame::take(&mut vec![0x82, 101], 100).is_err(), "over the limit");
        assert!(Frame::take(&mut vec![0x82, 127, 0, 0], 100).unwrap().is_none());
    }

    proptest! {
        #[test]
        fn frames_come_back(code in 1u8..=2, body in proptest::collection::vec(any::<u8>(), 0..70_000), mask: [u8; 4], cut in 0usize..200) {
            let wire = Frame::write(code, &body, mask);
            let mut half = wire[..cut.min(wire.len() - 1)].to_vec();
            prop_assert!(Frame::take(&mut half, 1 << 20).unwrap().is_none());
            let mut whole = wire;
            prop_assert_eq!(Frame::take(&mut whole, 1 << 20).unwrap(), Some(Frame { last: true, code, body }));
            prop_assert!(whole.is_empty());
        }

        #[test]
        fn any_bytes_are_handled(mut bytes in proptest::collection::vec(any::<u8>(), 0..200)) {
            for _ in 0..200 {
                let before = bytes.len();
                match Frame::take(&mut bytes, 1000) {
                    Ok(Some(_)) => prop_assert!(bytes.len() < before),
                    _ => break,
                }
            }
        }
    }
}
