//! Reading STL, OBJ and 3MF. The bytes come from the internet: every number is checked before it is used, and no memory is
//! asked for that the file does not justify.

use super::{Soup, Unit};
use crate::cdt::Cdt;
use crate::error::{Error, ErrorKind, Result};
use crate::geom::{Transform, Vec3, vec3};
use crate::job::Job;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    Stl,
    Obj,
    ThreeMf,
}

impl FileKind {
    /// From the content, whatever the file is called.
    pub fn guess(b: &[u8]) -> FileKind {
        if b.starts_with(b"PK\x03\x04") {
            FileKind::ThreeMf
        } else if is_binary_stl(b) || (b.trim_ascii_start().starts_with(b"solid") && find(b, b"facet").is_some()) {
            FileKind::Stl
        } else {
            FileKind::Obj
        }
    }
}

#[derive(Default)]
pub(super) struct Read {
    pub soup: Soup,
    pub unit: Option<Unit>,
}

fn find(b: &[u8], what: &[u8]) -> Option<usize> {
    b.windows(what.len()).position(|w| w == what)
}
fn u32_at(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i.checked_add(4)?)?.try_into().ok()?))
}
fn u16_at(b: &[u8], i: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(i..i.checked_add(2)?)?.try_into().ok()?) as usize)
}

fn is_binary_stl(b: &[u8]) -> bool {
    u32_at(b, 80).is_some_and(|n| {
        b.len() as u64 >= 84 + 50 * n as u64 && n > 0 && (b.len() as u64 == 84 + 50 * n as u64 || !b.starts_with(b"solid"))
    })
}

pub(super) fn read(b: &[u8], kind: FileKind, job: &Job) -> Result<Read> {
    job.room(b.len(), 4)?;
    let r = match kind {
        FileKind::Stl => stl(b, job)?,
        FileKind::Obj => obj(b, job)?,
        FileKind::ThreeMf => three_mf(b, job)?,
    };
    if r.soup.tri.is_empty() { Err(Error::bad("there is no model in the file")) } else { Ok(r) }
}

fn stl(b: &[u8], job: &Job) -> Result<Read> {
    let mut s = Soup::default();
    let text = !is_binary_stl(b) && find(&b[..b.len().min(4096)], b"facet").is_some();
    if text {
        let mut w = b.split(|c| c.is_ascii_whitespace()).filter(|w| !w.is_empty());
        let mut corners = 0;
        while let Some(x) = w.next() {
            if x.eq_ignore_ascii_case(b"facet") || x.eq_ignore_ascii_case(b"endfacet") {
                // A facet with a missing corner is dropped.
                s.pos.truncate(s.pos.len() - corners % 3);
                corners = 0;
            } else if x.eq_ignore_ascii_case(b"vertex") {
                let mut c = || w.next().and_then(number).unwrap_or(f64::NAN);
                s.pos.push(vec3(c(), c(), c()));
                corners += 1;
                if s.pos.len() % 65_536 == 0 {
                    job.triangles(s.pos.len() / 3)?;
                    job.check()?;
                }
            }
        }
        s.pos.truncate(s.pos.len() / 3 * 3);
    } else {
        let said = u32_at(b, 80).ok_or_else(|| Error::bad("the file is too short"))? as usize;
        let there = (b.len() - 84) / 50;
        // A wrong count in the header is common; what is there counts.
        let n = if said == 0 || said > there { there } else { said };
        job.triangles(n)?;
        s.pos.reserve(3 * n);
        for t in b[84..].chunks_exact(50).take(n) {
            for c in t[12..48].chunks_exact(12) {
                let f = |i: usize| f32::from_le_bytes([c[i], c[i + 1], c[i + 2], c[i + 3]]) as f64;
                s.pos.push(vec3(f(0), f(4), f(8)));
            }
        }
    }
    let n = s.pos.len() as u32 / 3;
    s.tri = (0..n).map(|t| [3 * t, 3 * t + 1, 3 * t + 2]).collect();
    s.patch = vec![0; n as usize];
    Ok(Read { soup: s, unit: None })
}

fn number(w: &[u8]) -> Option<f64> {
    let s = std::str::from_utf8(w).ok()?;
    // Some programs write a comma.
    s.parse().ok().or_else(|| s.replace(',', ".").parse().ok())
}

