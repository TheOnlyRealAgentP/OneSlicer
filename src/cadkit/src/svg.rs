//! Reads the outlines of an SVG file. Only what has a shape counts: colors, texts, pictures and effects do not.
//!
//! The reader for XML in here knows as much as SVG files need, and nothing that could reach outside of the file.

use crate::prims::{Affine, Prims};
use solidkit::{Vec2, vec2};
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

/// What is in a file, and what was left out.
pub struct Read {
    pub prims: Prims,
    /// texts, pictures and the like
    pub left_out: usize,
}

#[derive(Debug)]
struct Tag<'a> {
    name: &'a str,
    attrs: HashMap<&'a str, String>,
    opens: bool,
    closes: bool,
}
fn plain(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}
fn unescape(s: &str) -> String {
    if !s.contains('&') { return s.into() }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(e) = rest.find(';').filter(|e| *e < 12) else { out.push('&'); rest = &rest[1..]; continue };
        match &rest[1..e] {
            "lt" => out.push('<'), "gt" => out.push('>'), "amp" => out.push('&'), "quot" => out.push('"'), "apos" => out.push('\''),
            n => if let Some(c) = n.strip_prefix("#x").and_then(|h| u32::from_str_radix(h, 16).ok()).or_else(|| n.strip_prefix('#')?.parse().ok()).and_then(char::from_u32) { out.push(c) },
        }
        rest = &rest[e + 1..];
    }
    out + rest
}
/// The tags of a file one after the other. None: this is no XML.
fn tags(text: &str) -> Option<Vec<Tag<'_>>> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find('<') {
        rest = &rest[i..];
        // things that are no tags
        let skip = |end: &str, r: &str| r.find(end).map(|e| e + end.len());
        if rest.starts_with("<!--") { rest = &rest[skip("-->", rest)?..]; continue }
        if rest.starts_with("<![CDATA[") { rest = &rest[skip("]]>", rest)?..]; continue }
        if rest.starts_with("<?") { rest = &rest[skip("?>", rest)?..]; continue }
        if rest.starts_with("<!") {
            // a list of declarations may have tags of its own in it
            let (mut depth, mut end) = (0, None);
            for (k, c) in rest.char_indices() { match c { '[' => depth += 1, ']' => depth -= 1, '>' if depth == 0 => { end = Some(k + 1); break } _ => {} } }
            rest = &rest[end?..];
            continue;
        }
        // the end of the tag is the first > that is not in quotes
        let (mut quote, mut end) = (None, None);
        for (k, c) in rest.char_indices() { match (quote, c) { (None, '"' | '\'') => quote = Some(c), (Some(q), c) if c == q => quote = None, (None, '>') => { end = Some(k); break } _ => {} } }
        let end = end?;
        let mut body = &rest[1..end];
        rest = &rest[end + 1..];
        let closing = body.starts_with('/');
        if closing { body = &body[1..] }
        let single = body.ends_with('/');
        if single { body = &body[..body.len() - 1] }
        let n = body.find(|c: char| c.is_whitespace()).unwrap_or(body.len());
        let mut attrs = HashMap::new();
        let mut a = body[n..].trim_start();
        while let Some(e) = a.find('=') {
            let name = a[..e].trim();
            let v = a[e + 1..].trim_start();
            let Some(q) = v.chars().next().filter(|c| matches!(c, '"' | '\'')) else { break };
            let Some(l) = v[1..].find(q) else { break };
            attrs.insert(plain(name), unescape(&v[1..=l]));
            a = v[l + 2..].trim_start();
        }
        if out.len() > 400_000 { return None }
        out.push(Tag { name: plain(&body[..n]), attrs, opens: !closing && !single, closes: closing });
    }
    Some(out)
}

/// Numbers in a row, as SVG writes them: "10-5.5.3" are three.
struct Numbers<'a>(&'a str);
impl Numbers<'_> {
    fn trim(&mut self) {
        self.0 = self.0.trim_start_matches(|c: char| c.is_whitespace() || c == ',');
    }
    fn next(&mut self) -> Option<f64> {
        self.trim();
        let b = self.0.as_bytes();
        let mut i = 0;
        if matches!(b.first(), Some(b'+' | b'-')) { i += 1 }
        let digits = |mut i: usize| { while b.get(i).is_some_and(u8::is_ascii_digit) { i += 1 } i };
        let start = i;
        i = digits(i);
        let mut any = i > start;
        if b.get(i) == Some(&b'.') { let k = digits(i + 1); any |= k > i + 1; i = k }
        if !any { return None }
        if matches!(b.get(i), Some(b'e' | b'E')) {
            let k = i + 1 + usize::from(matches!(b.get(i + 1), Some(b'+' | b'-')));
            let e = digits(k);
            if e > k { i = e }
        }
        let v = self.0[..i].parse().ok()?;
        self.0 = &self.0[i..];
        Some(v)
    }
    /// 0 or 1, also without anything between it and the next number
    fn flag(&mut self) -> Option<bool> {
        self.trim();
        let f = match self.0.as_bytes().first()? { b'0' => false, b'1' => true, _ => return None };
        self.0 = &self.0[1..];
        Some(f)
    }
    fn point(&mut self) -> Option<Vec2> {
        Some(vec2(self.next()?, self.next()?))
    }
}

