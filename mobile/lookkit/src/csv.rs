//! Spools and prints as tables for other programs, and spools out of tables: our own, Spoolman's, or one somebody wrote.
use crate::{cost::Local, days, prints::{self, History}, spools::{self, Spool, Stock}};

/// A text that begins like a formula would be worked out by a spreadsheet; it is written with a sign before it, which is taken off again.
fn cell(t: &str, sep: char) -> String {
    let t = if t.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{t}") } else { t.to_string() };
    if t.contains([sep, '"', '\n', '\r']) { format!("\"{}\"", t.replace('"', "\"\"")) } else { t }
}
fn line(c: &[String], sep: char) -> String { c.iter().map(|t| cell(t, sep)).collect::<Vec<_>>().join(&sep.to_string()) + "\r\n" }
fn plain(v: f64, l: Local) -> String { l.short(v, 2).replace(['\u{202F}', '’'], "").replace(if l.point() == ',' { '.' } else { ',' }, "") }

const HEAD: [&str; 18] = ["Number", "Brand", "Material", "Name", "Color", "Name of the color", "Price", "Currency", "New, g", "Left, g", "Empty spool, g", "Opened", "Dried", "Note", "Used up", "Preset", "Spoolman", "Id"];

pub fn spools(s: &Stock, l: Local, code: &str) -> String {
    let sep = if l.point() == ',' { ';' } else { ',' }; let n = |v: f64| plain(v, l); let o = |v: Option<f64>| v.map(n).unwrap_or_default();
    let mut t = String::from("\u{feff}"); t += &line(&HEAD.map(str::to_string), sep);
    for x in &s.spools { t += &line(&[x.number.to_string(), x.brand.clone(), x.kind.clone(), x.name.clone(), x.color.clone(), x.color_name.clone(), o(x.price), if x.price.is_none() { String::new() } else if x.currency.is_empty() { code.into() } else { x.currency.clone() }, n(x.full), n(x.left), o(x.empty), x.opened.clone(), x.dried.clone(), x.note.clone(), if x.gone { "yes".into() } else { String::new() }, x.preset.clone(), x.spoolman.map(|v| v.to_string()).unwrap_or_default(), x.id.clone()], sep) }
    t
}
pub fn prints(h: &History, l: Local) -> String {
    let sep = if l.point() == ',' { ';' } else { ',' }; let mut t = String::from("\u{feff}");
    t += &line(&["Date", "Time", "Name", "Printer", "Nozzle", "Hours", "Filament, g", "Materials", "Cost", "Currency", "How it went", "Why", "Printed, %", "Note"].map(str::to_string), sep);
    for p in &h.prints {
        let s = (p.at + i64::from(p.tz) * 60).rem_euclid(86_400);
        t += &line(&[days::text(days::day_of(p.at, p.tz)), format!("{:02}:{:02}", s / 3600, s % 3600 / 60), p.name.clone(), p.printer.clone(), p.nozzle.clone(), plain(p.time / 3600.0, l), plain(p.grams(), l), { let mut k: Vec<&str> = p.used.iter().map(|u| u.kind.as_str()).collect(); k.dedup(); k.join(" + ") }, p.cost.map(|c| plain(c, l)).unwrap_or_default(), p.currency.clone(), p.state.id().replace("unknown", "not said"), prints::REASONS.iter().find(|r| r.0 == p.reason).map(|r| r.1.to_string()).unwrap_or_default(), p.part.map(|x| plain(x * 100.0, l)).unwrap_or_default(), p.note.clone()], sep);
    }
    t
}

/// The cells of a table; the separator is the one the first line has most of.
fn cells(text: &str) -> Vec<Vec<String>> {
    let first = text.lines().next().unwrap_or(""); let sep = [';', '\t', ','].into_iter().max_by_key(|c| first.matches(*c).count()).unwrap_or(',');
    let (mut rows, mut row, mut c, mut quoted) = (Vec::new(), Vec::new(), String::new(), false); let mut it = text.chars().peekable();
    while let Some(x) = it.next() { match x {
        '"' if quoted && it.peek() == Some(&'"') => { c.push('"'); it.next(); } '"' if quoted => quoted = false, '"' if c.trim().is_empty() => { quoted = true; c.clear() }
        x if x == sep && !quoted => row.push(std::mem::take(&mut c)), '\r' if !quoted => {} '\n' if !quoted => { row.push(std::mem::take(&mut c)); rows.push(std::mem::take(&mut row)) } x => c.push(x),
    } }
    if !c.is_empty() || !row.is_empty() { row.push(c); rows.push(row) }
    rows.retain(|r| r.iter().any(|c| !c.trim().is_empty())); rows
}