fn obj(b: &[u8], job: &Job) -> Result<Read> {
    let mut s = Soup::default();
    let mut face: Vec<u32> = Vec::new();
    let mut lines = 0;
    let mut rest = b;
    let mut joined: Vec<u8> = Vec::new();
    while !rest.is_empty() {
        let end = rest.iter().position(|&c| c == b'\n' || c == b'\r').unwrap_or(rest.len());
        let mut line = &rest[..end];
        rest = &rest[(end + 1).min(rest.len())..];
        // A backslash at the end goes on in the next line.
        joined.clear();
        while line.ends_with(b"\\") && !rest.is_empty() {
            joined.extend(&line[..line.len() - 1]);
            joined.push(b' ');
            rest = rest.strip_prefix(b"\n").unwrap_or(rest);
            let end = rest.iter().position(|&c| c == b'\n').unwrap_or(rest.len());
            line = &rest[..end];
            rest = &rest[(end + 1).min(rest.len())..];
        }
        if !joined.is_empty() {
            joined.extend(line);
            line = &joined;
        }
        lines += 1;
        if lines % 65_536 == 0 {
            job.check()?;
            job.triangles(s.tri.len())?;
        }
        let mut w = line.split(|c| c.is_ascii_whitespace()).filter(|w| !w.is_empty());
        match w.next() {
            Some(b"v") => {
                let mut c = || w.next().and_then(number).unwrap_or(f64::NAN);
                s.pos.push(vec3(c(), c(), c()));
            }
            Some(b"f") => {
                face.clear();
                for x in w {
                    let i: i64 = x
                        .split(|&c| c == b'/')
                        .next()
                        .and_then(|x| std::str::from_utf8(x).ok())
                        .and_then(|x| x.parse().ok())
                        .unwrap_or(0);
                    let v = if i > 0 { i - 1 } else { s.pos.len() as i64 + i };
                    if i == 0 || v < 0 || v >= u32::MAX as i64 {
                        face.clear();
                        break;
                    }
                    face.push(v as u32);
                }
                polygon(&s.pos, &face, &mut s.tri);
            }
            _ => {}
        }
    }
    s.patch = vec![0; s.tri.len()];
    Ok(Read { soup: s, unit: None })
}

/// Triangles for a face with any number of corners, also if it is not convex.
fn polygon(pos: &[Vec3], f: &[u32], out: &mut Vec<[u32; 3]>) {
    if f.len() > 3 && f.iter().all(|&v| (v as usize) < pos.len()) {
        let p: Vec<Vec3> = f.iter().map(|&v| pos[v as usize]).collect();
        let n = (1..p.len() - 1).fold(Vec3::ZERO, |s, i| s + (p[i] - p[0]).cross(p[i + 1] - p[0]));
        let convex = (0..p.len()).all(|i| {
            let (a, b, c) = (p[i], p[(i + 1) % p.len()], p[(i + 2) % p.len()]);
            (b - a).cross(c - b).dot(n) >= 0.0
        });
        if !(convex && f.len() < 6) && n.is_finite() && n.unit() != Vec3::ZERO {
            let view = crate::combine::weave::flat_view(n.unit());
            let flat: Vec<_> = p.iter().map(|&q| view(q)).collect();
            let lines: Vec<_> = (0..f.len() as u32).map(|i| (i, (i + 1) % f.len() as u32)).collect();
            let (mut c, mut flaws) = (Cdt::new(), Vec::new());
            if flat.iter().all(|p| p.is_finite() && p.length() < 1e9) && c.run(&flat, &lines, 0.0, &mut flaws) {
                let t = c.triangles();
                if t.len() == f.len() - 2 && t.iter().all(|t| t.wind == 1) {
                    out.extend(t.iter().map(|t| t.corners.map(|i| f[i as usize])));
                    return;
                }
            }
        }
    }
    for i in 1..f.len().saturating_sub(1) {
        out.push([f[0], f[i], f[i + 1]]);
    }
}

// ---- 3MF: a zip file with XML in it ----

