//! DNS messages, as much as is needed to find services in the local network (RFC 1035, 6762, 6763).

use std::net::{Ipv4Addr, Ipv6Addr};

pub const A: u16 = 1;
pub const PTR: u16 = 12;
pub const TXT: u16 = 16;
pub const AAAA: u16 = 28;
pub const SRV: u16 = 33;

/// A name as its parts, because the first part of a service name may contain dots.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Name(pub Vec<String>);

impl Name {
    /// Only for names without dots inside a part.
    pub fn new(text: &str) -> Self {
        Self(text.split('.').filter(|p| !p.is_empty()).map(str::to_owned).collect())
    }

    /// Lower case, for comparing.
    pub fn key(&self) -> String {
        self.0.join(".").to_lowercase()
    }

    pub fn is(&self, text: &str) -> bool {
        self.key() == text.to_lowercase().trim_end_matches('.')
    }

    /// The instance part of `Instance._service._tcp.local`.
    pub fn first(&self) -> &str {
        self.0.first().map_or("", String::as_str)
    }

    pub fn ends_with(&self, text: &str) -> bool {
        self.key().ends_with(&format!(".{}", text.to_lowercase()))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Data {
    A(Ipv4Addr),
    Aaaa(Ipv6Addr),
    Ptr(Name),
    Srv { port: u16, host: Name },
    Txt(Vec<(String, String)>),
    Other(u16),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub name: Name,
    pub data: Data,
    pub ttl: u32,
}

/// Records of one message are never more than this, whatever the counters say.
const RECORDS_MAX: usize = 512;

struct Reader<'a> {
    all: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn bytes(&mut self, count: usize) -> Option<&'a [u8]> {
        let out = self.all.get(self.at..self.at.checked_add(count)?)?;
        self.at += count;
        Some(out)
    }

    fn u16(&mut self) -> Option<u16> {
        self.bytes(2).map(|b| u16::from_be_bytes([b[0], b[1]]))
    }