fn transform(s: &str) -> Affine {
    let mut all = Affine::ONE;
    let mut rest = s;
    while let (Some(i), Some(e)) = (rest.find('('), rest.find(')')) {
        if e < i { break }
        let name = rest[..i].trim_matches(|c: char| c.is_whitespace() || c == ',');
        let mut n = Numbers(&rest[i + 1..e]);
        let v: Vec<f64> = std::iter::from_fn(|| n.next()).take(6).collect();
        let g = |k: usize| v.get(k).copied();
        let t = match name {
            "matrix" if v.len() == 6 => Affine([v[0], v[1], v[2], v[3], v[4], v[5]]),
            "translate" => Affine::moved(g(0).unwrap_or(0.0), g(1).unwrap_or(0.0)),
            "scale" => Affine::scaled(g(0).unwrap_or(1.0), g(1).or(g(0)).unwrap_or(1.0)),
            "rotate" => { let (x, y) = (g(1).unwrap_or(0.0), g(2).unwrap_or(0.0)); Affine::moved(x, y).after(&Affine::turned(g(0).unwrap_or(0.0))).after(&Affine::moved(-x, -y)) }
            "skewX" => Affine([1.0, 0.0, g(0).unwrap_or(0.0).to_radians().tan(), 1.0, 0.0, 0.0]),
            "skewY" => Affine([1.0, g(0).unwrap_or(0.0).to_radians().tan(), 0.0, 1.0, 0.0, 0.0]),
            _ => Affine::ONE,
        };
        all = all.after(&t);
        rest = &rest[e + 1..];
    }
    all
}

/// A length in millimeters. Without a unit it is a point of the screen, 96 to an inch.
fn length(s: &str) -> Option<f64> {
    let mut n = Numbers(s);
    let v = n.next()?;
    let mm = match n.0.trim() { "mm" => 1.0, "cm" => 10.0, "in" => 25.4, "pt" => 25.4 / 72.0, "pc" => 25.4 / 6.0, "m" => 1000.0, "" | "px" => 25.4 / 96.0, _ => return None };
    Some(v * mm)
}
/// The same in the units of the picture.
fn local(t: &Tag<'_>, name: &str) -> f64 {
    t.attrs.get(name).and_then(|s| { let mut n = Numbers(s); let v = n.next()?; Some(match n.0.trim() { "" | "px" => v, _ => length(s)? * 96.0 / 25.4 }) }).unwrap_or(0.0)
}

pub fn read(text: &str) -> Option<Read> {
    let tags = tags(text)?;
    let root = tags.iter().find(|t| t.name == "svg" && !t.closes)?;
    // from the numbers in the file to millimeters, with up being up
    let view: Vec<f64> = root.attrs.get("viewBox").map(|v| { let mut n = Numbers(v); std::iter::from_fn(|| n.next()).take(4).collect() }).unwrap_or_default();
    let (w, h) = (root.attrs.get("width").and_then(|s| length(s)), root.attrs.get("height").and_then(|s| length(s)));
    let px = 25.4 / 96.0;
    let scale = match (&view[..], w, h) {
        // one scale for both directions, as the picture is never stretched
        ([_, _, vw, vh], Some(w), Some(h)) if *vw > 0.0 && *vh > 0.0 => (w / vw).min(h / vh),
        ([_, _, vw, _], Some(w), None) if *vw > 0.0 => w / vw,
        ([_, _, _, vh], None, Some(h)) if *vh > 0.0 => h / vh,
        _ => px,
    };
    let scale = if scale.is_finite() && scale > 0.0 { scale } else { px };
    let base = Affine::scaled(scale, -scale);
    let mut out = Read { prims: Prims::default(), left_out: 0 };
    // what is open right now: its placement, whether anything in it is drawn, and whether the lines in it are dashed
    let mut open: Vec<(Affine, bool, bool)> = vec![(base, true, false)];
    let ids: HashMap<&str, usize> = tags.iter().enumerate().filter(|(_, t)| !t.closes).filter_map(|(k, t)| Some((t.attrs.get("id")?.as_str(), k))).collect();
    let mut work = 0;
    walk(&tags, &ids, 0..tags.len(), &mut open, &mut out, 0, &mut work);
    Some(out)
}