/// Which column says what: our own words, Spoolman's, and what people call it.
fn column(t: &str) -> &'static str {
    let t = t.trim().trim_start_matches('\'').to_lowercase().replace(['_', '.'], " "); let t = t.split([',', '(', '[']).next().unwrap_or("").trim().to_string();
    match t.as_str() {
        "number" | "nr" | "no" | "#" | "label" => "number", "id" => "id", "brand" | "maker" | "manufacturer" | "vendor" | "filament vendor name" => "brand", "material" | "type" | "kind" | "filament material" => "kind", "name" | "filament" | "product" | "filament name" => "name",
        "color" | "colour" | "hex" | "color hex" | "filament color hex" => "color", "name of the color" | "color name" | "colour name" => "color_name", "price" | "cost" | "paid" | "filament price" => "price", "currency" => "currency", "new" | "weight" | "full" | "initial weight" | "filament weight" | "net weight" => "full",
        "left" | "remaining" | "remaining weight" | "rest" => "left", "used weight" | "used" => "used", "empty spool" | "spool weight" | "tare" | "filament spool weight" => "empty", "opened" | "first used" => "opened", "dried" => "dried", "note" | "notes" | "comment" => "note", "used up" | "archived" => "gone", "preset" => "preset", "spoolman" => "spoolman", "filament density" | "density" => "density", "filament diameter" | "diameter" => "diameter", _ => "",
    }
}

pub fn read(text: &str, l: Local, code: &str) -> Result<Vec<Spool>, String> {
    let rows = cells(text.trim_start_matches('\u{feff}')); let Some(head) = rows.first() else { return Err("There is nothing in this file.".into()) };
    let cols: Vec<&str> = head.iter().map(|c| column(c)).collect();
    if !cols.contains(&"brand") && !cols.contains(&"kind") && !cols.contains(&"name") { return Err("The first line has to name the columns, for example: Brand, Material, Name, Color, New, Left, Price.".into()) }
    if rows.len() > 20_001 { return Err("That are more than 20,000 lines.".into()) }
    // Spoolman's own file has an id of its own for each spool
    let theirs = head.iter().any(|c| c.trim().starts_with("filament."));
    let mut out = Vec::new();
    for r in &rows[1..] {
        let mut s = Spool { currency: String::new(), ..Spool::default() }; let (mut left, mut used) = (None, None);
        for (k, c) in cols.iter().zip(r) {
            let c = c.trim(); let c = if c.starts_with('\'') && c[1..].starts_with(['=', '+', '-', '@']) { &c[1..] } else { c }; if c.is_empty() { continue }
            let n = || l.read(c);
            match *k {
                "brand" => s.brand = c.into(), "kind" => s.kind = c.into(), "name" => s.name = c.into(), "color_name" => s.color_name = c.into(), "note" => s.note = c.into(), "preset" => s.preset = c.into(), "currency" => s.currency = c.to_uppercase(),
                "color" => if spools::color(c).is_some() { s.color = format!("#{}", &c.trim_start_matches('#')[..6]) } else { s.color_name = c.into(); s.color = by_word(c).into() },
                "price" => s.price = n(), "full" => s.full = n().unwrap_or(0.0), "left" => left = n(), "used" => used = n(), "empty" => s.empty = n(), "density" => s.density = n(), "diameter" => s.diameter = n(),
                "opened" => s.opened = c.chars().take(10).collect(), "dried" => s.dried = c.chars().take(10).collect(), "gone" => s.gone = matches!(c.to_lowercase().as_str(), "yes" | "true" | "1" | "x"), "spoolman" => s.spoolman = c.parse().ok(),
                "id" => if theirs { s.spoolman = c.parse().ok() } else { s.id = c.into() }, _ => {}
            }
        }
        if s.brand.is_empty() && s.kind.is_empty() && s.name.is_empty() { continue }
        if s.full <= 0.0 { s.full = left.unwrap_or(0.0).max(1000.0) } s.left = left.or(used.map(|u| s.full - u)).unwrap_or(s.full); if s.price.is_some() && s.currency.is_empty() { s.currency = code.into() }
        out.push(s)
    }
    if out.is_empty() { Err("There is no spool in this table.".into()) } else { Ok(out) }
}
fn by_word(t: &str) -> &'static str { let t = t.to_lowercase(); for (w, c) in [("white", "#FFFFFF"), ("black", "#101010"), ("gray", "#808080"), ("grey", "#808080"), ("silver", "#C0C0C0"), ("red", "#D32F2F"), ("orange", "#F57C00"), ("yellow", "#FBC02D"), ("gold", "#D4AF37"), ("green", "#388E3C"), ("teal", "#00897B"), ("blue", "#1976D2"), ("purple", "#7B1FA2"), ("violet", "#7B1FA2"), ("pink", "#EC407A"), ("brown", "#6D4C41"), ("beige", "#D7CCB0")] { if t.contains(w) { return c } } "#808080" }

