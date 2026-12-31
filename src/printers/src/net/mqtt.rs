//! MQTT 3.1.1 client, as much as printers need: clean sessions, quality 0 and 1.

use super::Conn;
use crate::error::{Error, Kind, Result};
use crate::secret::Secret;
use std::collections::VecDeque;
use std::io::Write;
use std::time::{Duration, Instant};

/// A packet as it is on the wire.
#[derive(Debug, PartialEq)]
pub struct Packet {
    pub kind: u8,
    pub flags: u8,
    pub body: Vec<u8>,
}

pub const CONNECT: u8 = 1;
pub const CONNACK: u8 = 2;
pub const PUBLISH: u8 = 3;
pub const PUBACK: u8 = 4;
pub const SUBSCRIBE: u8 = 8;
pub const SUBACK: u8 = 9;
pub const PINGREQ: u8 = 12;
pub const PINGRESP: u8 = 13;
pub const DISCONNECT: u8 = 14;

fn broken(why: impl Into<String>) -> Error {
    Error::new(Kind::Protocol).detail(format!("MQTT: {}", why.into()))
}

impl Packet {
    pub fn new(kind: u8, flags: u8, body: Vec<u8>) -> Self {
        Self { kind, flags, body }
    }

    /// Takes one packet off the front of `buf`. `Ok(None)`: more is needed.
    pub fn take(buf: &mut Vec<u8>, max: usize) -> Result<Option<Self>> {
        let mut length = 0usize;
        for i in 0..4 {
            let Some(&byte) = buf.get(1 + i) else { return Ok(None) };
            length |= usize::from(byte & 0x7f) << (7 * i);
            if byte & 0x80 == 0 {
                if length > max {
                    return Err(broken(format!("message of {length} bytes")));
                }
                let start = 2 + i;
                if buf.len() < start + length {
                    return Ok(None);
                }
                let packet = Self { kind: buf[0] >> 4, flags: buf[0] & 0x0f, body: buf[start..start + length].to_vec() };
                buf.drain(..start + length);
                return Ok(Some(packet));
            }
        }
        Err(broken("bad length"))
    }

    pub fn write(&self) -> Vec<u8> {
        let mut out = vec![self.kind << 4 | self.flags];
        let mut length = self.body.len();
        loop {
            let byte = (length % 128) as u8;
            length /= 128;
            out.push(if length > 0 { byte | 0x80 } else { byte });
            if length == 0 {
                break;
            }
        }
        out.extend_from_slice(&self.body);
        out
    }
}

/// Adds a text with its length in front.
pub fn put(out: &mut Vec<u8>, text: &str) {
    let bytes = &text.as_bytes()[..text.len().min(0xffff)];
    out.extend_from_slice(&(bytes.len() as u16).to_be_bytes());
    out.extend_from_slice(bytes);
}

/// Takes a text with its length in front off `bytes`.
pub fn get<'a>(bytes: &mut &'a [u8]) -> Option<&'a [u8]> {
    let length = usize::from(u16::from_be_bytes([*bytes.first()?, *bytes.get(1)?]));
    let text = bytes.get(2..2 + length)?;
    *bytes = &bytes[2 + length..];
    Some(text)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub topic: String,
    pub body: Vec<u8>,
}

/// The parts of a PUBLISH packet: the message, and its number when it wants a receipt.
pub fn message(packet: &Packet) -> Result<(Message, Option<u16>)> {
    let mut rest = packet.body.as_slice();
    let topic = get(&mut rest).ok_or_else(|| broken("bad message"))?;
    let topic = String::from_utf8_lossy(topic).into_owned();
    let number = match packet.flags >> 1 & 3 {
        0 => None,
        _ => {
            let number = rest.get(..2).ok_or_else(|| broken("bad message"))?;
            let number = u16::from_be_bytes([number[0], number[1]]);
            rest = &rest[2..];
            Some(number)
        }
    };
    Ok((Message { topic, body: rest.to_vec() }, number))
}

pub struct Greeting<'a> {
    pub client: &'a str,
    pub user: &'a str,
    pub password: &'a Secret,
    /// The printer hangs up after one and a half times this without a word from us.
    pub alive: Duration,
}

