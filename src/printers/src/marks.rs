//! What the newest software of Creality printers wants in a print file before it can leave out a part: two pictures of the
//! plate from above, one of them with the number of each part as its color, and a list of these numbers at the end.
//!
//! Creality Print writes this since version 7 (open source: `GCode/Thumbnails.hpp`, `GCode.cpp`, `GCodeProcessor.cpp`). Here
//! it is made from what the print code says itself (`EXCLUDE_OBJECT_DEFINE`), right before the file goes to such a printer. All
//! of it are comments; not one order is changed.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::Value;
use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, BufWriter, Read, Seek, SeekFrom, Write};

/// Creality Print offers it for so many parts at most.
const MOST: usize = 64;
const SIDE: usize = 300;
const LINE_MAX: u64 = 1 << 20;
const ROW: usize = 78;

struct Part {
    name: String,
    outline: Vec<[f64; 2]>,
    /// where its last line of plastic ends, and where in the file its last end stands
    end: Option<([f64; 3], u64)>,
}

#[derive(Default)]
struct Look {
    parts: Vec<Part>,
    /// the pictures come after this line
    after: usize,
    plate: Option<[f64; 4]>,
}

/// One line without its end, or nothing at the end of the file.
fn line(from: &mut impl BufRead, out: &mut Vec<u8>) -> io::Result<bool> {
    out.clear();
    if from.take(LINE_MAX).read_until(b'\n', out)? == 0 {
        return Ok(false);
    }
    if out.last() == Some(&b'\n') {
        out.pop();
    }
    Ok(true)
}

fn word<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.split(' ').find_map(|w| w.strip_prefix(key))
}

/// Looks through the file. `None`: nothing can or needs to be added.
fn look(from: &mut impl BufRead) -> io::Result<Option<Look>> {
    let (mut out, mut text, mut number, mut begun) = (Look::default(), Vec::new(), 0, false);
    while line(from, &mut text)? {
        number += 1;
        // most lines are moves
        if !matches!(text.first(), Some(b';' | b'E')) {
            continue;
        }
        let Ok(text) = std::str::from_utf8(&text) else { continue };
        let text = text.trim_end();
        if text.starts_with("; PLATE_PICK_IMAGE_BLOCK_START") {
            return Ok(None);
        } else if text == "; EXECUTABLE_BLOCK_START" && !begun {
            begun = true;
            if out.after == 0 {
                out.after = number - 1;
            }
        } else if text == "; THUMBNAIL_BLOCK_END" && !begun {
            out.after = number;
        } else if let Some(area) = text.strip_prefix("; printable_area = ") {
            let points: Vec<[f64; 2]> =
                area.split(',').filter_map(|p| p.split_once('x')).filter_map(|(x, y)| Some([x.parse().ok()?, y.parse().ok()?])).collect();
            out.plate = around(points.iter());
        } else if let Some(rest) = text.strip_prefix("EXCLUDE_OBJECT_DEFINE ") {
            let Some(name) = word(rest, "NAME=").filter(|n| !n.is_empty()) else { continue };
            let points = word(rest, "POLYGON=").and_then(|p| serde_json::from_str::<Value>(p).ok()).unwrap_or(Value::Null);
            let outline = points.as_array().into_iter().flatten().filter_map(|p| Some([p[0].as_f64()?, p[1].as_f64()?])).collect();
            if !out.parts.iter().any(|p| p.name == name) {
                out.parts.push(Part { name: name.to_owned(), outline, end: None });
            }
        }
    }
    let fit = (2..=MOST).contains(&out.parts.len()) && out.parts.iter().all(|p| p.outline.len() >= 3);
    Ok((begun && fit).then_some(out))
}

/// Left, front, right and back of some points.
fn around<'a>(points: impl Iterator<Item = &'a [f64; 2]>) -> Option<[f64; 4]> {
    let mut out = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for [x, y] in points.filter(|p| p.iter().all(|v| v.abs() < 1e5)) {
        out = [out[0].min(*x), out[1].min(*y), out[2].max(*x), out[3].max(*y)];
    }
    (out[2] > out[0] && out[3] > out[1]).then_some(out)
}