#[cfg(test)]
mod tests {
    use super::*;
    fn l(tag: &str) -> Local { Local::of(tag) }
    #[test]
    fn two_thousand_lines_with_broken_ones() {
        let mut t = String::from("Brand,Material,Name,Color,New,Left,Price,Opened\r\n"); let mut good = 0;
        for i in 0..2000 { t += &match i % 10 {
            0 => ",,,,,,,\r\n".into(),                                      // nothing in it
            1 => "\r\n".into(), 2 => format!("Short{i}\r\n"),                // fewer cells than the head
            3 => format!("Long{i},PLA,x,#112233,1000,500,20,2026-01-01,and,more,of,it\r\n"),
            4 => format!("Odd{i},PLA,x,#GGGGGG,a lot,-5,cheap,30.02.2026\r\n"),   // no value is one
            5 => format!("\"Quoted, \"\"{i}\"\"\",PETG,\"two\nlines\",red,750,750,1e999,2026-02-28\r\n"),
            6 => format!("Big{i},PLA,x,#112233,99999999999,1e300,1e300,\r\n"), _ => format!("Inland,PLA,PLA+,#D32F2F,1000,{},17.99,2026-12-31\r\n", i % 1000),
        }; if i % 10 > 1 { good += 1 } }
        let start = std::time::Instant::now(); let r = read(&t, l("en-US"), "USD").unwrap(); assert!(start.elapsed().as_millis() < 2000, "{:?}", start.elapsed()); assert_eq!(r.len(), good);
        let find = |b: &str| r.iter().find(|s| s.brand.starts_with(b)).unwrap(); let odd = find("Odd"); assert_eq!((odd.full, odd.price, odd.color.as_str(), odd.color_name.as_str()), (1000.0, None, "#808080", "#GGGGGG")); let q = find("Quoted"); assert_eq!((q.brand.as_str(), q.name.as_str(), q.color.as_str(), q.left), ("Quoted, \"5\"", "two\nlines", "#D32F2F", 750.0));
        // all of it goes into a stock that can be written and read again
        let mut s = Stock::default(); for x in r { s.add(x, 1, 1, 1); } assert_eq!(Stock::read(&s.write()).unwrap().spools.len(), good); assert!(s.spools.iter().all(|x| x.left <= x.full && x.full <= 100_000.0 && x.price.is_none_or(|p| p <= 1e8)));
        // cut off in the middle of a cell, and what is no table at all
        for n in [1, 60, 200, t.len() / 3, t.len() / 2 + 7] { let mut n = n; while !t.is_char_boundary(n) { n += 1 } let _ = read(&t[..n], l("de-DE"), "EUR"); } for bad in ["\u{0}\u{1}\u{2}", "\"", "\"\"\"", ";;;;\n;;;;", "PK\u{3}\u{4}", "<html><body>Brand</body></html>"] { assert!(read(bad, l("en-US"), "USD").is_err(), "{bad:?}") }
        assert!(read(&format!("Brand\n{}", "x\n".repeat(20_001)), l("en-US"), "USD").unwrap_err().contains("20,000"));
    }
    #[test]
    fn numbers_and_separators_of_other_countries() {
        let t = "Marke;Material;Brand;Left;Price\nx;PETG;Prusament;732,5;1.249,90\n"; let r = read(t, l("de-DE"), "EUR").unwrap(); assert_eq!((r[0].brand.as_str(), r[0].left, r[0].price, r[0].currency.as_str()), ("Prusament", 732.5, Some(1249.9), "EUR")); assert_eq!(read("Brand\tLeft\nA\t5\n", l("en-US"), "USD").unwrap()[0].left, 5.0);
    }
}