pub struct Mqtt {
    conn: Conn,
    buf: Vec<u8>,
    waiting: VecDeque<Message>,
    number: u16,
    alive: Duration,
    max: usize,
    sent: Instant,
    pub heard: Instant,
}

impl Mqtt {
    /// Signs in on an open connection.
    pub fn open(conn: Conn, greeting: &Greeting, max: usize) -> Result<Self> {
        let now = Instant::now();
        let mut out =
            Self { conn, buf: Vec::new(), waiting: VecDeque::new(), number: 0, alive: greeting.alive, max, sent: now, heard: now };
        let mut body = Vec::new();
        put(&mut body, "MQTT");
        // version 4; name, password, clean session
        body.extend_from_slice(&[4, 0xc2]);
        body.extend_from_slice(&(greeting.alive.as_secs().min(0xffff) as u16).to_be_bytes());
        for text in [greeting.client, greeting.user, greeting.password.expose()] {
            put(&mut body, text);
        }
        out.send(CONNECT, 0, body)?;
        let answer = out.expect(CONNACK, None)?;
        match answer.body.get(1) {
            Some(0) => Ok(out),
            Some(4 | 5) => Err(Error::new(Kind::Secret).detail("MQTT: sign-in refused")),
            Some(code) => Err(Error::new(Kind::Busy).detail(format!("MQTT: not let in ({code})"))),
            None => Err(broken("short answer to the greeting")),
        }
    }

    fn send(&mut self, kind: u8, flags: u8, body: Vec<u8>) -> Result<()> {
        self.conn.write_all(&Packet::new(kind, flags, body).write()).map_err(Error::from)?;
        self.sent = Instant::now();
        self.conn.flush().map_err(Error::from)
    }

    fn number(&mut self) -> u16 {
        self.number = self.number.checked_add(1).unwrap_or(1);
        self.number
    }

    pub fn subscribe(&mut self, topics: &[&str]) -> Result<()> {
        let number = self.number();
        let mut body = number.to_be_bytes().to_vec();
        for topic in topics {
            put(&mut body, topic);
            body.push(0);
        }
        self.send(SUBSCRIBE, 2, body)?;
        let answer = self.expect(SUBACK, Some(number))?;
        if answer.body.get(2..).is_none_or(|codes| codes.is_empty() || codes.contains(&0x80)) {
            return Err(Error::new(Kind::Refused).detail("MQTT: may not listen"));
        }
        Ok(())
    }

    /// Sends a message without waiting for a receipt.
    pub fn publish(&mut self, topic: &str, body: &[u8], receipt: bool) -> Result<()> {
        let mut out = Vec::with_capacity(topic.len() + body.len() + 4);
        put(&mut out, topic);
        if receipt {
            let number = self.number();
            out.extend_from_slice(&number.to_be_bytes());
        }
        out.extend_from_slice(body);
        self.send(PUBLISH, if receipt { 2 } else { 0 }, out)
    }

    /// The next message, if one comes within `wait`. Keeps the connection alive meanwhile.
    pub fn next(&mut self, wait: Duration) -> Result<Option<Message>> {
        if let Some(message) = self.waiting.pop_front() {
            return Ok(Some(message));
        }
        let end = Instant::now() + wait;
        loop {
            match self.packet(end)? {
                Some(packet) => {
                    if let Some(message) = self.handle(&packet)? {
                        return Ok(Some(message));
                    }
                }
                None => return Ok(None),
            }
        }
    }

    /// Waits for one certain packet; messages that come first are kept for later.
    fn expect(&mut self, kind: u8, number: Option<u16>) -> Result<Packet> {
        const WAITING_MAX: usize = 256;
        let end = Instant::now() + self.conn.idle;
        loop {
            let Some(packet) = self.packet(end)? else {
                return Err(Error::new(Kind::Timeout).detail("MQTT: no answer in time"));
            };
            if packet.kind == kind && number.is_none_or(|n| packet.body.get(..2) == Some(&n.to_be_bytes())) {
                return Ok(packet);
            }
            if let Some(message) = self.handle(&packet)?
                && self.waiting.len() < WAITING_MAX
            {
                self.waiting.push_back(message);
            }
        }
    }

