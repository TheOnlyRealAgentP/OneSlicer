//! The things on the plate of a running print, for leaving one of them out while the rest goes on.
//!
//! Klipper and Creality printers tell their names and outlines. Bambu Lab printers only know numbers; their names and a
//! picture in which each thing has its number as color are in the print file.

use crate::error::{Error, Kind, Result};
use crate::json;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::Read;

pub use crate::objects::*;

/// Bambu Lab printers take part in this with at most so many (Bambu Studio, `PartSkipDialog.cpp`).
pub const BAMBU_MAX: usize = 64;

/// All of them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub parts: Vec<Part>,
    /// How far the plate goes, in the units of the outlines: left, front, right, back.
    pub area: Option<[f32; 4]>,
    /// How many layers the print has, to make sure that this belongs to the running one.
    pub layers: Option<u32>,
}

impl Plan {
    pub fn json(&self) -> Value {
        // a tenth of a millimeter is more than a picture shows
        let round = |v: f32| (f64::from(v) * 10.0).round() / 10.0;
        let part = |p: &Part| {
            let outlines: Vec<Vec<[f64; 2]>> = p.outlines.iter().map(|o| o.iter().map(|[x, y]| [round(*x), round(*y)]).collect()).collect();
            json!({"id": p.id, "name": p.name, "outlines": outlines})
        };
        json!({"parts": self.parts.iter().map(part).collect::<Vec<_>>(), "area": view(&self.parts, self.area).map(|a| a.map(round))})
    }

    pub fn ids(&self) -> Vec<String> {
        self.parts.iter().map(|p| p.id.clone()).collect()
    }
}

/// What a report says about them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Now {
    /// `None`: only the print file knows, or the printer was not asked yet.
    pub count: Option<usize>,
    pub skipped: Vec<String>,
    /// The one being printed at this moment, if the printer tells.
    pub current: Option<String>,
}

impl Now {
    pub fn json(&self) -> Value {
        json!({"count": self.count, "skipped": self.skipped, "now": self.current})
    }

    /// There is something to choose from.
    pub fn choice(&self) -> bool {
        self.count.is_none_or(|count| count >= self.skipped.len() + 2)
    }
}

/// Which of `wanted` are really to be left out. At least one of `all` has to stay.
pub fn check(all: &[String], skipped: &[String], wanted: &[String]) -> Result<Vec<String>> {
    choose(all, skipped, wanted).map_err(|why| {
        let (kind, text, hint) = why.words();
        Error::new(match kind {
            "refused" => Kind::Refused,
            "not_found" => Kind::NotFound,
            _ => Kind::Argument,
        })
        .say(text)
        .hint(hint)
    })
}

/// Reads the names, the numbers and the picture out of a sliced project file. `Ok(None)`: the print code does not mark its
/// parts. Without `plate` the file must hold only one: the wrong plate would show the wrong parts.
pub fn project(file: &mut dyn crate::zip::Source, plate: Option<u32>) -> Result<Option<Plan>> {
    let zip = crate::zip::Zip::open(file)?;
    let sliced: Vec<u32> = (1..=200).filter(|n| zip.has(&format!("Metadata/plate_{n}.gcode"))).collect();
    let plate = match (plate.filter(|n| sliced.contains(n)), &sliced[..]) {
        (Some(plate), _) => plate,
        (None, [only]) => *only,
        (None, []) => return Ok(None),
        (None, _) => {
            return Err(Error::new(Kind::Unsupported)
                .say("The printer does not say which plate of the file it is printing.")
                .hint("Leave the part out at the screen of the printer."));
        }
    };
    let code = zip.head(file, &format!("Metadata/plate_{plate}.gcode"), 64 << 10)?.unwrap_or_default();
    let (layers, marks) = header(&String::from_utf8_lossy(&code));
    let info = zip.read(file, "Metadata/slice_info.config", 4 << 20)?;
    let Some(objects) = info.as_deref().and_then(|text| slice_info(&String::from_utf8_lossy(text), plate)) else { return Ok(None) };
    // the numbers the print code really has decide; a file whose two lists differ is not to be trusted
    let mut known: Vec<u32> = objects.iter().map(|(id, _)| *id).collect();
    known.sort_unstable();
    if marks != known {
        return Ok(None);
    }
    let picture = zip.read(file, &format!("Metadata/pick_{plate}.png"), 16 << 20)?;
    let mut shapes = picture.and_then(|bytes| Labels::png(&bytes)).map(|labels| (labels.area(), labels.outlines()));
    let names: Vec<String> = objects.iter().map(|(_, name)| stem(name).to_owned()).collect();
    let part = |((id, _), name): (&(u32, String), String)| Part {
        id: id.to_string(),
        name,
        outlines: shapes.as_mut().and_then(|(_, s)| s.remove(id)).unwrap_or_default(),
    };
    let parts = objects.iter().zip(numbered(&names)).map(part).collect();
    Ok(Some(Plan { parts, area: shapes.map(|(area, _)| area), layers }))
}