/// The parts of a zip file by name: position, packed size, size, method.
fn entries(b: &[u8]) -> Result<HashMap<String, (usize, usize, usize, usize)>> {
    let bad = || Error::bad("the 3MF file is damaged");
    let end = (0..b.len().saturating_sub(21).min(66_000))
        .map(|i| b.len() - 22 - i)
        .find(|&i| b[i..].starts_with(b"PK\x05\x06"))
        .ok_or_else(bad)?;
    let mut n = u16_at(b, end + 10).ok_or_else(bad)?;
    let mut at = u32_at(b, end + 16).ok_or_else(bad)? as usize;
    // Some programs always write the large form ("zip64"), whose numbers stand in a second table.
    let long =
        |i: usize| Some(u64::from_le_bytes(b.get(i..i.checked_add(8)?)?.try_into().ok()?)).and_then(|x| usize::try_from(x).ok());
    if let Some(l) = end.checked_sub(20)
        && b[l..].starts_with(b"PK\x06\x07")
        && let Some(e) = long(l + 8)
        && b.get(e..).is_some_and(|x| x.starts_with(b"PK\x06\x06"))
    {
        n = long(e + 32).ok_or_else(bad)?.min(65_535);
        at = long(e + 48).ok_or_else(bad)?;
    }
    let mut out = HashMap::new();
    for _ in 0..n {
        if !b.get(at..).is_some_and(|x| x.starts_with(b"PK\x01\x02")) {
            break;
        }
        let g = |i| u16_at(b, at + i).ok_or_else(bad);
        let h = |i| u32_at(b, at + i).map(|x| x as usize).ok_or_else(bad);
        let (method, mut packed, mut size, name, extra, note, mut place) =
            (g(10)?, h(20)?, h(24)?, g(28)?, g(30)?, g(32)?, h(42)?);
        let key = b.get(at + 46..at + 46 + name).ok_or_else(bad)?;
        let mut x = at + 46 + name;
        while x + 4 <= at + 46 + name + extra {
            let (id, len) = (u16_at(b, x).ok_or_else(bad)?, u16_at(b, x + 2).ok_or_else(bad)?);
            if id == 1 {
                let mut y = x + 4;
                for v in [&mut size, &mut packed, &mut place] {
                    if *v == u32::MAX as usize {
                        *v = long(y).ok_or_else(bad)?;
                        y += 8;
                    }
                }
            }
            x += 4 + len;
        }
        // The local header has its own lengths.
        if let (Some(n), Some(e)) = (u16_at(b, place.saturating_add(26)), u16_at(b, place.saturating_add(28))) {
            let start = place.saturating_add(30 + n + e);
            if start.checked_add(packed).is_some_and(|e| e <= b.len()) {
                out.insert(String::from_utf8_lossy(key).trim_start_matches('/').to_lowercase(), (start, packed, size, method));
            }
        }
        at += 46 + name + extra + note;
    }
    Ok(out)
}

