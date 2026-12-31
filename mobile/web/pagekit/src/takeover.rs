//! The settings of a print file (OrcaSlicer, Bambu Studio, PrusaSlicer, Cura) as presets of the person's own. What a file says is read by the engine's
//! src/printers/src/settings.rs, the same as in the app; core/src/SettingsFile.cpp says what that would change here. The page reads only the pieces
//! of the file where settings can be: print files may be larger than what a phone has room for.
use crate::{draw::icon, extra::{b, check, main_button, strings, t}, words::escape as esc};
use serde_json::{Value, json};
use station::settings::{self, Found, NOTHING, PACKED};
use std::fmt::Write;

pub const KINDS: &str = ".gcode,.gco,.g,.bgcode,.3mf";
/// Pictures come first in a print file and settings at its end; Bambu Studio writes them at the beginning.
const HEAD: u64 = 1 << 20;
const TAIL: u64 = 4 << 20;
/// at most this much of one piece is unpacked
const MOST: usize = 16 << 20;

/// `piece`: so many bytes of the file from there on. `Err`: what the person is told, and what may help.
pub async fn read(size: u64, piece: impl AsyncFn(u64, u64) -> Result<Vec<u8>, String>) -> Result<Found, [String; 2]> {
    let say = |w: [&str; 2]| w.map(str::to_string);
    let get = async |from: u64, most: u64| piece(from, most.min(size.saturating_sub(from))).await.map_err(|e| [e, String::new()]);
    let text = |d: &[u8]| String::from_utf8_lossy(d).into_owned();
    let found = match get(0, 4).await?.as_slice() {
        b"PK\x03\x04" => packed(size, &get).await?,
        b"GCDE" => settings::binary(&get(0, 2 * MOST as u64).await?, inflate).map_err(|()| say(PACKED))?,
        _ => { let (head, tail) = (get(0, HEAD).await?, get(size.saturating_sub(TAIL), TAIL).await?); settings::read(&text(&head), &text(&tail)) }
    };
    found.ok_or_else(|| say(NOTHING))
}
fn inflate(d: &[u8]) -> Option<Vec<u8>> { miniz_oxide::inflate::decompress_to_vec_with_limit(d, MOST).ok() }

/// A sliced project, or one of PrusaSlicer: a ZIP file with its list of contents at the end.
async fn packed(size: u64, get: &impl AsyncFn(u64, u64) -> Result<Vec<u8>, [String; 2]>) -> Result<Option<Found>, [String; 2]> {
    // the end of the list may be followed by a remark of up to 64 KB
    let end = get(size.saturating_sub(22 + 65536), 22 + 65536).await?;
    let Some((from, long)) = contents(&end) else { return Ok(None) };
    let list = get(from, long.min(MOST as u64)).await?;
    for (name, understood) in [("Metadata/project_settings.config", settings::project as fn(&str) -> Option<Found>), ("Metadata/Slic3r_PE.config", settings::prusa_project)] {
        let Some(e) = entry(&list, name) else { continue };
        if e.size > MOST as u64 || e.packed > MOST as u64 { continue }
        // its own head says how much stands before the data
        let head = get(e.at, 30).await?;
        let (Some(n), Some(extra)) = (number(&head, 26, 2), number(&head, 28, 2)) else { continue };
        let data = get(e.at + 30 + n + extra, e.packed).await?;
        let Some(d) = (match e.method { 0 => Some(data), 8 => inflate(&data), _ => None }) else { continue };
        if let Some(f) = understood(&String::from_utf8_lossy(&d)) { return Ok(Some(f)) }
    }
    Ok(None)
}
fn number(d: &[u8], at: usize, n: usize) -> Option<u64> {
    Some(d.get(at..at.checked_add(n)?)?.iter().rev().fold(0, |v, &b| v << 8 | u64::from(b)))
}
/// Where the list of contents is, and how long.
fn contents(end: &[u8]) -> Option<(u64, u64)> {
    let at = (0..=end.len().checked_sub(22)?).rev().find(|&i| end[i..].starts_with(b"PK\x05\x06"))?;
    Some((number(end, at + 16, 4)?, number(end, at + 12, 4)?))
}
struct Entry { method: u64, packed: u64, size: u64, at: u64 }
fn entry(list: &[u8], name: &str) -> Option<Entry> {
    let mut i = 0;
    while list.get(i..)?.starts_with(b"PK\x01\x02") {
        let long = |k: usize| number(list, i + k, 2).map(|n| n as usize);
        let n = long(28)?;
        if list.get(i + 46..i + 46 + n)? == name.as_bytes() {
            return Some(Entry { method: number(list, i + 10, 2)?, packed: number(list, i + 20, 4)?, size: number(list, i + 24, 4)?, at: number(list, i + 42, 4)? });
        }
        i += 46 + n + long(30)? + long(32)?;
    }
    None
}