/// The outlines of all numbers in such a picture, in its own pixels, y up.
pub fn outlines(png: &[u8]) -> Option<HashMap<u32, Vec<Vec<Point>>>> {
    Labels::png(png).map(|labels| labels.outlines())
}

/// Parts and size out of such a picture alone; `names` has what is known about the numbers.
pub fn from_picture(png: &[u8], names: &[(u32, String)]) -> Option<Plan> {
    let labels = Labels::png(png)?;
    let mut found: Vec<(u32, Vec<Vec<Point>>)> = labels.outlines().into_iter().take(MAX).collect();
    found.sort_by_key(|(id, _)| *id);
    let ids: Vec<String> = found
        .iter()
        .map(|(id, _)| names.iter().find(|(n, _)| n == id).map(|(_, name)| name.clone()).unwrap_or_else(|| format!("Part {id}")))
        .collect();
    let parts = found.into_iter().zip(names_of(&ids)).map(|((id, outlines), name)| Part { id: id.to_string(), name, outlines });
    Some(Plan { parts: parts.collect(), area: Some(labels.area()), layers: None })
}

/// How many layers the print code has, and the numbers of the parts it marks, sorted.
fn header(code: &str) -> (Option<u32>, Vec<u32>) {
    let (mut layers, mut marks) = (None, Vec::new());
    for line in code.lines().take(2000) {
        if let Some(count) = line.strip_prefix("; total layer number:") {
            layers = count.trim().parse().ok();
        } else if let Some(list) = line.strip_prefix("; model label id:") {
            marks = list.split(',').take(MAX).filter_map(|n| n.trim().parse().ok()).collect();
            marks.sort_unstable();
        }
    }
    (layers, marks)
}

/// Numbers and names of the things on one plate, from `slice_info.config`. `None`: the print code does not mark them.
fn slice_info(text: &str, plate: u32) -> Option<Vec<(u32, String)>> {
    let one = plates(text).into_iter().find(|p| p.index == Some(plate))?;
    (one.marked && !one.objects.is_empty()).then_some(one.objects)
}

/// What `slice_info.config` says about one plate.
#[derive(Debug, Default)]
pub struct Sliced {
    pub index: Option<u32>,
    /// The print code marks its parts.
    pub marked: bool,
    pub seconds: Option<u64>,
    pub objects: Vec<(u32, String)>,
    /// Number of the filament, counted from 1, and its weight in grams.
    pub filaments: Vec<(usize, f64)>,
}

pub fn plates(text: &str) -> Vec<Sliced> {
    let mut out: Vec<Sliced> = Vec::new();
    for tag in tags(text) {
        if tag.name == "plate" {
            if out.len() >= 200 {
                break;
            }
            out.push(Sliced::default());
        }
        let Some(plate) = out.last_mut() else { continue };
        let value = || tag.get("value");
        match tag.name {
            "metadata" => match tag.get("key").as_deref() {
                Some("index") => plate.index = value().and_then(|v| v.parse().ok()),
                Some("label_object_enabled") => plate.marked = value().as_deref() == Some("true"),
                Some("prediction") => plate.seconds = value().and_then(|v| v.parse().ok()),
                _ => {}
            },
            "object" if plate.objects.len() < MAX => {
                let id = tag.get("identify_id").and_then(|v| v.parse::<u32>().ok()).filter(|id| *id > 0);
                if let Some(id) = id.filter(|id| !plate.objects.iter().any(|(known, _)| known == id)) {
                    let name = tag.get("name").map(|n| json::clean(&n)).filter(|n| !n.is_empty());
                    plate.objects.push((id, name.unwrap_or_else(|| id.to_string())));
                }
            }
            "filament" if plate.filaments.len() < 256 => {
                let grams = tag.get("used_g").and_then(|g| g.parse::<f64>().ok()).filter(|g| g.is_finite() && *g >= 0.0);
                plate.filaments.extend(tag.get("id").and_then(|id| id.parse().ok()).zip(grams));
            }
            _ => {}
        }
    }
    out
}