/// Unpacks "deflate" data (RFC 1951). Stops with an error at `most` bytes.
pub(crate) fn inflate(b: &[u8], most: usize, job: &Job) -> Result<Vec<u8>> {
    struct Bits<'a> {
        b: &'a [u8],
        at: usize,
        hold: u64,
        n: u32,
    }
    let bad = || Error::bad("packed data is damaged");
    impl Bits<'_> {
        fn fill(&mut self) {
            while self.n <= 48 {
                self.hold |= (self.b.get(self.at).copied().unwrap_or(0) as u64) << self.n;
                self.at += 1;
                self.n += 8;
            }
        }
        fn get(&mut self, k: u32) -> usize {
            self.fill();
            let x = self.hold & ((1 << k) - 1);
            self.hold >>= k;
            self.n -= k;
            x as usize
        }
        fn over(&self) -> bool {
            self.at > self.b.len() + 16
        }
    }
    /// Canonical code: how many codes of each length, and the symbols in order.
    struct Code {
        count: [u16; 16],
        symbols: Vec<u16>,
    }
    impl Code {
        fn new(lengths: &[u8]) -> Code {
            let mut count = [0u16; 16];
            lengths.iter().for_each(|&l| count[l as usize] += 1);
            count[0] = 0;
            let mut start = [0u16; 16];
            for i in 1..16 {
                start[i] = start[i - 1] + count[i - 1];
            }
            let mut symbols = vec![0; lengths.len()];
            for (s, &l) in lengths.iter().enumerate() {
                if l > 0 {
                    symbols[start[l as usize] as usize] = s as u16;
                    start[l as usize] += 1;
                }
            }
            Code { count, symbols }
        }
        fn read(&self, b: &mut Bits) -> Option<usize> {
            b.fill();
            let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
            for l in 1..16 {
                code |= (b.hold & 1) as i32;
                b.hold >>= 1;
                b.n -= 1;
                let c = self.count[l] as i32;
                if code - c < first {
                    return self.symbols.get((index + code - first) as usize).map(|&s| s as usize);
                }
                index += c;
                first = (first + c) << 1;
                code <<= 1;
            }
            None
        }
    }
    const LENGTH: [(usize, u32); 29] = [
        (3, 0),
        (4, 0),
        (5, 0),
        (6, 0),
        (7, 0),
        (8, 0),
        (9, 0),
        (10, 0),
        (11, 1),
        (13, 1),
        (15, 1),
        (17, 1),
        (19, 2),
        (23, 2),
        (27, 2),
        (31, 2),
        (35, 3),
        (43, 3),
        (51, 3),
        (59, 3),
        (67, 4),
        (83, 4),
        (99, 4),
        (115, 4),
        (131, 5),
        (163, 5),
        (195, 5),
        (227, 5),
        (258, 0),
    ];
    let mut z = Bits { b, at: 0, hold: 0, n: 0 };
    let mut out: Vec<u8> = Vec::new();
    loop {
        let last = z.get(1) == 1;
        match z.get(2) {
            0 => {
                let skip = z.n % 8;
                z.get(skip);
                let len = z.get(16);
                let _ = z.get(16);
                // Back to whole bytes.
                let at = z.at - z.n as usize / 8;
                let part = b.get(at..at + len).ok_or_else(bad)?;
                if out.len() + len > most {
                    return Err(Error::new(ErrorKind::TooLarge, "the file unpacks to too much"));
                }
                out.extend_from_slice(part);
                z = Bits { b, at: at + len, hold: 0, n: 0 };
            }
            kind @ (1 | 2) => {
                let (lit, dist) = if kind == 1 {
                    let mut l = [8u8; 288];
                    l[144..256].fill(9);
                    l[256..280].fill(7);
                    (Code::new(&l), Code::new(&[5; 30]))
                } else {
                    let (nl, nd, nc) = (z.get(5) + 257, z.get(5) + 1, z.get(4) + 4);
                    let mut l = [0u8; 19];
                    for i in [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15].into_iter().take(nc) {
                        l[i] = z.get(3) as u8;
                    }
                    let c = Code::new(&l);
                    let mut l: Vec<u8> = Vec::with_capacity(320);
                    while l.len() < nl + nd {
                        let s = c.read(&mut z).ok_or_else(bad)?;
                        let (x, n) = match s {
                            0..=15 => (s as u8, 1),
                            16 => (*l.last().ok_or_else(bad)?, 3 + z.get(2)),
                            17 => (0, 3 + z.get(3)),
                            _ => (0, 11 + z.get(7)),
                        };
                        l.extend(std::iter::repeat_n(x, n));
                    }
                    if l.len() != nl + nd {
                        return Err(bad());
                    }
                    (Code::new(&l[..nl]), Code::new(&l[nl..]))
                };
                let mut steps = 0u32;
                loop {
                    steps += 1;
                    if steps % 65_536 == 0 {
                        job.check()?;
                    }
                    if z.over() {
                        return Err(bad());
                    }
                    match lit.read(&mut z).ok_or_else(bad)? {
                        s @ 0..=255 => out.push(s as u8),
                        256 => break,
                        s => {
                            let &(base, extra) = LENGTH.get(s - 257).ok_or_else(bad)?;
                            let len = base + z.get(extra);
                            let d = dist.read(&mut z).ok_or_else(bad)?;
                            if d > 29 {
                                return Err(bad());
                            }
                            let e = (d as u32 / 2).saturating_sub(1);
                            let far = if d < 4 { d + 1 } else { ((2 + d % 2) << e) + 1 + z.get(e) };
                            if far > out.len() {
                                return Err(bad());
                            }
                            for _ in 0..len {
                                out.push(out[out.len() - far]);
                            }
                        }
                    }
                    if out.len() > most {
                        return Err(Error::new(ErrorKind::TooLarge, "the file unpacks to too much"));
                    }
                }
            }
            _ => return Err(bad()),
        }
        if last {
            return Ok(out);
        }
        if z.over() {
            return Err(bad());
        }
    }
}

