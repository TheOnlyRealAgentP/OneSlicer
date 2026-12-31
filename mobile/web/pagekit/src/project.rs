//! The colors of a project file. When it is for another printer the engine opens only its models, because the printer and
//! the presets here are the person's own; which color a slot has is worth keeping.
use serde_json::Value;

const SETTINGS: &str = "Metadata/project_settings.config"; // Bambu Studio, OrcaSlicer: JSON
const OLDER: &str = "Metadata/Slic3r_PE.config"; // PrusaSlicer: "; key = value"
/// no settings are longer; what claims to be is not unpacked
const MOST: usize = 8 << 20;

fn number(d: &[u8], at: usize, n: usize) -> Option<usize> {
    Some(d.get(at..at + n)?.iter().rev().fold(0, |v, &b| v << 8 | b as usize))
}

/// One file out of a ZIP, when it is there and sound.
fn entry(d: &[u8], name: &str) -> Option<Vec<u8>> {
    let (method, size, data) = find(d, name)?;
    if size > MOST { return None }
    match method { 0 => Some(data.to_vec()), 8 => miniz_oxide::inflate::decompress_to_vec_with_limit(data, MOST).ok(), _ => None }
}
/// Only its first bytes: a model can be very large, and what it says about itself comes first.
fn head(d: &[u8], name: &str, most: usize) -> Option<Vec<u8>> {
    let (method, _, data) = find(d, name)?;
    match method {
        0 => Some(data[..data.len().min(most)].to_vec()),
        8 => Some(miniz_oxide::inflate::decompress_to_vec_with_limit(data, most).unwrap_or_else(|e| e.output)),
        _ => None,
    }
}
/// Where it lies in the ZIP: how it is packed, its size, and its bytes.
fn find<'a>(d: &'a [u8], name: &str) -> Option<(usize, usize, &'a [u8])> {
    // the list of contents is found from the end; a remark of up to 64 KB may follow it
    let end = (d.len().saturating_sub(22 + 65536)..=d.len().checked_sub(22)?).rev().find(|&i| d[i..].starts_with(b"PK\x05\x06"))?;
    let mut at = number(d, end + 16, 4)?;
    for _ in 0..number(d, end + 10, 2)? {
        if !d.get(at..)?.starts_with(b"PK\x01\x02") { return None }
        let (method, packed, size) = (number(d, at + 10, 2)?, number(d, at + 20, 4)?, number(d, at + 24, 4)?);
        let (n, extra, remark, local) = (number(d, at + 28, 2)?, number(d, at + 30, 2)?, number(d, at + 32, 2)?, number(d, at + 42, 4)?);
        if d.get(at + 46..at + 46 + n)? == name.as_bytes() {
            let from = local + 30 + number(d, local + 26, 2)? + number(d, local + 28, 2)?;
            return Some((method, size, d.get(from..from.checked_add(packed)?)?));
        }
        at += 46 + n + extra + remark;
    }
    None
}

/// What a project says about itself.
#[derive(Debug, Default, PartialEq)]
pub struct Project {
    /// "#RRGGBB" for every slot, empty where it says nothing
    pub colors: Vec<String>,
    /// the model of the printer it was made for
    pub printer: String,
}

/// What a sliced project says about its plates: which filaments they need, among others.
pub fn slice_info(file: &[u8]) -> String {
    entry(file, "Metadata/slice_info.config").map_or(String::new(), |t| String::from_utf8_lossy(&t).into_owned())
}

/// Nothing for a file that holds only models.
pub fn read(file: &[u8]) -> Option<Project> {
    let (list, printer): (Vec<String>, String) = if let Some(t) = entry(file, SETTINGS) {
        let v = serde_json::from_slice::<Value>(&t).unwrap_or_default();
        (v["filament_colour"].as_array().into_iter().flatten().map(|c| c.as_str().unwrap_or("").to_string()).collect(), v["printer_model"].as_str().unwrap_or("").to_string())
    } else {
        let t = entry(file, OLDER)?;
        let t = String::from_utf8_lossy(&t);
        let value = |key: &str| t.lines().find_map(|l| l.strip_prefix("; ")?.strip_prefix(key)?.strip_prefix(" = ")).unwrap_or("").to_string();
        (value("filament_colour").split(';').map(|c| c.trim_matches('"').to_string()).collect(), value("printer_model"))
    };
    Some(Project { colors: colors(list), printer })
}

fn colors(list: Vec<String>) -> Vec<String> {
    // some have a fourth part for how clear it is
    list.into_iter().map(|c| c.get(..7).filter(|c| c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit())).unwrap_or("").to_uppercase()).collect()
}