fn walk(tags: &[Tag<'_>], ids: &HashMap<&str, usize>, range: std::ops::Range<usize>, open: &mut Vec<(Affine, bool, bool)>, out: &mut Read, depth: u32, work: &mut usize) {
    let bottom = open.len();
    for k in range {
        *work += 1;
        if *work > 1_000_000 || out.prims.too_many { return }
        let t = &tags[k];
        if t.closes { if open.len() > bottom { open.pop(); } continue }
        let (at, shown, dashed) = *open.last().expect("the base is always there");
        let style = |name: &str| t.attrs.get("style").and_then(|s| s.split(';').filter_map(|d| d.split_once(':')).find(|d| d.0.trim() == name).map(|d| d.1.trim().to_string())).or_else(|| t.attrs.get(name).cloned());
        let here = t.attrs.get("transform").map_or(at, |s| at.after(&transform(s)));
        // things that are only defined here are drawn where they are used
        let shown = shown && here.is_usable() && !matches!(t.name, "defs" | "symbol" | "clipPath" | "mask" | "marker" | "pattern" | "linearGradient" | "radialGradient" | "filter" | "metadata" | "style" | "script")
            && style("display").as_deref() != Some("none") && !matches!(style("visibility").as_deref(), Some("hidden" | "collapse"));
        // dashed lines are for folding, or they show an axis: they cut nothing out
        let dashed = style("stroke-dasharray").map_or(dashed, |d| d != "none" && d.contains(|c| matches!(c, '1'..='9')));
        out.prims.as_help = dashed;
        if shown {
            let p = &mut out.prims;
            match t.name {
                "path" => if let Some(d) = t.attrs.get("d") { path(p, &here, d) },
                "line" => p.line(&here, vec2(local(t, "x1"), local(t, "y1")), vec2(local(t, "x2"), local(t, "y2"))),
                "polyline" | "polygon" => if let Some(s) = t.attrs.get("points") {
                    let mut n = Numbers(s);
                    let q: Vec<Vec2> = std::iter::from_fn(|| n.point()).collect();
                    for w in q.windows(2) { p.line(&here, w[0], w[1]) }
                    if t.name == "polygon" && q.len() > 2 { p.line(&here, q[q.len() - 1], q[0]) }
                },
                "circle" | "ellipse" => {
                    let c = vec2(local(t, "cx"), local(t, "cy"));
                    let (rx, ry) = if t.name == "circle" { (local(t, "r"), local(t, "r")) } else { (local(t, "rx"), local(t, "ry")) };
                    if rx > 0.0 && ry > 0.0 { p.ellipse(&here, c, vec2(rx, 0.0), vec2(0.0, ry), 0.0, TAU) }
                }
                "rect" => {
                    let (x, y, w, h) = (local(t, "x"), local(t, "y"), local(t, "width"), local(t, "height"));
                    let has = |n: &str| t.attrs.contains_key(n).then(|| local(t, n));
                    let (rx, ry) = (has("rx").or(has("ry")).unwrap_or(0.0).clamp(0.0, w / 2.0), has("ry").or(has("rx")).unwrap_or(0.0).clamp(0.0, h / 2.0));
                    if w > 0.0 && h > 0.0 {
                        let (l, r, u, d) = (x, x + w, y, y + h);
                        for (a, b) in [((l + rx, u), (r - rx, u)), ((r, u + ry), (r, d - ry)), ((r - rx, d), (l + rx, d)), ((l, d - ry), (l, u + ry))] { p.line(&here, vec2(a.0, a.1), vec2(b.0, b.1)) }
                        if rx > 0.0 && ry > 0.0 {
                            for (c, from) in [((r - rx, u + ry), -PI / 2.0), ((r - rx, d - ry), 0.0), ((l + rx, d - ry), PI / 2.0), ((l + rx, u + ry), PI)] { p.ellipse(&here, vec2(c.0, c.1), vec2(rx, 0.0), vec2(0.0, ry), from, from + PI / 2.0) }
                        }
                    }
                }
                "use" => if let (Some(&k), true) = (t.attrs.get("href").and_then(|h| ids.get(h.strip_prefix('#')?)), depth < 8) {
                    let there = here.after(&Affine::moved(local(t, "x"), local(t, "y")));
                    // up to where the thing ends that is used
                    let mut end = k + 1;
                    let mut level = i32::from(tags[k].opens);
                    while level > 0 && end < tags.len() { level += i32::from(tags[end].opens) - i32::from(tags[end].closes); end += 1 }
                    // a symbol draws what is in it
                    let from = if tags[k].name == "symbol" { k + 1 } else { k };
                    open.push((there, true, dashed));
                    walk(tags, ids, from..end, open, out, depth + 1, work);
                    open.pop();
                },
                "text" | "image" | "foreignObject" => out.left_out += 1,
                _ => {}
            }
        }
        if t.opens { open.push((here, shown, dashed)) }
    }
    open.truncate(bottom);
}

fn path(p: &mut Prims, t: &Affine, d: &str) {
    let mut n = Numbers(d);
    let (mut at, mut start) = (vec2(0.0, 0.0), vec2(0.0, 0.0));
    let mut last: Option<(u8, Vec2)> = None;
    let mut cmd = b' ';
    let _: Option<()> = (|| loop {
        n.trim();
        let c = *n.0.as_bytes().first()?;
        if c.is_ascii_alphabetic() { cmd = c; n.0 = &n.0[1..]; } else if cmd == b'M' { cmd = b'L' } else if cmd == b'm' { cmd = b'l' } else if matches!(cmd, b' ' | b'Z' | b'z') { return None }
        let o = if cmd.is_ascii_lowercase() { at } else { vec2(0.0, 0.0) };
        let mut control = None;
        match cmd.to_ascii_uppercase() {
            b'M' => { at = o + n.point()?; start = at }
            b'Z' => { p.line(t, at, start); at = start }
            b'L' => { let q = o + n.point()?; p.line(t, at, q); at = q }
            b'H' => { let q = vec2(o.x + n.next()?, at.y); p.line(t, at, q); at = q }
            b'V' => { let q = vec2(at.x, o.y + n.next()?); p.line(t, at, q); at = q }
            k @ (b'C' | b'S') => {
                let a = if k == b'C' { o + n.point()? } else { match last { Some((b'C', c)) => at * 2.0 - c, _ => at } };
                let (b, q) = (o + n.point()?, o + n.point()?);
                p.cubic(t, [at, a, b, q]);
                control = Some((b'C', b));
                at = q;
            }
            k @ (b'Q' | b'T') => {
                let c = if k == b'Q' { o + n.point()? } else { match last { Some((b'Q', c)) => at * 2.0 - c, _ => at } };
                let q = o + n.point()?;
                p.cubic(t, [at, at + (c - at) * (2.0 / 3.0), q + (c - q) * (2.0 / 3.0), q]);
                control = Some((b'Q', c));
                at = q;
            }
            b'A' => {
                let (rx, ry, turn) = (n.next()?.abs(), n.next()?.abs(), n.next()?);
                let (large, sweep) = (n.flag()?, n.flag()?);
                let q = o + n.point()?;
                arc(p, t, at, q, (rx, ry), turn, large, sweep);
                at = q;
            }
            _ => return None,
        }
        last = control;
    })();
}
/// An arc as SVG gives it: from where to where, how round, and which of the four that fit.
#[allow(clippy::too_many_arguments)]
fn arc(p: &mut Prims, t: &Affine, a: Vec2, b: Vec2, (mut rx, mut ry): (f64, f64), turn: f64, large: bool, sweep: bool) {
    if (b - a).length() < 1e-12 { return }
    if rx < 1e-12 || ry < 1e-12 { return p.line(t, a, b) }
    let (s, c) = turn.to_radians().sin_cos();
    let h = (a - b) * 0.5;
    let (x, y) = (c * h.x + s * h.y, -s * h.x + c * h.y);
    // too small to reach: as large as needed
    let l = (x / rx).powi(2) + (y / ry).powi(2);
    if l > 1.0 { rx *= l.sqrt(); ry *= l.sqrt() }
    let k = (((rx * ry).powi(2) - (rx * y).powi(2) - (ry * x).powi(2)) / ((rx * y).powi(2) + (ry * x).powi(2))).max(0.0).sqrt() * if large == sweep { -1.0 } else { 1.0 };
    let (u, v) = (k * rx * y / ry, -k * ry * x / rx);
    let m = (a + b) * 0.5;
    let center = vec2(c * u - s * v + m.x, s * u + c * v + m.y);
    let from = ((y - v) / ry).atan2((x - u) / rx);
    let mut way = ((-y - v) / ry).atan2((-x - u) / rx) - from;
    if sweep && way < 0.0 { way += TAU } else if !sweep && way > 0.0 { way -= TAU }
    p.ellipse(t, center, vec2(c * rx, s * rx), vec2(-s * ry, c * ry), from, from + way);
}