    fn u32(&mut self) -> Option<u32> {
        self.bytes(4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// Follows the pointers to earlier names; they may only point backwards, so this always ends.
    fn name(&mut self) -> Option<Name> {
        let mut parts = Vec::new();
        let mut at = self.at;
        let mut limit = at;
        let mut jumped = false;
        let mut length = 0;
        loop {
            let size = *self.all.get(at)?;
            match size >> 6 {
                0 if size == 0 => {
                    if !jumped {
                        self.at = at + 1;
                    }
                    return Some(Name(parts));
                }
                0 => {
                    let size = usize::from(size);
                    let part = self.all.get(at + 1..at + 1 + size)?;
                    length += size + 1;
                    if length > 255 {
                        return None;
                    }
                    parts.push(String::from_utf8_lossy(part).into_owned());
                    at += 1 + size;
                }
                3 => {
                    let low = *self.all.get(at + 1)?;
                    let to = usize::from(size & 0x3f) << 8 | usize::from(low);
                    if to >= limit {
                        return None;
                    }
                    if !jumped {
                        self.at = at + 2;
                        jumped = true;
                    }
                    limit = to;
                    at = to;
                }
                _ => return None,
            }
        }
    }

    fn record(&mut self) -> Option<Record> {
        let name = self.name()?;
        let kind = self.u16()?;
        let _class = self.u16()?;
        let ttl = self.u32()?;
        let size = usize::from(self.u16()?);
        let start = self.at;
        let body = self.bytes(size)?;
        let end = self.at;
        let data = match kind {
            A => Data::A(Ipv4Addr::from(<[u8; 4]>::try_from(body).ok()?)),
            AAAA => Data::Aaaa(Ipv6Addr::from(<[u8; 16]>::try_from(body).ok()?)),
            PTR | SRV => {
                self.at = start;
                let port = if kind == SRV {
                    self.bytes(4)?;
                    self.u16()?
                } else {
                    0
                };
                let host = self.name()?;
                if self.at > end {
                    return None;
                }
                self.at = end;
                if kind == SRV { Data::Srv { port, host } } else { Data::Ptr(host) }
            }
            TXT => Data::Txt(texts(body)),
            other => Data::Other(other),
        };
        Some(Record { name, data, ttl })
    }
}

/// `key=value` pairs, keys in lower case.
fn texts(mut body: &[u8]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    while let Some((&size, rest)) = body.split_first() {
        let size = usize::from(size).min(rest.len());
        let text = String::from_utf8_lossy(&rest[..size]);
        if let Some((key, value)) = text.split_once('=') {
            out.push((key.to_lowercase(), value.to_owned()));
        }
        body = &rest[size..];
    }
    out
}

/// All records of an answer. A message that breaks off gives what came before. `None`: not an answer.
pub fn read(message: &[u8]) -> Option<Vec<Record>> {
    let mut reader = Reader { all: message, at: 0 };
    let _id = reader.u16()?;
    let flags = reader.u16()?;
    if flags & 0x8000 == 0 {
        return None;
    }
    let questions = reader.u16()?;
    let count = usize::from(reader.u16()?) + usize::from(reader.u16()?) + usize::from(reader.u16()?);
    for _ in 0..questions {
        reader.name()?;
        reader.bytes(4)?;
    }
    let mut out = Vec::new();
    for _ in 0..count.min(RECORDS_MAX) {
        match reader.record() {
            Some(record) => out.push(record),
            None => break,
        }
    }
    Some(out)
}

/// The questions of a message, for programs that answer.
pub fn questions(message: &[u8]) -> Option<Vec<(Name, u16)>> {
    let mut reader = Reader { all: message, at: 0 };
    reader.u16()?;
    if reader.u16()? & 0x8000 != 0 {
        return None;
    }
    let count = reader.u16()?;
    reader.bytes(6)?;
    let mut out = Vec::new();
    for _ in 0..count.min(64) {
        let name = reader.name()?;
        out.push((name, reader.u16()?));
        reader.u16()?;
    }
    Some(out)
}

fn put_name(out: &mut Vec<u8>, name: &Name) {
    for part in &name.0 {
        let mut size = part.len().min(63);
        while !part.is_char_boundary(size) {
            size -= 1;
        }
        out.push(size as u8);
        out.extend_from_slice(&part.as_bytes()[..size]);
    }
    out.push(0);
}

/// A question for several names. The answers may come straight to us instead of to everybody.
pub fn ask(names: &[(Name, u16)]) -> Vec<u8> {
    let mut out = vec![0, 0, 0, 0];
    out.extend_from_slice(&(names.len() as u16).to_be_bytes());
    out.extend_from_slice(&[0; 6]);
    for (name, kind) in names {
        put_name(&mut out, name);
        out.extend_from_slice(&kind.to_be_bytes());
        out.extend_from_slice(&0x8001u16.to_be_bytes());
    }
    out
}

/// An answer with these records, for the printers made of code.
pub fn answer(records: &[Record]) -> Vec<u8> {
    let mut out = vec![0, 0, 0x84, 0, 0, 0];
    out.extend_from_slice(&(records.len() as u16).to_be_bytes());
    out.extend_from_slice(&[0; 4]);
    for record in records {
        put_name(&mut out, &record.name);
        let mut body = Vec::new();
        let kind = match &record.data {
            Data::A(ip) => {
                body.extend_from_slice(&ip.octets());
                A
            }
            Data::Aaaa(ip) => {
                body.extend_from_slice(&ip.octets());
                AAAA
            }
            Data::Ptr(name) => {
                put_name(&mut body, name);
                PTR
            }
            Data::Srv { port, host } => {
                body.extend_from_slice(&[0; 4]);
                body.extend_from_slice(&port.to_be_bytes());
                put_name(&mut body, host);
                SRV
            }
            Data::Txt(pairs) => {
                for (key, value) in pairs {
                    let text = format!("{key}={value}");
                    let size = text.len().min(255);
                    body.push(size as u8);
                    body.extend_from_slice(&text.as_bytes()[..size]);
                }
                TXT
            }
            Data::Other(kind) => *kind,
        };
        out.extend_from_slice(&kind.to_be_bytes());
        out.extend_from_slice(&1u16.to_be_bytes());
        out.extend_from_slice(&record.ttl.to_be_bytes());
        out.extend_from_slice(&(body.len() as u16).to_be_bytes());
        out.extend_from_slice(&body);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn names_with_pointers() {
        // a PTR answer the way real devices send it: the names share their endings
        let mut packet = vec![0, 0, 0x84, 0, 0, 0, 0, 2, 0, 0, 0, 0];
        put_name(&mut packet, &Name::new("_http._tcp.local"));
        packet.extend([0, 12, 0, 1, 0, 0, 0, 120, 0, 9]);
        packet.extend([6]);
        packet.extend(b"a.b c!");
        packet.extend([0xc0, 12]);
        let instance = (packet.len() - 9) as u8;
        packet.extend([0xc0, instance]);
        packet.extend([0, 33, 0x80, 1, 0, 0, 0, 120, 0, 13, 0, 0, 0, 0, 0x1b, 0xd5, 4]);
        packet.extend(b"host");
        packet.extend([0xc0, 12 + 11]);
        let records = read(&packet).unwrap();
        assert_eq!(records.len(), 2);
        let want = Name(vec!["a.b c!".into(), "_http".into(), "_tcp".into(), "local".into()]);
        assert_eq!(records[0].data, Data::Ptr(want.clone()));
        assert_eq!((&records[1].name, want.first()), (&want, "a.b c!"));
        assert_eq!(records[1].data, Data::Srv { port: 7125, host: Name::new("host.local") });
    }

    #[test]
    fn pointers_in_circles_end() {
        let mut packet = vec![0, 0, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 0];
        packet.extend([0xc0, 12, 0, 1, 0, 1]);
        assert_eq!(read(&packet).unwrap(), []);
        let mut packet = vec![0, 0, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 0];
        packet.extend([1, b'a', 0xc0, 12, 0, 1]);
        assert_eq!(read(&packet).unwrap(), []);
        // a header that promises far too much
        assert_eq!(read(&[0, 0, 0x84, 0, 0, 0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff]).unwrap(), []);
        assert!(read(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]).is_none(), "a question is not an answer");
    }

    fn name() -> impl Strategy<Value = Name> {
        proptest::collection::vec("[a-zA-Z0-9_. -]{1,20}", 1..5).prop_map(Name)
    }

    fn data() -> impl Strategy<Value = Data> {
        prop_oneof![
            any::<[u8; 4]>().prop_map(|ip| Data::A(ip.into())),
            any::<[u8; 16]>().prop_map(|ip| Data::Aaaa(ip.into())),
            name().prop_map(Data::Ptr),
            (any::<u16>(), name()).prop_map(|(port, host)| Data::Srv { port, host }),
            proptest::collection::vec(("[a-z_]{1,10}", "[a-zA-Z0-9 =./:-]{0,40}"), 0..6).prop_map(Data::Txt),
        ]
    }

    proptest! {
        #[test]
        fn records_come_back(records in proptest::collection::vec((name(), data(), any::<u32>()), 0..10)) {
            let records: Vec<Record> = records.into_iter().map(|(name, data, ttl)| Record { name, data, ttl }).collect();
            prop_assert_eq!(read(&answer(&records)).unwrap(), records);
        }

        #[test]
        fn questions_come_back(names in proptest::collection::vec((name(), any::<u16>()), 1..10)) {
            prop_assert_eq!(questions(&ask(&names)).unwrap(), names);
        }

        #[test]
        fn any_bytes_are_handled(bytes in proptest::collection::vec(any::<u8>(), 0..300), cut in 0usize..300) {
            read(&bytes);
            questions(&bytes);
            let mut answer = answer(&[Record { name: Name::new("a.b"), data: Data::Ptr(Name::new("c.d")), ttl: 1 }]);
            answer.extend_from_slice(&bytes);
            answer[7] = 9;
            read(&answer[..cut.min(answer.len())]);
        }
    }
}
