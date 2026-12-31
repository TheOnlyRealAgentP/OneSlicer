//! The server side of MQTT 3.1.1 for one client, written from the standard and not from our client.

use super::Bench;
use super::http::Line;
use std::io::{self, ErrorKind};
use std::time::{Duration, Instant};

pub type Out = Vec<(String, Vec<u8>)>;

pub trait Handler {
    /// 0 lets the client in; 4 and 5 mean a wrong password, 3 that there is no place.
    fn greet(&mut self, client: &str, user: &str, password: &str) -> u8;
    /// A message came in. Returns what is sent in answer.
    fn message(&mut self, topic: &str, body: &[u8]) -> Out;
    /// Called every few milliseconds.
    fn tick(&mut self) -> Out;
    /// Ends the connection when true.
    fn hang_up(&mut self) -> bool {
        false
    }
}

fn bad(why: &str) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, why.to_owned())
}

/// Splits one packet off the buffer: first byte and body.
fn split(buf: &mut Vec<u8>) -> io::Result<Option<(u8, Vec<u8>)>> {
    let (mut size, mut shift, mut at) = (0usize, 0, 1);
    loop {
        let Some(byte) = buf.get(at) else { return Ok(None) };
        size += usize::from(byte & 127) << shift;
        shift += 7;
        at += 1;
        if byte & 128 == 0 {
            break;
        }
        if at > 5 {
            return Err(bad("length"));
        }
    }
    if buf.len() < at + size {
        return Ok(None);
    }
    let first = buf[0];
    let body = buf[at..at + size].to_vec();
    buf.drain(..at + size);
    Ok(Some((first, body)))
}

fn word(body: &[u8], at: &mut usize) -> io::Result<String> {
    let size = body.get(*at..*at + 2).ok_or_else(|| bad("text"))?;
    let size = usize::from(size[0]) * 256 + usize::from(size[1]);
    let text = body.get(*at + 2..*at + 2 + size).ok_or_else(|| bad("text"))?;
    *at += 2 + size;
    String::from_utf8(text.to_vec()).map_err(|_| bad("letters"))
}

fn send(line: &mut dyn Line, first: u8, body: &[u8]) -> io::Result<()> {
    let mut out = vec![first];
    let mut size = body.len();
    while size > 127 {
        out.push((size & 127) as u8 | 128);
        size >>= 7;
    }
    out.push(size as u8);
    out.extend_from_slice(body);
    line.write_all(&out)?;
    line.flush()
}

fn publish(line: &mut dyn Line, topics: &[String], out: Out) -> io::Result<()> {
    for (topic, body) in out {
        // clients only hear what they asked for
        if topics.contains(&topic) {
            let mut packet = (topic.len() as u16).to_be_bytes().to_vec();
            packet.extend_from_slice(topic.as_bytes());
            packet.extend_from_slice(&body);
            send(line, 0x30, &packet)?;
        }
    }
    Ok(())
}

/// Serves one connection whose reads give up after a few milliseconds.
pub fn serve(line: &mut dyn Line, bench: &Bench, handler: &mut dyn Handler) -> io::Result<()> {
    let mut buf = Vec::new();
    let mut topics: Vec<String> = Vec::new();
    let mut welcome = false;
    let mut alive = Duration::from_secs(60);
    let mut heard = Instant::now();
    let mut told_nonsense = false;
    loop {
        while let Some((first, body)) = split(&mut buf)? {
            heard = Instant::now();
            let kind = first >> 4;
            if !welcome && kind != 1 {
                return Err(bad("no greeting"));
            }
            match kind {
                1 => {
                    let mut at = 0;
                    if word(&body, &mut at)? != "MQTT" || body.get(at) != Some(&4) {
                        return Err(bad("version"));
                    }
                    let flags = *body.get(at + 1).ok_or_else(|| bad("flags"))?;
                    if flags & 1 != 0 || flags & 2 == 0 {
                        return Err(bad("flags"));
                    }
                    let seconds = body.get(at + 2..at + 4).ok_or_else(|| bad("time"))?;
                    alive = Duration::from_secs(u64::from(seconds[0]) * 256 + u64::from(seconds[1]));
                    at += 4;
                    let client = word(&body, &mut at)?;
                    let user = if flags & 128 != 0 { word(&body, &mut at)? } else { String::new() };
                    let password = if flags & 64 != 0 { word(&body, &mut at)? } else { String::new() };
                    let code = handler.greet(&client, &user, &password);
                    send(line, 0x20, &[0, code])?;
                    if code != 0 {
                        return Ok(());
                    }
                    welcome = true;
                }
                3 => {
                    let mut at = 0;
                    let topic = word(&body, &mut at)?;
                    if first & 6 != 0 {
                        let number = body.get(at..at + 2).ok_or_else(|| bad("number"))?.to_vec();
                        at += 2;
                        send(line, 0x40, &number)?;
                    }
                    let out = handler.message(&topic, &body[at..]);
                    publish(line, &topics, out)?;
                }
                8 => {
                    if first & 15 != 2 {
                        return Err(bad("flags of a subscription"));
                    }
                    let mut answer = body.get(..2).ok_or_else(|| bad("number"))?.to_vec();
                    let mut at = 2;
                    while at < body.len() {
                        topics.push(word(&body, &mut at)?);
                        at += 1;
                        answer.push(0);
                    }
                    send(line, 0x90, &answer)?;
                }
                12 => send(line, 0xd0, &[])?,
                14 => return Ok(()),
                _ => {}
            }
        }
        if handler.hang_up() || (welcome && heard.elapsed() > alive + alive / 2) {
            return Ok(());
        }
        if welcome {
            let faults = bench.faults();
            if (faults.odd || faults.huge) && !told_nonsense && !topics.is_empty() {
                told_nonsense = true;
                for topic in &topics {
                    let nonsense: Out = super::ODD.iter().map(|text| (topic.clone(), text.as_bytes().to_vec())).collect();
                    publish(line, &topics, nonsense)?;
                    publish(line, &topics, vec![(topic.clone(), vec![0xff, 0xfe, 0])])?;
                }
                if faults.huge {
                    let mut first = vec![0x30, 0xff, 0xff, 0xff, 0x7f];
                    first.extend_from_slice(&[b' '; 4096]);
                    line.write_all(&first)?;
                    line.flush()?;
                }
            }
            let out = handler.tick();
            publish(line, &topics, out)?;
        }
        let mut piece = [0; 4096];
        match line.read(&mut piece) {
            Ok(0) => return Ok(()),
            Ok(count) => buf.extend_from_slice(&piece[..count]),
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(e) => return Err(e),
        }
    }
}