/// The two pictures: for people, and with the numbers (from 1 on) as colors.
fn pictures(parts: &[Part], plate: Option<[f64; 4]>) -> Option<[Vec<u8>; 2]> {
    let [left, front, right, back] = plate.or_else(|| around(parts.iter().flat_map(|p| &p.outline)))?;
    let scale = SIDE as f64 / (right - left).max(back - front);
    let (middle_x, middle_y) = (f64::midpoint(left, right), f64::midpoint(front, back));
    let half = SIDE as f64 / 2.0;
    let mut shown = [vec![0u8; SIDE * SIDE * 4], vec![0u8; SIDE * SIDE * 4]];
    for (i, part) in parts.iter().enumerate() {
        let points: Vec<[f64; 2]> =
            part.outline.iter().map(|[x, y]| [(x - middle_x) * scale + half, half - (y - middle_y) * scale]).collect();
        let [x0, y0, x1, y1] = around(points.iter())?;
        let span = |from: f64, to: f64| (from.floor().max(0.0) as usize)..(to.ceil().clamp(0.0, SIDE as f64) as usize);
        for y in span(y0, y1) {
            for x in span(x0, x1) {
                let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                let next = points.iter().cycle().skip(1);
                let crossed = points
                    .iter()
                    .zip(next)
                    .filter(|(a, b)| (a[1] > py) != (b[1] > py) && px < (b[0] - a[0]) * (py - a[1]) / (b[1] - a[1]) + a[0]);
                if crossed.count() % 2 == 1 {
                    let at = (y * SIDE + x) * 4;
                    let shade = 150 + (i * 37 % 80) as u8;
                    shown[0][at..at + 4].copy_from_slice(&[shade, shade, shade, 255]);
                    let id = (i + 1) as u32;
                    shown[1][at..at + 4].copy_from_slice(&[id as u8, (id >> 8) as u8, (id >> 16) as u8, 255]);
                }
            }
        }
    }
    // each one has to be there, or the wrong ones would seem to be all
    let all = (1..=parts.len() as u32).all(|id| shown[1].chunks_exact(4).any(|p| p[3] == 255 && u32::from(p[0]) == id));
    if !all {
        return None;
    }
    let [top, pick] = shown.map(|pixels| {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, SIDE as u32, SIDE as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.write_header().and_then(|mut w| w.write_image_data(&pixels)).ok().map(|()| out)
    });
    Some([top?, pick?])
}

fn block(name: &str, picture: &[u8], more: &str) -> String {
    let (coded, big) = (STANDARD.encode(picture), name.to_uppercase());
    let mut out = format!("; {big}_BLOCK_START\n\n;\n; {name} begin {SIDE}x{SIDE} {} format=png{more}\n", coded.len());
    for row in coded.as_bytes().chunks(ROW) {
        out += "; ";
        out += &String::from_utf8_lossy(row);
        out += "\n";
    }
    out + &format!("; {name} end\n; {big}_BLOCK_END\n\n")
}

/// Where the head is, for the end of the last line of plastic.
#[derive(Default)]
struct Head {
    at: [f64; 3],
    relative: bool,
    /// the extruder counts from the last place, not from the start
    relative_e: bool,
    e: f64,
}

impl Head {
    /// Follows a line; true if plastic came out while the head moved.
    fn follow(&mut self, text: &str) -> bool {
        let (order, rest) = text.split(';').next().unwrap_or_default().trim_end().split_once(' ').unwrap_or((text, ""));
        match order {
            "G90" => self.relative = false,
            "G91" => self.relative = true,
            "M82" => self.relative_e = false,
            "M83" => self.relative_e = true,
            "G92" => {
                if let Some(e) = word(rest, "E").and_then(|e| e.parse().ok()) {
                    self.e = e;
                }
            }
            "G0" | "G1" | "G2" | "G3" => {
                let mut moved = false;
                for (i, axis) in ["X", "Y", "Z"].iter().enumerate() {
                    if let Some(v) = word(rest, axis).and_then(|v| v.parse::<f64>().ok()) {
                        let to = if self.relative { self.at[i] + v } else { v };
                        moved |= i < 2 && to != self.at[i];
                        self.at[i] = to;
                    }
                }
                if let Some(e) = word(rest, "E").and_then(|e| e.parse::<f64>().ok()) {
                    let out = if self.relative_e { e } else { e - self.e };
                    self.e = if self.relative_e { self.e + e } else { e };
                    return out > 0.0 && (moved || matches!(order, "G2" | "G3"));
                }
            }
            _ => {}
        }
        false
    }
}

/// Counts what goes through, because the list at the end names places in the file.
struct Counted<W> {
    to: W,
    at: u64,
}

