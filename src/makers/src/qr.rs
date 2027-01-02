//! QR codes to scan from a tag, a key ring or a small stand. What is in the code is put together here and nowhere else: a password or an address is in no
//! message, no name and no log.
use crate::{Ask, Made, Part, Result, Say, flat::{rounded, solid}, form::{Field, Kind, Values, plain}, mesh::Mesh};
use qrcodegen::{QrCode, QrCodeEcc};
use solidkit::{Transform, Vec2, make::{FillRule, Path2, Region}, vec2, vec3};

const WHAT: Kind = Kind::Choice(&[("web", "Link"), ("wifi", "Wi-Fi"), ("contact", "Contact"), ("text", "Text")]);
const WEB: &[(&str, &[&str])] = &[("what", &["web"])];
const WIFI: &[(&str, &[&str])] = &[("what", &["wifi"])];
const CONTACT: &[(&str, &[&str])] = &[("what", &["contact"])];
pub static QR: [Field; 25] = [
    Field::new("What it says", "what", "Kind", WHAT, "web"),
    Field::new("What it says", "link", "Address", Kind::Text(600), "").when(WEB),
    Field::new("What it says", "net", "Name of the network", Kind::Secret(64), "").when(WIFI),
    Field::new("What it says", "safe", "Protection", Kind::Choice(&[("WPA", "WPA"), ("WEP", "WEP"), ("nopass", "None")]), "WPA").when(WIFI),
    Field::new("What it says", "word", "Password", Kind::Secret(128), "").when(&[("what", &["wifi"]), ("safe", &["WPA", "WEP"])]),
    Field::new("What it says", "hidden", "The network is hidden", Kind::Switch, "off").when(WIFI).more(),
    Field::new("What it says", "first", "First name", Kind::Secret(60), "").when(CONTACT),
    Field::new("What it says", "last", "Last name", Kind::Secret(60), "").when(CONTACT),
    Field::new("What it says", "phone", "Phone", Kind::Secret(40), "").when(CONTACT),
    Field::new("What it says", "mail", "E-mail", Kind::Secret(100), "").when(CONTACT),
    Field::new("What it says", "firm", "Company", Kind::Secret(80), "").when(CONTACT),
    Field::new("What it says", "site", "Web page", Kind::Secret(200), "").when(CONTACT),
    Field::new("What it says", "words", "Text", Kind::Text(600), "").when(&[("what", &["text"])]),
    Field::new("Shape", "form", "Shape", Kind::Choice(&[("tag", "Plate"), ("key", "Key ring"), ("stand", "Stand")]), "tag"),
    Field::new("Shape", "size", "Size of the code", Kind::Size(15.0, 250.0), "40"),
    Field::new("Shape", "label", "Words below it", Kind::Text(30), ""),
    Field::new("Shape", "base", "Thickness of the plate", Kind::Size(0.8, 10.0), "2").more(),
    Field::new("Shape", "up", "Height of the code", Kind::Size(0.4, 3.0), "0.8").more(),
    Field::new("Shape", "ring", "Hole", Kind::Size(2.0, 12.0), "5").when(&[("form", &["key"])]),
    Field::new("Shape", "play", "Play in the foot", Kind::Size(0.0, 1.0), "0.25").when(&[("form", &["stand"])]).more(),
    Field::new("Colors", "colors", "Two colors by", Kind::Choice(&[("parts", "Two materials"), ("change", "Changing at a height")]), "change").note("A code needs a dark and a light color"),
    Field::new("Colors", "light", "Plate", Kind::Color, "#FFFFFF"),
    Field::new("Colors", "dark", "Code", Kind::Color, "#101010"),
    Field::new("Colors", "sure", "Still read when it is worn", Kind::Choice(&[("L", "A little"), ("M", "Some"), ("Q", "Much"), ("H", "Most")]), "M").note("More makes the squares smaller").more(),
    Field::new("Colors", "fine", "Layer height set with it", Kind::Switch, "off").note("Thin layers, for this object only").more(),
];

/// Characters that mean something in a Wi-Fi code are written with a stroke before them.
fn wifi_text(t: &str) -> String {
    t.chars().flat_map(|c| if matches!(c, '\\' | ';' | ',' | ':' | '"') { vec!['\\', c] } else { vec![c] }).collect()
}
fn card_text(t: &str) -> String {
    t.chars().flat_map(|c| match c { '\\' | ';' | ',' => vec!['\\', c], '\n' => vec!['\\', 'n'], c => vec![c] }).collect()
}

