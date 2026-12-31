//! Reads single files out of a ZIP file (3MF is one) without touching the rest, which may be hundreds of megabytes.

use crate::error::{Error, Kind, Result};
use crate::parts::all;
use flate2::read::DeflateDecoder;
use std::io::{Read, Seek, SeekFrom};

pub trait Source: Read + Seek {}
impl<T: Read + Seek> Source for T {}

struct Entry {
    name: String,
    packed: u64,
    method: u16,
    at: u64,
}

pub struct Zip {
    entries: Vec<Entry>,
}

fn broken(why: impl Into<String>) -> Error {
    Error::new(Kind::File).say("The print file is damaged.").detail(why)
}

pub(crate) fn damaged(e: std::io::Error) -> Error {
    broken(e.to_string())
}

fn short(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn long(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

/// One line of the list of files, and how long it is.
fn entry(list: &[u8]) -> Option<(Entry, usize)> {
    let (name, extra, note) = (short(list, 28)? as usize, short(list, 30)? as usize, short(list, 32)? as usize);
    let text = list.get(46..46 + name)?;
    let entry = Entry {
        name: String::from_utf8_lossy(text).into_owned(),
        packed: u64::from(long(list, 20)?),
        method: short(list, 10)?,
        at: u64::from(long(list, 42)?),
    };
    Some((entry, 46 + name + extra + note))
}

impl Zip {
    pub fn open(file: &mut dyn Source) -> Result<Self> {
        const TAIL: u64 = 66_000;
        const LIST_MAX: u64 = 16 << 20;
        let size = file.seek(SeekFrom::End(0)).map_err(damaged)?;
        file.seek(SeekFrom::Start(size.saturating_sub(TAIL))).map_err(damaged)?;
        let tail = all(&mut *file, TAIL).map_err(damaged)?;
        let (start, length) = crate::family::zip_list(&tail).ok_or_else(|| broken("no list of files"))?;
        if length > LIST_MAX || start.checked_add(length).is_none_or(|end| end > size) {
            return Err(broken("the list of files is too long"));
        }
        file.seek(SeekFrom::Start(start)).map_err(damaged)?;
        let mut list = vec![0; length as usize];
        file.read_exact(&mut list).map_err(damaged)?;
        let mut entries = Vec::new();
        let mut rest = &list[..];
        while entries.len() < 10_000 && rest.starts_with(b"PK\x01\x02") {
            let Some((entry, length)) = entry(rest) else { break };
            entries.push(entry);
            rest = rest.get(length..).unwrap_or_default();
        }
        Ok(Self { entries })
    }

    pub fn has(&self, name: &str) -> bool {
        self.entries.iter().any(|e| e.name == name)
    }

    /// `None` if there is no such file inside.
    pub fn read(&self, file: &mut dyn Source, name: &str, max: u64) -> Result<Option<Vec<u8>>> {
        self.stream(file, name)?.map(|stream| all(stream, max)).transpose().map_err(damaged)
    }

    /// Only the beginning of a file.
    pub fn head(&self, file: &mut dyn Source, name: &str, length: u64) -> Result<Option<Vec<u8>>> {
        let Some(stream) = self.stream(file, name)? else { return Ok(None) };
        let mut out = Vec::new();
        stream.take(length).read_to_end(&mut out).map_err(damaged)?;
        Ok(Some(out))
    }

    fn stream<'a>(&self, file: &'a mut dyn Source, name: &str) -> Result<Option<Box<dyn Read + 'a>>> {
        let Some(entry) = self.entries.iter().find(|e| e.name == name) else { return Ok(None) };
        file.seek(SeekFrom::Start(entry.at)).map_err(damaged)?;
        let mut head = [0; 30];
        file.read_exact(&mut head).map_err(damaged)?;
        // names and notes are written here a second time, and not always with the same length
        let (Some(name), Some(extra), true) = (short(&head, 26), short(&head, 28), head.starts_with(b"PK\x03\x04")) else {
            return Err(broken("a file inside is not where it should be"));
        };
        file.seek(SeekFrom::Current(i64::from(name) + i64::from(extra))).map_err(damaged)?;
        let packed = file.take(entry.packed);
        match entry.method {
            0 => Ok(Some(Box::new(packed))),
            8 => Ok(Some(Box::new(DeflateDecoder::new(packed)))),
            _ => Err(broken("packed in an unknown way")),
        }
    }
}

/// A ZIP file with these files, not packed.
#[cfg(any(test, feature = "standins"))]
pub fn write(files: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut out, mut list) = (Vec::new(), Vec::new());
    for (name, bytes) in files {
        let mut crc = crate::family::Crc32::default();
        crc.update(bytes);
        let size = (bytes.len() as u32).to_le_bytes();
        // version, flags, way of packing, time, date
        let mut head = vec![20, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        head.extend(crc.finish().to_le_bytes());
        head.extend([size, size].concat());
        head.extend((name.len() as u16).to_le_bytes());
        head.extend([0, 0]);
        list.extend(b"PK\x01\x02\x14\x00");
        list.extend(&head);
        list.extend([0; 10]);
        list.extend((out.len() as u32).to_le_bytes());
        list.extend(name.as_bytes());
        out.extend(b"PK\x03\x04");
        out.extend(&head);
        out.extend(name.as_bytes());
        out.extend(*bytes);
    }
    let (start, count) = ((out.len() as u32).to_le_bytes(), (files.len() as u16).to_le_bytes());
    out.extend(&list);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend([count, count].concat());
    out.extend((list.len() as u32).to_le_bytes());
    out.extend(start);
    out.extend([0, 0]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write};

    #[test]
    fn packed_and_plain() {
        let bytes = write(&[("a.txt", b"hello"), ("b/c", &[7; 5000])]);
        let mut file = Cursor::new(&bytes);
        let zip = Zip::open(&mut file).unwrap();
        assert_eq!(zip.read(&mut file, "a.txt", 100).unwrap().unwrap(), b"hello");
        assert_eq!(zip.read(&mut file, "b/c", 5000).unwrap().unwrap(), [7; 5000]);
        assert!(zip.read(&mut file, "b/c", 4999).is_err() && zip.read(&mut file, "x", 9).unwrap().is_none());
        assert!(zip.has("a.txt") && !zip.has("a"));
        // the same bytes packed
        let mut packer = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
        packer.write_all(&[7; 5000]).unwrap();
        let packed = packer.finish().unwrap();
        let mut bytes = write(&[("b", &packed)]);
        let list = bytes.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
        (bytes[8], bytes[list + 10]) = (8, 8);
        let mut file = Cursor::new(&bytes);
        let zip = Zip::open(&mut file).unwrap();
        assert_eq!(zip.read(&mut file, "b", 5000).unwrap().unwrap(), [7; 5000]);
        // more inside than allowed: it stops in time
        assert!(zip.read(&mut file, "b", 100).is_err());
        assert_eq!(zip.head(&mut file, "b", 100).unwrap().unwrap(), [7; 100]);
    }
}