/// Who made a model and what may be done with it, where a 3MF says so.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct About {
    pub by: String,
    pub license: String,
}
pub fn about(file: &[u8]) -> About {
    let Some(t) = head(file, "3D/3dmodel.model", 256 << 10) else { return About::default() };
    let t = String::from_utf8_lossy(&t);
    let t = t.split("<resources").next().unwrap_or(&t);
    // <metadata name="Designer">somebody</metadata>
    let said = |names: &[&str]| names.iter().find_map(|n| t.split("<metadata ").skip(1).find_map(|m| {
        let (tag, rest) = m.split_once('>')?;
        let name = tag.split("name=\"").nth(1)?.split('"').next()?;
        (name.eq_ignore_ascii_case(n) && !tag.ends_with('/')).then(|| plain(rest.split("</metadata").next().unwrap_or("")))
    }).filter(|v| !v.is_empty())).unwrap_or_default();
    About { by: said(&["Designer", "Author"]), license: said(&["License", "LicenseTerms", "Copyright"]) }
}
/// The text of an XML element, on one line and not longer than a line.
fn plain(t: &str) -> String {
    let mut t = t.to_string();
    // some write HTML into it, so the signs are written twice
    for _ in 0..2 { for (a, b) in [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&apos;", "'"), ("&#39;", "'"), ("&amp;", "&")] { t = t.replace(a, b); } }
    let t: String = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() > 80 { t.chars().take(78).chain(['\u{2026}']).collect() } else { t }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// a ZIP with these files, packed or not, with a remark at its end
    fn zip(files: &[(&str, &[u8], bool)]) -> Vec<u8> {
        let (mut out, mut list) = (vec![], vec![]);
        for (name, data, pack) in files {
            let body = if *pack { miniz_oxide::deflate::compress_to_vec(data, 6) } else { data.to_vec() };
            let at = out.len() as u32;
            let mut head = vec![20u8, 0, 0, 0, if *pack { 8 } else { 0 }, 0, 0, 0, 0, 0, 0, 0, 0, 0];
            for v in [body.len(), data.len()] { head.extend((v as u32).to_le_bytes()); }
            head.extend((name.len() as u16).to_le_bytes());
            head.extend([0, 0]);
            out.extend(b"PK\x03\x04");
            out.extend(&head);
            out.extend(name.as_bytes());
            out.extend(&body);
            list.extend(b"PK\x01\x02\x14\x00");
            list.extend(&head);
            list.extend([0; 10]);
            list.extend(at.to_le_bytes());
            list.extend(name.as_bytes());
        }
        let at = out.len() as u32;
        out.extend(&list);
        out.extend(b"PK\x05\x06\0\0\0\0");
        for _ in 0..2 { out.extend((files.len() as u16).to_le_bytes()); }
        out.extend((list.len() as u32).to_le_bytes());
        out.extend(at.to_le_bytes());
        out.extend([6, 0]);
        out.extend(b"remark");
        out
    }

    #[test]
    fn colors_of_both_kinds_of_projects() {
        let json = br##"{"filament_colour": ["#ff0000", "#00FF0080", "white"], "printer_model": "Bambu Lab A1"}"##;
        for pack in [true, false] {
            assert_eq!(read(&zip(&[("3D/3dmodel.model", b"<model/>", true), (SETTINGS, json, pack)])).unwrap(), Project { colors: ["#FF0000", "#00FF00", ""].map(String::from).to_vec(), printer: "Bambu Lab A1".into() });
        }
        let old = read(&zip(&[(OLDER, b"; a = 1\n; filament_colour = #112233;\"#445566\"\n; printer_model = MK4\n", true)])).unwrap();
        assert_eq!((old.colors, old.printer.as_str()), (vec!["#112233".to_string(), "#445566".into()], "MK4"));
        assert_eq!(read(&zip(&[("3D/3dmodel.model", b"<model/>", true)])), None);
    }

    #[test]
    fn who_made_it() {
        let model = |m: &str| zip(&[("3D/3dmodel.model", format!("<?xml version=\"1.0\"?><model>{m}<resources>{}</resources></model>", "<vertex/>".repeat(90000)).as_bytes(), true)]);
        let a = about(&model("<metadata name=\"Title\">Clip</metadata>\n <metadata name=\"Designer\">Ann &amp;amp; Bo</metadata><metadata name=\"License\" preserve=\"1\">BY-NC\n 4.0</metadata>"));
        assert_eq!((a.by.as_str(), a.license.as_str()), ("Ann & Bo", "BY-NC 4.0"));
        assert_eq!(about(&model("<metadata name=\"Designer\"></metadata><metadata name=\"Copyright\">me</metadata>")), About { by: "".into(), license: "me".into() });
        assert_eq!(about(&model("<metadata name=\"Designer\"/>")), About::default());
        assert_eq!(about(&model(&format!("<metadata name=\"Designer\">{}</metadata>", "x".repeat(999)))).by.chars().count(), 79);
        assert_eq!(about(b"no"), About::default());
        let good = model("<metadata name=\"Designer\">A</metadata>");
        for n in (0..good.len()).step_by(7) { let _ = about(&good[..n]); let mut b = good.clone(); b[n] ^= 0x55; let _ = about(&b); }
    }

    #[test]
    fn broken_files_say_nothing() {
        let good = zip(&[(SETTINGS, br##"{"filament_colour": ["#ff0000"]}"##, true)]);
        assert_eq!(read(&good).unwrap().colors.len(), 1);
        for n in 0..good.len() { let _ = read(&good[..n]); }
        for n in 0..good.len() { for x in [0, 0x7f, 0xff] { let mut b = good.clone(); b[n] = x; let _ = read(&b); } }
        for other in [&b""[..], b"solid x", &[0xff; 100], &zip(&[(SETTINGS, b"[1,2", true)]), &zip(&[(SETTINGS, br#"{"filament_colour": 3}"#, false)])] { assert!(read(other).is_none_or(|p| p.colors.is_empty())); }
    }
}