/// What the code says.
pub fn content(v: &Values) -> Result<String> {
    let t = |k: &str| v.text(k).trim();
    match v.text("what") {
        "wifi" => {
            // (a name may begin or end with a space)
            let (net, word, safe) = (v.text("net"), v.text("word"), v.text("safe"));
            if net.is_empty() { return Err(Say::new("Type the name of the network.")) }
            if safe != "nopass" && word.is_empty() { return Err(Say::new("Type the password, or choose that there is none.")) }
            Ok(format!("WIFI:T:{safe};S:{};{}{};", wifi_text(net), if safe == "nopass" { String::new() } else { format!("P:{};", wifi_text(word)) }, if v.on("hidden") { "H:true;" } else { "" }))
        }
        "contact" => {
            let (first, last) = (t("first"), t("last"));
            if first.is_empty() && last.is_empty() && t("firm").is_empty() { return Err(Say::new("Type a name.")) }
            let full = [first, last].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ");
            let mut o = format!("BEGIN:VCARD\nVERSION:3.0\nN:{};{};;;\nFN:{}\n", card_text(last), card_text(first), card_text(if full.is_empty() { t("firm") } else { &full }));
            for (k, name) in [("firm", "ORG"), ("phone", "TEL"), ("mail", "EMAIL"), ("site", "URL")] { if !t(k).is_empty() { o += &format!("{name}:{}\n", card_text(t(k))); } }
            Ok(o + "END:VCARD")
        }
        "text" => if t("words").is_empty() { Err(Say::new("Type a text.")) } else { Ok(t("words").into()) },
        _ => {
            let l = t("link");
            if l.is_empty() { return Err(Say::new("Type a web address.")) }
            // "example.com" alone would be read as plain words
            let scheme = l.split_once(':').is_some_and(|(s, _)| s.starts_with(|c: char| c.is_ascii_alphabetic()) && s != "localhost" && s.chars().all(|c| c.is_ascii_alphanumeric() || "+-".contains(c)));
            Ok(if scheme { l.into() } else { format!("https://{l}") })
        }
    }
}

/// The squares of a code, dark ones true, without a border.
pub fn squares(v: &Values) -> Result<Vec<Vec<bool>>> {
    let e = match v.text("sure") { "L" => QrCodeEcc::Low, "Q" => QrCodeEcc::Quartile, "H" => QrCodeEcc::High, _ => QrCodeEcc::Medium };
    let q = QrCode::encode_text(&content(v)?, e).map_err(|_| Say::new("This is too much for a code. Make it shorter."))?;
    Ok((0..q.size()).map(|y| (0..q.size()).map(|x| q.get_module(x, y)).collect()).collect())
}

/// The outlines of all dark squares together, `one` mm for each, the first row at the top; the lower left corner of the code is at `at`. Where two
/// squares only touch with a corner, both lose a little of it: so they are parts of their own and not one that hangs together in a line without width.
fn outlines(q: &[Vec<bool>], one: f64, at: Vec2) -> Vec<Path2> {
    let n = q.len() as i32;
    let dark = |x: i32, y: i32| x >= 0 && y >= 0 && x < n && y < n && q[(n - 1 - y) as usize][x as usize];
    // the sides between dark and light, with the dark square to their left, by where they begin and the way they go
    let mut sides = std::collections::BTreeMap::new();
    for y in 0..n {
        for x in 0..n {
            if !dark(x, y) { continue }
            for (from, way, beside) in [((x, y), (1, 0), (x, y - 1)), ((x + 1, y), (0, 1), (x + 1, y)), ((x + 1, y + 1), (-1, 0), (x, y + 1)), ((x, y + 1), (0, -1), (x - 1, y))] {
                if !dark(beside.0, beside.1) { sides.insert((from, way), false); }
            }
        }
    }
    let cut = (one * 0.05).min(0.05);
    let mut out = Vec::new();
    let all: Vec<_> = sides.keys().copied().collect();
    for first in all {
        if sides[&first] { continue }
        let mut line: Vec<Vec2> = Vec::new();
        let (mut p, mut d) = first;
        loop {
            sides.insert((p, d), true);
            let to = (p.0 + d.0, p.1 + d.1);
            let (left, right) = ((-d.1, d.0), (d.1, -d.0));
            let at_corner = |o: f64, w: (i32, i32)| at + vec2(f64::from(to.0) * one + f64::from(w.0) * o, f64::from(to.1) * one + f64::from(w.1) * o);
            // around the same square first
            let next = [left, d, right].into_iter().find(|w| sides.contains_key(&(to, *w))).unwrap_or(d);
            if next == left && sides.contains_key(&(to, right)) { line.extend([at_corner(-cut, d), at_corner(cut, left)]) } else if next != d { line.push(at_corner(0.0, d)) }
            (p, d) = (to, next);
            if (p, d) == first { break }
        }
        out.push(Path2::polygon(&line));
    }
    out
}