    fn packet(&mut self, end: Instant) -> Result<Option<Packet>> {
        loop {
            if let Some(packet) = Packet::take(&mut self.buf, self.max)? {
                return Ok(Some(packet));
            }
            if self.sent.elapsed() >= self.alive / 2 {
                self.ping()?;
            }
            let mut piece = [0; 16 * 1024];
            match self.conn.read_within(&mut piece, end.saturating_duration_since(Instant::now()))? {
                Some(0) => return Err(Error::new(Kind::Lost).detail("MQTT: the printer hung up")),
                Some(count) => {
                    self.heard = Instant::now();
                    self.buf.extend_from_slice(&piece[..count]);
                }
                None => return Ok(None),
            }
        }
    }

    fn handle(&mut self, packet: &Packet) -> Result<Option<Message>> {
        if packet.kind != PUBLISH {
            // receipts and answers to pings
            return Ok(None);
        }
        let (message, number) = message(packet)?;
        if let Some(number) = number {
            self.send(PUBACK, 0, number.to_be_bytes().to_vec())?;
        }
        Ok(Some(message))
    }

    /// Asks for a sign of life.
    pub fn ping(&mut self) -> Result<()> {
        self.send(PINGREQ, 0, Vec::new())
    }

    pub fn conn(&mut self) -> &mut Conn {
        &mut self.conn
    }

    pub fn close(mut self) {
        let _ = self.send(DISCONNECT, 0, Vec::new());
        self.conn.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn lengths_of_the_standard() {
        for (length, bytes) in
            [(0, vec![0u8]), (127, vec![0x7f]), (128, vec![0x80, 1]), (16_383, vec![0xff, 0x7f]), (16_384, vec![0x80, 0x80, 1])]
        {
            let wire = Packet::new(PUBLISH, 0, vec![7; length]).write();
            assert_eq!(wire[1..=bytes.len()], bytes[..]);
            assert_eq!(wire.len(), 1 + bytes.len() + length);
        }
        assert!(Packet::take(&mut vec![0x30, 0xff, 0xff, 0xff, 0xff, 1], usize::MAX).is_err());
        assert!(Packet::take(&mut vec![0x30, 0xff, 0xff, 0x7f], 1000).is_err());
        assert!(Packet::take(&mut vec![0x30, 0xff], 1000).unwrap().is_none());
    }

    #[test]
    fn odd_messages() {
        for body in [vec![], vec![0], vec![0, 5, b'a'], vec![0xff, 0xff]] {
            assert!(message(&Packet::new(PUBLISH, 0, body)).is_err());
        }
        assert!(message(&Packet::new(PUBLISH, 2, vec![0, 1, b'a', 9])).is_err());
        let (message, number) = message(&Packet::new(PUBLISH, 2, vec![0, 1, b'a', 0, 9, b'x'])).unwrap();
        assert_eq!((message.topic.as_str(), message.body.as_slice(), number), ("a", &b"x"[..], Some(9)));
    }

    proptest! {
        #[test]
        fn packets_come_back(kind in 1u8..15, flags in 0u8..16, body in proptest::collection::vec(any::<u8>(), 0..40_000), cut in 0usize..5) {
            let packet = Packet::new(kind, flags, body);
            let mut wire = packet.write();
            let mut half = wire[..cut.min(wire.len() - 1)].to_vec();
            prop_assert!(Packet::take(&mut half, 1 << 20).unwrap().is_none());
            wire.push(1);
            prop_assert_eq!(Packet::take(&mut wire, 1 << 20).unwrap(), Some(packet));
            prop_assert_eq!(wire, vec![1u8]);
        }

        #[test]
        fn any_bytes_are_handled(mut bytes in proptest::collection::vec(any::<u8>(), 0..200)) {
            while let Ok(Some(packet)) = Packet::take(&mut bytes, 1000) {
                let _ = message(&packet);
            }
        }
    }
}