impl<W: Write> Counted<W> {
    fn put(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.at += bytes.len() as u64;
        self.to.write_all(bytes)
    }
}

/// Copies the print file and adds pictures and numbers. False: nothing was written, the file is good as it is or cannot be
/// marked.
pub fn mark(from: &mut (impl Read + Seek), to: impl Write) -> io::Result<bool> {
    from.seek(SeekFrom::Start(0))?;
    let Some(mut found) = look(&mut BufReader::with_capacity(256 << 10, &mut *from))? else { return Ok(false) };
    let Some([top, pick]) = pictures(&found.parts, found.plate) else { return Ok(false) };
    from.seek(SeekFrom::Start(0))?;
    let mut from = BufReader::with_capacity(256 << 10, from);
    let mut out = Counted { to: BufWriter::with_capacity(256 << 10, to), at: 0 };
    let places: HashMap<String, usize> = found.parts.iter().enumerate().map(|(i, p)| (p.name.clone(), i)).collect();
    let (mut text, mut number, mut head, mut now, mut listed) = (Vec::new(), 0, Head::default(), None, false);
    let mut last: Option<[f64; 3]> = None;
    while line(&mut from, &mut text)? {
        let words = std::str::from_utf8(&text).unwrap_or_default().trim_end().to_owned();
        if let Some(i) = words.strip_prefix("EXCLUDE_OBJECT_START NAME=").and_then(|n| places.get(n)).copied() {
            out.put(format!("; OBJECT_ID: {}\n", i + 1).as_bytes())?;
            (now, last) = (Some(i), None);
        }
        out.put(&text)?;
        let line_end = out.at;
        out.put(b"\n")?;
        number += 1;
        if number == found.after {
            out.put(
                format!("\n{}{}", block("plate_top_image", &top, ""), block("plate_pick_image", &pick, " id_encoding=rgb24_le")).as_bytes(),
            )?;
        }
        if let Some(i) = words.strip_prefix("EXCLUDE_OBJECT_END NAME=").and_then(|n| places.get(n)).copied() {
            out.put(b"; OBJECT_ID: -1\n")?;
            let part = &mut found.parts[i];
            let place = last.or(part.end.map(|(place, _)| place));
            part.end = place.map(|place| (place, line_end));
            now = None;
        } else if words == "; EXECUTABLE_BLOCK_END" && !listed {
            listed = true;
            out.put(list(&found.parts).as_bytes())?;
        } else if head.follow(&words) && now.is_some() {
            last = Some(head.at);
        }
    }
    if !listed {
        out.put(list(&found.parts).as_bytes())?;
    }
    out.to.flush()?;
    Ok(true)
}