/// The name that is suggested for the presets.
pub fn name_of(file: &str) -> String {
    let mut n = file;
    while let Some(m) = [".gcode", ".3mf", ".bgcode", ".gco", ".g"].iter().find_map(|e| n.len().checked_sub(e.len()).and_then(|k| n.get(k..)?.eq_ignore_ascii_case(e).then(|| &n[..k]))) { n = m }
    n.trim().chars().take(60).collect()
}
/// What the box holds. `changes`: the answer of "settings.from_file".
pub fn view(file: &str, found: &Found, changes: &Value) -> Value {
    let mut v = json!({"name": name_of(file), "found": found.json(), "changes": changes, "take": {}});
    // the filament of somebody else's spool is taken only when it is asked for
    v["take"]["print"] = json!(count(&v, "print") > 0);
    v["take"]["filament"] = json!(false);
    v
}
pub fn failed(words: &[String; 2]) -> Value { json!({"error": words}) }
fn count(v: &Value, sort: &str) -> usize { v["changes"][sort]["changes"].as_array().map_or(0, Vec::len) }
/// Which of the two are taken over.
pub fn taken(v: &Value) -> Vec<&'static str> {
    ["print", "filament"].into_iter().filter(|s| b(&v["take"], s) && count(v, s) > 0).collect()
}