/// Goes through the tags of an XML text: name without prefix, attributes, and whether it is an end tag. Forgiving: whatever is
/// not a tag is passed over.
fn tags<'a>(b: &'a [u8], mut f: impl FnMut(&'a [u8], &'a [u8], bool) -> Result<()>) -> Result<()> {
    let mut i = 0;
    while let Some(p) = b[i..].iter().position(|&c| c == b'<') {
        i += p + 1;
        if b[i..].starts_with(b"!--") {
            i += find(&b[i..], b"-->").map_or(b.len() - i, |e| e + 3);
            continue;
        }
        let end = i + b[i..].iter().position(|&c| c == b'>').unwrap_or(b.len() - i);
        let tag = &b[i..end];
        i = (end + 1).min(b.len());
        let (close, tag) = match tag.strip_prefix(b"/") {
            Some(t) => (true, t),
            None => (false, tag),
        };
        let n = tag.iter().position(|c| c.is_ascii_whitespace() || *c == b'/').unwrap_or(tag.len());
        let name = tag[..n].rsplit(|&c| c == b':').next().unwrap_or(&[]);
        f(name, &tag[n..], close)?;
        if !close && tag.ends_with(b"/") {
            f(name, &[], true)?;
        }
    }
    Ok(())
}

fn attribute<'a>(a: &'a [u8], name: &[u8]) -> Option<&'a [u8]> {
    let mut i = 0;
    while let Some(p) = a[i..].iter().position(|&c| c == b'=') {
        let key = a[i..i + p].trim_ascii();
        let key = key.rsplit(|c| *c == b':' || c.is_ascii_whitespace()).next().unwrap_or(&[]);
        let q = i + p + 1 + a[i + p + 1..].iter().position(|c| !c.is_ascii_whitespace())?;
        let quote = *a.get(q)?;
        if quote != b'"' && quote != b'\'' {
            return None;
        }
        let e = q + 1 + a[q + 1..].iter().position(|&c| c == quote)?;
        if key == name {
            return Some(&a[q + 1..e]);
        }
        i = e + 1;
    }
    None
}

fn transform(a: &[u8]) -> Transform {
    let Some(t) = attribute(a, b"transform") else { return Transform::IDENTITY };
    let n: Vec<f64> = t.split(|c| c.is_ascii_whitespace()).filter_map(number).collect();
    let [a, b, c, d, e, f, g, h, i, x, y, z] = n[..] else { return Transform::IDENTITY };
    Transform { x: vec3(a, b, c), y: vec3(d, e, f), z: vec3(g, h, i), shift: vec3(x, y, z) }
}

#[derive(Default)]
struct Object {
    pos: Vec<Vec3>,
    tri: Vec<[u32; 3]>,
    parts: Vec<((String, u64), Transform)>,
}