struct Tag<'a> {
    name: &'a str,
    rest: &'a str,
}

impl Tag<'_> {
    /// The value of an attribute, in either kind of quotes.
    fn get(&self, key: &str) -> Option<String> {
        let mut rest = self.rest;
        while let Some((name, after)) = rest.split_once('=') {
            let after = after.trim_start();
            let quote = after.chars().next().filter(|q| matches!(q, '"' | '\''))?;
            let (value, more) = after[1..].split_once(quote)?;
            if name.trim() == key {
                return Some(plain(value));
            }
            rest = more;
        }
        None
    }
}

/// The five letters XML hides, and numbers.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest.char_indices().take(12).find(|(_, c)| *c == ';').map(|(i, _)| i);
        let letter = end.and_then(|end| match &rest[1..end] {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            number => {
                let number = number.strip_prefix('#')?;
                let code = match number.strip_prefix('x') {
                    Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                    None => number.parse().ok()?,
                };
                char::from_u32(code)
            }
        });
        match (letter, end) {
            (Some(letter), Some(end)) => {
                out.push(letter);
                rest = &rest[end + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}

fn tags(text: &str) -> impl Iterator<Item = Tag<'_>> {
    text.split('<').skip(1).filter_map(|piece| {
        // a ">" may stand in a quoted name
        let (mut quote, mut end) = (None, None);
        for (i, c) in piece.char_indices() {
            match (quote, c) {
                (None, '>') => {
                    end = Some(i);
                    break;
                }
                (None, '"' | '\'') => quote = Some(c),
                (Some(open), c) if open == c => quote = None,
                _ => {}
            }
        }
        let inside = piece[..end?].trim_end_matches('/');
        let cut = inside.find(char::is_whitespace).unwrap_or(inside.len());
        (!inside.starts_with(['/', '?', '!'])).then(|| Tag { name: &inside[..cut], rest: &inside[cut..] })
    })
}

/// A picture in which each thing has its number as color.
struct Labels {
    width: usize,
    height: usize,
    /// 0: nothing there.
    ids: Vec<u32>,
}

impl Labels {
    fn png(bytes: &[u8]) -> Option<Self> {
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().ok()?;
        let (width, height) = (reader.info().width as usize, reader.info().height as usize);
        if width == 0 || height == 0 || width.checked_mul(height)? > 4096 * 4096 {
            return None;
        }
        let mut pixels = vec![0; reader.output_buffer_size()?];
        let frame = reader.next_frame(&mut pixels).ok()?;
        let wide = match frame.color_type {
            png::ColorType::Rgba => 4,
            png::ColorType::Rgb => 3,
            _ => return None,
        };
        let ids = pixels
            .chunks_exact(wide)
            .take(width * height)
            .map(|p| if wide == 4 && p[3] == 0 { 0 } else { u32::from(p[0]) | u32::from(p[1]) << 8 | u32::from(p[2]) << 16 })
            .collect::<Vec<_>>();
        (ids.len() == width * height).then_some(Self { width, height, ids })
    }

    fn area(&self) -> [f32; 4] {
        [0.0, 0.0, self.width as f32, self.height as f32]
    }

    fn at(&self, x: i32, y: i32) -> u32 {
        let inside = (0..self.width as i32).contains(&x) && (0..self.height as i32).contains(&y);
        if inside { self.ids[y as usize * self.width + x as usize] } else { 0 }
    }

    /// The outer edges of each color, with few points; y goes up in them.
    fn outlines(&self) -> HashMap<u32, Vec<Vec<Point>>> {
        type Corner = (i32, i32);
        // each edge between a pixel and its surroundings, clockwise to the eye
        let mut edges: HashMap<u32, HashMap<Corner, Vec<Corner>>> = HashMap::new();
        for y in 0..self.height as i32 {
            for x in 0..self.width as i32 {
                let id = self.at(x, y);
                if id == 0 {
                    continue;
                }
                for (there, from, to) in [
                    ((x, y - 1), (x, y), (x + 1, y)),
                    ((x + 1, y), (x + 1, y), (x + 1, y + 1)),
                    ((x, y + 1), (x + 1, y + 1), (x, y + 1)),
                    ((x - 1, y), (x, y + 1), (x, y)),
                ] {
                    if self.at(there.0, there.1) != id {
                        edges.entry(id).or_default().entry(from).or_default().push(to);
                    }
                }
            }
        }
        let height = self.height as f32;
        let mut out = HashMap::new();
        for (id, mut open) in edges {
            let mut loops: Vec<(i64, Vec<Point>)> = Vec::new();
            let mut starts: Vec<Corner> = open.keys().copied().collect();
            starts.sort_unstable();
            for start in starts {
                while let Some(mut to) = open.get_mut(&start).and_then(Vec::pop) {
                    let (mut path, mut from) = (vec![start], start);
                    while to != start {
                        path.push(to);
                        let Some(next) = open.get_mut(&to).filter(|n| !n.is_empty()) else { break };
                        // where two pixels only touch at a corner, stay at the same one: turn right
                        let right = (to.0 - (to.1 - from.1), to.1 + (to.0 - from.0));
                        let which = next.iter().position(|n| *n == right).unwrap_or(next.len() - 1);
                        from = to;
                        to = next.swap_remove(which);
                    }
                    let twice: i64 = path
                        .iter()
                        .zip(path.iter().cycle().skip(1))
                        .map(|(a, b)| i64::from(a.0) * i64::from(b.1) - i64::from(b.0) * i64::from(a.1))
                        .sum();
                    // holes go the other way round, and specks are not worth a line
                    if twice > 8 {
                        let points: Vec<Point> = path.iter().map(|(x, y)| [*x as f32, height - *y as f32]).collect();
                        loops.push((twice, simple(&points, 1.0)));
                    }
                }
            }
            loops.sort_by_key(|(area, _)| -area);
            loops.truncate(20);
            out.insert(id, loops.into_iter().map(|(_, points)| points).collect());
        }
        out
    }
}

/// A closed line with as few points as `off` allows (Douglas and Peucker).
fn simple(points: &[Point], off: f32) -> Vec<Point> {
    let far = |a: Point, b: Point| (a[0] - b[0]).hypot(a[1] - b[1]);
    // the two ends that stay: the first point and the one farthest from it
    let middle = (0..points.len()).max_by(|a, b| far(points[*a], points[0]).total_cmp(&far(points[*b], points[0]))).unwrap_or(0);
    let mut keep = vec![false; points.len() + 1];
    (keep[0], keep[middle]) = (true, true);
    let at = |i: usize| points[i % points.len()];
    let mut work = vec![(0, middle), (middle, points.len())];
    while let Some((from, to)) = work.pop() {
        let (a, b) = (at(from), at(to));
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let length = dx.hypot(dy);
        let distance = |p: Point| if length == 0.0 { far(p, a) } else { ((p[0] - a[0]) * dy - (p[1] - a[1]) * dx).abs() / length };
        let worst = (from + 1..to).map(|i| (i, distance(at(i)))).max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((i, distance)) = worst
            && distance > off
        {
            keep[i] = true;
            work.extend([(from, i), (i, to)]);
        }
    }
    let out: Vec<Point> = points.iter().zip(keep).filter(|(_, keep)| *keep).map(|(p, _)| *p).collect();
    // something thin and small would become a line
    if out.len() < 3 { points.to_vec() } else { out }
}

/// Everything of a stream, up to a limit.
pub(crate) fn all(from: impl Read, max: u64) -> std::io::Result<Vec<u8>> {
    let mut out = Vec::new();
    from.take(max + 1).read_to_end(&mut out)?;
    if out.len() as u64 > max { Err(std::io::ErrorKind::FileTooLarge.into()) } else { Ok(out) }
}

/// Test data: a sliced project file with some squares on its plate.
#[cfg(any(test, feature = "standins"))]
pub fn test_project(parts: &[(u32, &str)], marked: bool) -> Vec<u8> {
    test_plates(&[parts], marked)
}

/// The same with several plates.
#[cfg(any(test, feature = "standins"))]
pub fn test_plates(plates: &[&[(u32, &str)]], marked: bool) -> Vec<u8> {
    let hide = |name: &str| name.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;");
    let object = |(id, name): &(u32, &str)| format!("    <object identify_id=\"{id}\" name=\"{}\" skipped=\"false\" />\n", hide(name));
    let mut info = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<config>\n  <header>\n    <header_item key=\"X-BBL-Client-Type\" value=\"slicer\"/>\n  </header>\n",
    );
    let mut files = Vec::new();
    for (i, parts) in plates.iter().enumerate() {
        let n = i + 1;
        let objects: String = parts.iter().map(object).collect();
        info += &format!(
            "  <plate>\n    <metadata key=\"index\" value=\"{n}\"/>\n    <metadata key=\"label_object_enabled\" value=\"{marked}\"/>\n{objects}    <filament id=\"1\" type=\"PLA\"/>\n  </plate>\n"
        );
        let list = parts.iter().map(|(id, _)| id.to_string()).collect::<Vec<_>>().join(",");
        let marks = if marked { format!("; model label id: {list}\n") } else { String::new() };
        let code = format!("; HEADER_BLOCK_START\n; total layer number: 100\n{marks}; HEADER_BLOCK_END\nG28\n");
        files.push((format!("Metadata/plate_{n}.gcode"), code.into_bytes()));
        files.push((format!("Metadata/pick_{n}.png"), test_picture(parts)));
    }
    files.push(("Metadata/slice_info.config".into(), (info + "</config>\n").into_bytes()));
    crate::zip::write(&files.iter().map(|(name, bytes)| (name.as_str(), &bytes[..])).collect::<Vec<_>>())
}