pub fn dialog(v: &Value) -> (String, String) {
    let mut o = String::from(r#"<div class="for taken">"#);
    if let Some(e) = v["error"].as_array() {
        let _ = write!(o, r#"<div class="say bad" role="alert"><b>{}</b><p>{}</p></div>"#, esc(e[0].as_str().unwrap_or("")), esc(e.get(1).and_then(Value::as_str).unwrap_or("")));
    }
    let f = &v["found"];
    if let Some(l) = v["done"].as_array() {
        let l: Vec<&str> = l.iter().filter_map(Value::as_str).collect();
        let _ = write!(o, r#"<p role="status">Saved and chosen: {}</p>"#, esc(&l.join(", ")));
        if v["kept"] == false { o += r#"<p class="why">This browser does not let the page keep them. Save them as files under “My presets” to have them again.</p>"#; }
        o += &main_button("taken-ok", "close", "OK", true);
    } else if f.is_object() {
        o += r#"<p class="q">"#;
        for k in ["program", "printer", "process", "filament"] { if !t(f, k).is_empty() { let _ = write!(o, "{}<br>", esc(t(f, k))); } }
        o += "</p>";
        if b(f, "partly") { o += r#"<p class="why">Cura only writes down what was changed from its own profile. The rest stays as it is here.</p>"#; }
        o += "<p>They are saved as your own presets, based on the ones selected now. Your printer stays selected. Speeds made for another printer may be too fast for it.</p>";
        for (sort, title) in [("print", "Print settings"), ("filament", "Filament settings")] {
            let n = count(v, sort);
            let words = if n == 0 { format!("{title}: no changes") } else if n == 1 { format!("{title}: 1 change") } else { format!("{title}: {n} changes") };
            o += &check(&format!("taken-{sort}"), &format!("x:taken:take:{sort}"), &words, b(&v["take"], sort) && n > 0, n > 0);
        }
        let _ = write!(o, r#"<label class="line">Name<input id="taken-name" data-do="x:taken:name" value="{}" autocomplete="off" maxlength="80"></label>"#, esc(t(v, "name")));
        if count(v, "print") + count(v, "filament") > 0 {
            o += r#"<details id="taken-all"><summary>What changes</summary>"#;
            for (sort, title) in [("print", "Print settings"), ("filament", "Filament settings")] {
                let l = v["changes"][sort]["changes"].as_array().map_or(&[][..], Vec::as_slice);
                if l.is_empty() { continue }
                let _ = write!(o, "<h3>{title}</h3><dl>");
                for x in l { let _ = write!(o, "<dt>{}</dt><dd>{} → {}</dd>", esc(t(x, "label")), esc(&short(t(x, "now"))), esc(&short(t(x, "new")))); }
                o += "</dl>";
            }
            o += "</details>";
        }
        let left = [strings(&f["left"]), strings(&v["changes"]["refused"])].concat();
        if !left.is_empty() { let _ = write!(o, r#"<p class="q">Not imported: {}{}</p>"#, esc(&left.iter().take(12).cloned().collect::<Vec<_>>().join(", ")), if left.len() > 12 { " …" } else { "" }); }
        o += r#"<p class="q">Scripts and custom G-code in the file are never imported.</p>"#;
        o += &main_button("taken-go", "x:taken:go", "Save as my presets", !taken(v).is_empty() && !t(v, "name").trim().is_empty());
    } else {
        let _ = write!(o, r#"<p class="answers"><button data-do="x:taken:open" id="taken-other">{}<span>Open another file</span></button></p>"#, icon("folder"));
    }
    ("Settings from a print file".into(), o + "</div>")
}
fn short(s: &str) -> String { if s.chars().count() > 120 { s.chars().take(120).chain(['…']).collect() } else { s.into() } }

#[cfg(target_arch = "wasm32")]
pub mod run {
    use crate::{extra::run::choose, page::*, state::Dialog};
    use serde_json::{Value, json};
    use wasm_bindgen_futures::JsFuture;

    fn put(v: Value) { with(|a| a.s.dialog = Some(Dialog::Extra("taken".into(), v))); render() }
    fn now() -> Option<Value> { with(|a| match &a.s.dialog { Some(Dialog::Extra(k, v)) if k == "taken" => Some(v.clone()), _ => None }) }

    fn open() {
        choose(super::KINDS, false, "Reading the settings", async |l| {
            let Some(f) = l.into_iter().next() else { return Ok(()) };
            let lost = || format!("{} could not be read.", f.name());
            let piece = async |from: u64, most: u64| {
                let part = f.slice_with_f64_and_f64(from as f64, (from + most) as f64).map_err(|_| lost())?;
                Ok(js_sys::Uint8Array::new(&JsFuture::from(part.array_buffer()).await.map_err(|_| lost())?).to_vec())
            };
            let v = match super::read(f.size() as u64, piece).await {
                Err(w) => super::failed(&w),
                Ok(found) => { let c = call("settings.from_file", json!({"print": found.print, "material": found.material})).await?; super::view(&f.name(), &found, &c) }
            };
            put(v);
            Ok(())
        });
    }
    fn keep() {
        let Some(mut v) = now() else { return };
        let take = super::taken(&v);
        let name = v["name"].as_str().unwrap_or("").trim().to_string();
        if take.is_empty() || name.is_empty() { return }
        job("Saving the preset", async move {
            let r = call("settings.from_file", json!({"print": v["found"]["print"], "material": v["found"]["material"], "name": name, "take": take})).await?;
            let mut l: Vec<&str> = ["print", "filament"].iter().filter_map(|s| r[*s]["name"].as_str()).collect();
            l.dedup();
            v["done"] = json!(l);
            v["kept"] = json!(keep_presets().await?);
            refresh().await?;
            put(v);
            Ok(())
        });
    }
    pub fn act(verb: &str, rest: &str, value: &str, done: bool) {
        match verb {
            "open" => open(),
            "go" => keep(),
            "take" => if let Some(mut v) = now() { v["take"][rest] = json!(value == "true"); put(v) },
            // the button follows once the field is left; while it is typed in, nothing moves
            "name" => if let Some(mut v) = now() { v["name"] = json!(value); if done { put(v) } else { with(|a| a.s.dialog = Some(Dialog::Extra("taken".into(), v))) } },
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::tests::sound;
    use std::{cell::Cell, future::Future, pin::pin, task::{Context, Poll, Waker}};

    /// Nothing here ever waits.
    fn now<T>(f: impl Future<Output = T>) -> T {
        match pin!(f).poll(&mut Context::from_waker(Waker::noop())) { Poll::Ready(v) => v, Poll::Pending => panic!("it waits") }
    }
    /// What is found, and how many bytes were read for it.
    fn found(d: &[u8]) -> (Result<Found, [String; 2]>, u64) {
        let n = Cell::new(0);
        let r = now(read(d.len() as u64, async |from, most| { n.set(n.get() + most); d.get(from as usize..(from + most) as usize).map(<[u8]>::to_vec).ok_or_else(|| "beyond the end".to_string()) }));
        (r, n.get())
    }
    fn orca() -> String {
        let filler: String = (0..60).map(|i| format!("; key_{i} = {i}\n")).collect();
        format!("; HEADER_BLOCK_START\n; generated by OrcaSlicer 2.3.1 on 2026-01-01\nG28\n; CONFIG_BLOCK_START\n; wall_loops = 5\n; sparse_infill_density = 33%\n; nozzle_temperature = 231\n; print_settings_id = Fine <b>\n; machine_start_gcode = M999\n; post_process = rm\n{filler}; CONFIG_BLOCK_END\n")
    }
    fn project() -> String {
        let mut v = json!({"wall_loops": "4", "nozzle_temperature": ["222"], "print_settings_id": "Mine", "version": "2.4.0", "from": "project"});
        for i in 0..60 { v[format!("key_{i}")] = json!("1"); }
        v.to_string()
    }

    #[test]
    fn a_print_file_wherever_its_settings_are() {
        let (r, _) = found(orca().as_bytes());
        let f = r.unwrap();
        assert_eq!((f.print["wall_loops"].as_str(), f.material["nozzle_temperature"].as_str()), ("5", "231"));
        assert!(!f.print.contains_key("post_process") && !f.print.contains_key("machine_start_gcode"));
        // a large one is not read as a whole
        let large = ["G1 X1 Y1\n".repeat(3_000_000), orca()].concat();
        let (r, n) = found(large.as_bytes());
        assert_eq!(r.unwrap().print["wall_loops"], "5");
        assert!(n < 6 << 20, "{n} of {}", large.len());
        assert_eq!(found(b"G28\n").0.unwrap_err(), NOTHING.map(str::to_string));
        for short in [&b""[..], b"G", b"PK\x03\x04", b"GCDE"] { assert!(found(short).0.is_err()); }
    }

    #[test]
    fn a_sliced_project_and_one_of_prusa() {
        let gcode = ("Metadata/plate_1.gcode".to_string(), vec![b'x'; 9 << 20]);
        let ours = crate::export::zip(&[gcode.clone(), ("Metadata/project_settings.config".into(), project().into_bytes())]);
        let (r, n) = found(&ours);
        assert_eq!(r.unwrap().print["wall_loops"], "4");
        assert!(n < 1 << 20, "{n}");
        let prusa: String = [("perimeters", "6"), ("temperature", "214")].iter().map(|(k, v)| format!("; {k} = {v}\n")).chain((0..60).map(|i| format!("; key_{i} = 1\n"))).collect();
        assert_eq!(found(&crate::export::zip(&[("Metadata/Slic3r_PE.config".into(), prusa.into_bytes())])).0.unwrap().print["wall_loops"], "6");
        // a model without settings
        assert_eq!(found(&crate::export::zip(&[("3D/3dmodel.model".into(), b"<model/>".to_vec())])).0.unwrap_err()[0], NOTHING[0]);
        // broken anywhere: an answer, and never a crash
        let small = crate::export::zip(&[("Metadata/project_settings.config".into(), project().into_bytes())]);
        for cut in (0..small.len()).step_by(7) { let _ = found(&small[..cut]); }
        for i in (0..small.len()).rev().take(300).chain(0..80) { for by in [0xff, 0x01] { let mut d = small.clone(); d[i] ^= by; let _ = found(&d); } }
    }

    #[test]
    fn packed_and_binary() {
        let packed = |name: &str, text: &str| {
            let d = miniz_oxide::deflate::compress_to_vec(text.as_bytes(), 6);
            let mut z = crate::export::zip(&[(name.into(), d)]);
            // the same file, but said to be packed: in its own head and in the list
            let list = z.windows(4).rposition(|w| w == b"PK\x01\x02").unwrap();
            let size = (text.len() as u32).to_le_bytes();
            z[8] = 8; z[22..26].copy_from_slice(&size); z[list + 10] = 8; z[list + 24..list + 28].copy_from_slice(&size);
            z
        };
        assert_eq!(found(&packed("Metadata/project_settings.config", &project())).0.unwrap().material["nozzle_temperature"], "222");
        let block = |kind: u16, how: u16, text: &str| {
            let d = if how == 0 { text.as_bytes().to_vec() } else { miniz_oxide::deflate::compress_to_vec_zlib(text.as_bytes(), 6) };
            let mut o = [kind.to_le_bytes(), how.to_le_bytes()].concat();
            o.extend((text.len() as u32).to_le_bytes());
            if how > 0 { o.extend((d.len() as u32).to_le_bytes()); }
            o.extend([0, 0]); o.extend(d); o
        };
        let text: String = ["perimeters=7".to_string()].into_iter().chain((0..60).map(|i| format!("key_{i}=1"))).collect::<Vec<_>>().join("\n");
        for how in [0, 1] {
            let d = [&b"GCDE\x01\0\0\0\0\0"[..], &block(0, 0, "Producer=PrusaSlicer 2.9.2"), &block(2, how, &text)].concat();
            let f = found(&d).0.unwrap();
            assert_eq!((f.print["wall_loops"].as_str(), f.program.as_str()), ("7", "PrusaSlicer 2.9.2"));
        }
        let mut odd = [&b"GCDE\x01\0\0\0\0\0"[..], &block(2, 1, &text)].concat();
        odd[12] = 9;
        assert_eq!(found(&odd).0.unwrap_err(), PACKED.map(str::to_string));
    }

    #[test]
    fn what_the_box_says() {
        let f = found(orca().as_bytes()).0.unwrap();
        let change = |k: &str| json!({"key": k, "label": "Wall <loops>", "now": "2", "new": "5"});
        let mut v = view("From \"a\" friend.gcode.3mf", &f, &json!({"print": {"base": "x", "changes": [change("wall_loops")]}, "filament": {"changes": [change("a"), change("b")]}, "refused": ["odd"]}));
        let (title, h) = dialog(&v);
        sound(&h);
        assert_eq!((title.as_str(), t(&v, "name")), ("Settings from a print file", "From \"a\" friend"));
        assert!(h.contains("Print settings: 1 change") && h.contains("Filament settings: 2 changes") && h.contains("Wall &lt;loops&gt;") && h.contains("2 → 5") && h.contains("Fine &lt;b&gt;") && h.contains("Not imported:"), "{h}");
        // only the print is ticked, and the button can be pressed
        assert_eq!(taken(&v), ["print"]);
        assert!(!h.contains("id=\"taken-go\" data-do=\"x:taken:go\" disabled"));
        v["take"]["print"] = json!(false);
        assert!(dialog(&v).1.contains("id=\"taken-go\" data-do=\"x:taken:go\" disabled"));
        v["take"]["filament"] = json!(true);
        assert_eq!(taken(&v), ["filament"]);
        v["name"] = json!("  ");
        assert!(dialog(&v).1.contains("data-do=\"x:taken:go\" disabled"));
        v["done"] = json!(["A <b>"]);
        v["kept"] = json!(false);
        let h = dialog(&v).1;
        sound(&h);
        assert!(h.contains("Saved and chosen: A &lt;b&gt;") && h.contains("does not let the page keep them") && !h.contains("taken-go"));
        let h = dialog(&failed(&NOTHING.map(str::to_string))).1;
        sound(&h);
        assert!(h.contains(NOTHING[0]) && h.contains("x:taken:open") && !h.contains("taken-go"));
        assert_eq!(["a.gcode", "b.GCODE.3MF", "c.bgcode", ".gcode", "ä.g", "plain"].map(name_of), ["a", "b", "c", "", "ä", "plain"].map(str::to_string));
    }
}