pub fn code(a: &Ask) -> Result<Made> {
    let (v, letters, printer, job) = (a.values, a.letters, a.printer, a.job);
    let q = squares(v)?;
    let (size, base, up) = (v.number("size"), v.number("base"), v.number("up"));
    let one = size / q.len() as f64;
    // the light border that readers need: four squares
    let edge = 4.0 * one;
    let form = v.text("form");
    let label = v.text("label").trim();
    let words = if label.is_empty() { None } else {
        let l = letters.ok_or(Say::new(crate::NO_LETTERS))?;
        // as high as a seventh of the code, and never wider than the plate
        let (mut high, wide) = (size / 7.0, l.line(label, 10.0).ok_or(Say::new("There are no letters for this text."))?.1);
        high = high.min((size + edge) / (wide / 10.0));
        let (paths, wide) = l.line(label, high).ok_or(Say::new("There are no letters for this text."))?;
        Some((paths, wide, high))
    };
    let below = words.as_ref().map_or(0.0, |w| w.2 + edge * 0.5) + if form == "stand" { 8.0 } else { 0.0 };
    let (x0, y0) = (-size / 2.0 - edge, -edge - below);
    let (x1, mut y1) = (-x0, size + edge);
    let ring = v.number("ring");
    let mut plate = Vec::new();
    if form == "key" {
        // a hole above the code, with as much around it as the plate is safe with
        let c = vec2(0.0, y1 + ring / 2.0);
        y1 += ring + 3.0;
        plate.push(Path2::circle(c, ring / 2.0));
    }
    plate.insert(0, rounded(vec2(x0, y0), vec2(x1, y1), (size * 0.06).clamp(1.0, 6.0)));
    let mut parts = vec![(solid(&Region::new(plate), base, job)?, "Plate", false)];
    if let Some((paths, wide, high)) = words {
        // (letters may overlap within themselves, squares never do: they are pulled up apart)
        let down = -edge * 0.5 - high;
        let mut r = Region::new(paths);
        r.rule = FillRule::NonZero;
        let s = solid(&r, up, job)?.moved(vec3(-wide / 2.0, down, base))?;
        parts.push((s, "Words", true));
    }
    let squares = solid(&Region::new(outlines(&q, one, vec2(-size / 2.0, 0.0))), up, job)?.moved(vec3(0.0, 0.0, base))?;
    parts.push((squares, "Code", true));
    if form == "stand" {
        // a foot with a slot; both print lying flat, and the plate is put in
        let (deep, high, slot) = ((size * 0.35).clamp(18.0, 70.0), 10.0, base + v.number("play"));
        let wide = (x1 - x0) * 0.7;
        let (l, r, floor) = ((deep - slot) / 2.0, (deep + slot) / 2.0, high - 8.0);
        let side = Path2::polygon(&[vec2(0.0, 0.0), vec2(deep, 0.0), vec2(deep, high * 0.5), vec2(r + 2.0, high), vec2(r, high), vec2(r, floor), vec2(l, floor), vec2(l, high), vec2(l - 2.0, high), vec2(0.0, high * 0.5)]);
        let s = solid(&Region::new(vec![side]), wide, job)?;
        // from its side onto its floor: x stays, up becomes up, the length runs along the plate
        let t = Transform { x: vec3(0.0, 1.0, 0.0), y: vec3(0.0, 0.0, 1.0), z: vec3(1.0, 0.0, 0.0), shift: vec3(-wide / 2.0, y0 - 6.0 - deep, 0.0) };
        parts.push((s.transformed(&t)?, "Foot", false));
    }
    let two = v.text("colors") == "parts";
    let (light, black) = (v.color("light"), v.color("dark"));
    let mut made = Made { solid: base + up < 3.5, ..Default::default() };
    for (s, name, is_dark) in parts { made.parts.push(Part { name: name.into(), mesh: Mesh::of(&s), color: Some(if is_dark { black } else { light }), glow: None, drawn: None }) }
    if !two { made.changes.push((base, black)) }
    if v.on("fine") { made.settings.push(("layer_height", plain(printer.nozzle * 0.3, 2))) }
    made.notes.push(Say::new("Each square is %1% wide, %2% of them in a row.").with_length((one * 100.0).round() / 100.0).with(q.len()));
    if one < 2.0 * printer.nozzle { made.notes.push(Say::new("That is small for this nozzle, and the code may not be read. Make it larger, or say less in it.")) }
    let bright = |c: [u8; 3]| 0.299 * f64::from(c[0]) + 0.587 * f64::from(c[1]) + 0.114 * f64::from(c[2]);
    if bright(light) - bright(black) < 90.0 { made.notes.push(Say::new("Phones need a light plate and a dark code. These two colors are too close, or the wrong way round.")) }
    Ok(made)
}