fn three_mf(b: &[u8], job: &Job) -> Result<Read> {
    let entries = entries(b)?;
    let most = (job.limits().bytes / 8).min(1 << 30);
    let mut left = most;
    let mut unpack = |name: &str| -> Result<Option<Vec<u8>>> {
        let Some(&(at, packed, size, method)) = entries.get(name) else { return Ok(None) };
        let raw = &b[at..at + packed];
        let out = match method {
            0 => raw.to_vec(),
            8 => inflate(raw, left.min(size.max(1024)), job)?,
            _ => return Err(Error::bad("the 3MF file is packed in an unknown way")),
        };
        left = left.saturating_sub(out.len());
        Ok(Some(out))
    };
    // The main model is the one the relations name; nearly always this one.
    let mut start = "3d/3dmodel.model".to_string();
    if let Some(r) = unpack("_rels/.rels")? {
        tags(&r, |name, a, close| {
            if !close
                && name == b"Relationship"
                && attribute(a, b"Type").is_some_and(|t| t.ends_with(b"/3dmodel"))
                && let Some(t) = attribute(a, b"Target")
            {
                start = String::from_utf8_lossy(t).trim_start_matches('/').to_lowercase();
            }
            Ok(())
        })?;
    }
    if !entries.contains_key(&start)
        && let Some(n) = entries.keys().filter(|n| n.ends_with(".model")).min()
    {
        start = n.clone();
    }
    let mut objects: HashMap<(String, u64), Object> = HashMap::new();
    let mut items: Vec<((String, u64), Transform)> = Vec::new();
    let mut unit = None;
    let mut files = vec![start.clone()];
    let mut next = 0;
    while next < files.len() && next < 4096 {
        let file = files[next].clone();
        next += 1;
        let Some(text) = unpack(&file)? else { continue };
        let mut id = 0u64;
        let mut now = Object::default();
        let mut count = 0usize;
        tags(&text, |name, a, close| {
            let int =
                |k: &[u8]| attribute(a, k).and_then(|x| std::str::from_utf8(x).ok()).and_then(|x| x.trim().parse::<u64>().ok());
            let link =
                |a: &[u8]| attribute(a, b"path").map(|p| String::from_utf8_lossy(p).trim_start_matches('/').to_lowercase());
            count += 1;
            if count % 65_536 == 0 {
                job.check()?;
            }
            match (name, close) {
                (b"model", false) if file == start => {
                    unit = match attribute(a, b"unit") {
                        Some(b"micron") => Some(Unit::Micron),
                        Some(b"centimeter") => Some(Unit::Centimeter),
                        Some(b"inch") => Some(Unit::Inch),
                        Some(b"foot") => Some(Unit::Foot),
                        Some(b"meter") => Some(Unit::Meter),
                        _ => Some(Unit::Millimeter),
                    }
                }
                (b"object", false) => {
                    id = int(b"id").unwrap_or(0);
                    // Supports and other helpers are not part of the model.
                    if attribute(a, b"type").is_some_and(|t| t != b"model" && t != b"solidsupport") {
                        id = u64::MAX;
                    }
                    now = Object::default();
                }
                (b"object", true) => {
                    if id != u64::MAX {
                        objects.insert((file.clone(), id), std::mem::take(&mut now));
                    }
                }
                (b"vertex", false) => {
                    let c = |k: &[u8]| attribute(a, k).and_then(number).unwrap_or(f64::NAN);
                    now.pos.push(vec3(c(b"x"), c(b"y"), c(b"z")));
                }
                (b"triangle", false) => {
                    let v = |k: &[u8]| int(k).map_or(u32::MAX, |x| x.min(u32::MAX as u64) as u32);
                    now.tri.push([v(b"v1"), v(b"v2"), v(b"v3")]);
                }
                (b"component", false) | (b"item", false) => {
                    let p = link(a);
                    if let Some(p) = &p
                        && !files.contains(p)
                    {
                        files.push(p.clone());
                    }
                    let key = (p.unwrap_or_else(|| file.clone()), int(b"objectid").unwrap_or(0));
                    if name == b"component" {
                        now.parts.push((key, transform(a)))
                    } else if file == start {
                        items.push((key, transform(a)))
                    }
                }
                _ => {}
            }
            Ok(())
        })?;
    }
    if items.is_empty() {
        // No build list: everything that no other object contains.
        let used: Vec<_> = objects.values().flat_map(|o| o.parts.iter().map(|p| p.0.clone())).collect();
        let mut all: Vec<_> = objects.keys().filter(|k| !used.contains(k)).cloned().collect();
        all.sort_unstable();
        items = all.into_iter().map(|k| (k, Transform::IDENTITY)).collect();
    }
    let mut s = Soup::default();
    let mut stack: Vec<((String, u64), Transform, u32)> = items.into_iter().rev().map(|(k, t)| (k, t, 0)).collect();
    let mut steps = 0;
    while let Some((key, t, depth)) = stack.pop() {
        steps += 1;
        let Some(o) = objects.get(&key) else { continue };
        if depth > 16 || steps > 100_000 {
            return Err(Error::bad("the 3MF file contains itself"));
        }
        job.triangles(s.tri.len() + o.tri.len())?;
        job.room(s.pos.len() + o.pos.len(), 128)?;
        let first = s.pos.len() as u32;
        s.pos.extend(o.pos.iter().map(|&p| t.point(p)));
        let n = o.pos.len() as u32;
        let turned = t.det() < 0.0;
        s.tri.extend(o.tri.iter().filter(|t| t.iter().all(|&v| v < n)).map(|v| {
            let v = v.map(|v| v + first);
            if turned { [v[0], v[2], v[1]] } else { v }
        }));
        stack.extend(o.parts.iter().rev().map(|(k, u)| (k.clone(), u.then(&t), depth + 1)));
    }
    s.patch = vec![0; s.tri.len()];
    Ok(Read { soup: s, unit })
}