#[cfg(any(test, feature = "standins"))]
fn test_picture(parts: &[(u32, &str)]) -> Vec<u8> {
    let side = 128;
    let mut pixels = vec![0u8; side * side * 4];
    let across = (parts.len() as f64).sqrt().ceil().max(1.0) as usize;
    let cell = side / across;
    for (i, (id, _)) in parts.iter().enumerate() {
        let (left, top) = (i % across * cell, i / across * cell);
        for y in top + cell / 8..top + cell - cell / 8 {
            for x in left + cell / 8..left + cell - cell / 8 {
                let at = (y * side + x) * 4;
                pixels[at..at + 4].copy_from_slice(&[*id as u8, (id >> 8) as u8, (id >> 16) as u8, 255]);
            }
        }
    }
    let mut picture = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut picture, side as u32, side as u32);
        encoder.set_color(png::ColorType::Rgba);
        let mut writer = encoder.write_header().expect("a picture");
        writer.write_image_data(&pixels).expect("a picture");
    }
    picture
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use std::io::Cursor;

    #[test]
    fn something_to_choose_from() {
        let now = |count, skipped: usize| Now { count, skipped: vec!["a".into(); skipped], current: None }.choice();
        assert!(now(None, 0) && now(Some(2), 0) && now(Some(3), 1));
        assert!(!now(Some(1), 0) && !now(Some(0), 0) && !now(Some(2), 1));
    }

    #[test]
    fn a_project_file() {
        let bytes = test_project(&[(206, "Hook & eye"), (70_000, "Box"), (300, "Box")], true);
        let plan = project(&mut Cursor::new(&bytes), None).unwrap().unwrap();
        let short: Vec<_> = plan.parts.iter().map(|p| (p.id.as_str(), p.name.as_str(), p.outlines.len())).collect();
        assert_eq!(short, [("206", "Hook & eye", 1), ("70000", "Box (1)", 1), ("300", "Box (2)", 1)]);
        assert_eq!(plan.area, Some([0.0, 0.0, 128.0, 128.0]));
        // the first square is at the back on the left, four corners are enough for it
        let first = &plan.parts[0].outlines[0];
        assert_eq!(first.len(), 4);
        assert!(first.iter().all(|[x, y]| (8.0..=56.0).contains(x) && (72.0..=120.0).contains(y)), "{first:?}");
        assert_eq!(project(&mut Cursor::new(&bytes), Some(1)).unwrap().unwrap(), plan);
        // a plate that is not there: the only one that is
        assert_eq!(project(&mut Cursor::new(&bytes), Some(4)).unwrap().unwrap(), plan);
        // the lists in the print code and beside it differ
        let at = bytes.windows(4).position(|w| w == b"206,").unwrap();
        let mut other = bytes.clone();
        other[at] = b'9';
        assert_eq!(project(&mut Cursor::new(&other), None).unwrap(), None);
        assert!(project(&mut Cursor::new(test_project(&[(1, "a"), (2, "b")], false)), None).unwrap().is_none());
        assert!(project(&mut Cursor::new(b"no zip file at all"), None).is_err());
        for cut in (0..bytes.len()).step_by(97) {
            let _ = project(&mut Cursor::new(&bytes[..cut]), None);
        }
        let text = plan.json().to_string();
        assert!(text.contains("\"area\":[0.0,0.0,128.0,128.0]") && text.contains("\"name\":\"Hook & eye\""), "{text}");
    }

    #[test]
    fn the_right_plate_or_none() {
        let bytes = test_plates(&[&[(11, "Clip"), (12, "Clip")], &[(21, "Clip"), (22, "Lid"), (23, "Clip")]], true);
        let ids = |plate| {
            project(&mut Cursor::new(&bytes), plate).map(|p| p.unwrap().parts.into_iter().map(|p| (p.id, p.name)).collect::<Vec<_>>())
        };
        let pairs = |list: &[(&str, &str)]| list.iter().map(|(a, b)| ((*a).to_owned(), (*b).to_owned())).collect::<Vec<_>>();
        assert_eq!(ids(Some(1)).unwrap(), pairs(&[("11", "Clip (1)"), ("12", "Clip (2)")]));
        assert_eq!(ids(Some(2)).unwrap(), pairs(&[("21", "Clip (1)"), ("22", "Lid"), ("23", "Clip (2)")]));
        assert_eq!(ids(None).unwrap_err().kind, Kind::Unsupported);
        assert_eq!(ids(Some(3)).unwrap_err().kind, Kind::Unsupported);
        // the picture belongs to the plate, and each copy to its own place in it
        let plan = project(&mut Cursor::new(&bytes), Some(2)).unwrap().unwrap();
        let left = |i: usize| plan.parts[i].outlines[0].iter().map(|p| p[0]).fold(f32::MAX, f32::min);
        let back = |i: usize| plan.parts[i].outlines[0].iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        assert!(left(0) < 64.0 && left(1) >= 64.0 && left(2) < 64.0 && back(0) > 64.0 && back(2) <= 64.0);
        assert_eq!(plan.layers, Some(100));
    }

    #[test]
    fn plates_are_told_apart() {
        let text = r#"<config><plate><metadata key="index" value="1"/><metadata key="label_object_enabled" value="true"/><object identify_id="5" name="one > two" skipped="false"/></plate>
            <plate><metadata key='index' value='2'/><metadata key='label_object_enabled' value='true'/><object identify_id='7' name='&#252;ber'/><object identify_id='x'/><object identify_id='7'/></plate></config>"#;
        assert_eq!(slice_info(text, 1).unwrap(), [(5, "one > two".to_owned())]);
        assert_eq!(slice_info(text, 2).unwrap(), [(7, "über".to_owned())]);
        assert_eq!(slice_info(text, 3), None);
        assert_eq!(slice_info("", 1), None);
        assert_eq!(plain("a &amp; b &x; & &#x41;"), "a & b &x; & A");
    }

    #[test]
    fn outlines_of_odd_shapes() {
        let draw = |rows: &[&str]| {
            let ids = rows.iter().flat_map(|r| r.bytes()).map(|b| if b == b'.' { 0 } else { u32::from(b - b'0') }).collect();
            Labels { width: rows[0].len(), height: rows.len(), ids }.outlines()
        };
        // a ring: the hole is no outline of its own
        let ring = draw(&["11111", "11111", "11.11", "11111", "11111"]);
        assert_eq!((ring.len(), ring[&1].len()), (1, 1));
        // two blocks that only touch at a corner stay two
        let two = draw(&["111...", "111...", "111...", "...111", "...111", "...111"]);
        assert_eq!(two[&1].len(), 2, "{two:?}");
        // one thing beside another, and one behind a gap
        let more = draw(&["111222", "111222", "111222", "......", "111...", "111...", "111..."]);
        assert_eq!((more[&1].len(), more[&2].len()), (2, 1));
        assert_eq!(more[&2][0].len(), 4);
        assert!(draw(&["1"]).get(&1).is_some_and(Vec::is_empty), "a speck");
        assert!(draw(&["..", ".."]).is_empty());
    }

    proptest! {
        #[test]
        fn any_picture(width in 1usize..12, ids in proptest::collection::vec(0u32..4, 1..100)) {
            let height = ids.len() / width;
            prop_assume!(height > 0);
            let labels = Labels { width, height, ids: ids[..width * height].to_vec() };
            for (id, outlines) in labels.outlines() {
                prop_assert!(id > 0 && outlines.iter().all(|o| o.len() >= 3));
            }
        }

        #[test]
        fn any_text(text in "[<>/a-z=\"' &;#0-9]{0,80}", id in ".{0,20}") {
            let _ = slice_info(&text, 1);
            plain(&text);
            klipper(&[json!({"name": id, "center": text, "polygon": [text, [1, id]]})]);
        }
    }
}