fn list(parts: &[Part]) -> String {
    let mut out = String::from("\n; EXCLUDE_OBJECT_ID_BLOCK_START\n");
    for (i, part) in parts.iter().enumerate() {
        if let Some(([x, y, z], offset)) = part.end {
            out += &format!("; EXCLUDE_OBJECT_ID ID={} NAME={} END_OFFSET={offset} END_POS=({x:.3},{y:.3},{z:.3})\n", i + 1, part.name);
        }
    }
    out + "; EXCLUDE_OBJECT_ID_BLOCK_END\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    const CODE: &str = "; HEADER_BLOCK_START\n; HEADER_BLOCK_END\n\n; THUMBNAIL_BLOCK_START\n; thumbnail begin 1x1 4\n; AAAA\n; THUMBNAIL_BLOCK_END\n\n; EXECUTABLE_BLOCK_START\n\
        EXCLUDE_OBJECT_DEFINE NAME=Clip_id_0_copy_0 CENTER=50,50 POLYGON=[[40,40],[60,40],[60,60],[40,60],[40,40]]\n\
        EXCLUDE_OBJECT_DEFINE NAME=Clip_id_0_copy_1 CENTER=150,50 POLYGON=[[140,40],[160,40],[160,60],[140,60],[140,40]]\n\
        M83\nG90\nEXCLUDE_OBJECT_START NAME=Clip_id_0_copy_1\nG1 X140 Y40 Z.2 F3000\nG1 X160 Y40 E.5 ; wall\nG1 X150 Y41 E-.1\nEXCLUDE_OBJECT_END NAME=Clip_id_0_copy_1\n\
        EXCLUDE_OBJECT_START NAME=Clip_id_0_copy_0\nG1 X40 Y40\nG3 I5 J5 E.4\nEXCLUDE_OBJECT_END NAME=Clip_id_0_copy_0\nG1 X0 Y0 E1\n; EXECUTABLE_BLOCK_END\n\n; CONFIG_BLOCK_START\n; printable_area = 0x0,200x0,200x200,0x200\n; CONFIG_BLOCK_END\n";

    fn marked(code: &str) -> Option<String> {
        let mut out = Vec::new();
        mark(&mut Cursor::new(code.as_bytes()), &mut out).unwrap().then(|| String::from_utf8(out).unwrap())
    }

    /// Everything that is not a comment.
    fn orders(code: &str) -> Vec<&str> {
        code.lines().filter(|l| !l.starts_with(';') && !l.is_empty()).collect()
    }

    #[test]
    fn pictures_and_numbers_and_not_one_order_more() {
        let out = marked(CODE).unwrap();
        assert_eq!(orders(&out), orders(CODE));
        // the list: which number, and where in this very file the part ends
        let list: Vec<&str> = out.lines().filter(|l| l.starts_with("; EXCLUDE_OBJECT_ID ")).collect();
        assert!(
            list[0].starts_with("; EXCLUDE_OBJECT_ID ID=1 NAME=Clip_id_0_copy_0 END_OFFSET=")
                && list[0].ends_with("END_POS=(40.000,40.000,0.200)"),
            "{list:?}"
        );
        assert!(list[1].contains("ID=2 NAME=Clip_id_0_copy_1 ") && list[1].ends_with("END_POS=(160.000,40.000,0.200)"), "{list:?}");
        for line in &list {
            let (name, at) = (word(line, "NAME=").unwrap(), word(line, "END_OFFSET=").unwrap().parse::<usize>().unwrap());
            assert!(out[..at].ends_with(&format!("EXCLUDE_OBJECT_END NAME={name}")) && out[at..].starts_with("\n; OBJECT_ID: -1\n"));
        }
        assert!(out.contains("; OBJECT_ID: 2\nEXCLUDE_OBJECT_START NAME=Clip_id_0_copy_1\n"));
        // the pictures stand between the small pictures and the orders
        let place = |text: &str| out.find(text).unwrap_or_else(|| panic!("{text}"));
        assert!(
            place("; THUMBNAIL_BLOCK_END") < place("; PLATE_TOP_IMAGE_BLOCK_START")
                && place("; PLATE_PICK_IMAGE_BLOCK_END") < place("; EXECUTABLE_BLOCK_START")
        );
        let begin = place("; plate_pick_image begin 300x300 ");
        let (head, rest) = out[begin..].split_once('\n').unwrap();
        let coded: String = rest.lines().take_while(|l| *l != "; plate_pick_image end").map(|l| l.strip_prefix("; ").unwrap()).collect();
        assert_eq!(head, format!("; plate_pick_image begin 300x300 {} format=png id_encoding=rgb24_le", coded.len()));
        // the second clip stands on the right at the front, as the plate lies before the person
        let outlines = crate::parts::outlines(&STANDARD.decode(coded).unwrap()).unwrap();
        let middle = |id: u32| {
            let o = &outlines[&id][0];
            [0, 1].map(|i| o.iter().map(|p| p[i]).sum::<f32>() / o.len() as f32)
        };
        assert_eq!((middle(1), middle(2), outlines.len()), ([75.0, 75.0], [225.0, 75.0], 2));
        assert_eq!(marked(&out), None, "once is enough");
    }

    #[test]
    fn files_that_stay_as_they_are() {
        let one: String = CODE.lines().filter(|l| !l.contains("DEFINE NAME=Clip_id_0_copy_1")).map(|l| format!("{l}\n")).collect();
        for code in [one.as_str(), "", "G28\nG1 X5 E1\n", &CODE.replace("EXECUTABLE_BLOCK_START", "x"), &CODE.replace("POLYGON=", "P=")] {
            assert_eq!(marked(code), None);
        }
        // two in the same place: one could not be told from the other
        assert_eq!(
            marked(&CODE.replace("[[140,40],[160,40],[160,60],[140,60],[140,40]]", "[[40,40],[60,40],[60,60],[40,60],[40,40]]")),
            None
        );
        let many: String = (0..65).map(|i| format!("EXCLUDE_OBJECT_DEFINE NAME=P{i} POLYGON=[[{i},0],[{i}.9,0],[{i}.9,9]]\n")).collect();
        assert_eq!(marked(&format!("; EXECUTABLE_BLOCK_START\n{many}")), None);
    }
}
