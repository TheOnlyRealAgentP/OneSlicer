//! Every setting of the engine as a list of rows, for Pro: the pages of the desktop's settings (settings_layout.json, made by
//! tools/gen_settings_layout.py) with the engine's descriptions (`config.schema`) and its values and rules of now (`config.get`). Which fields
//! there are, what may be typed and what is off stays the engine's; here is only how a line becomes a row. The same as `ProSettings.kt`.
use crate::words::number;
use serde_json::{Map, Value};

pub const TABS: [(&str, &str); 3] = [("print", "Print"), ("filament", "Material"), ("printer", "Printer")];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Number,
    Switch,
    Choice,
    Color,
    Text,
    /// print code and other long texts: edited in a window of its own
    Code,
    /// has a window of its own in the program (the shape of the plate); shown, not changed here
    Own,
}

#[derive(Clone, Debug)]
pub struct Row {
    pub key: String,
    /// which element of the setting is shown, and what to say to the engine: -1 for the whole
    pub at: usize,
    pub index: i64,
    pub page: String,
    pub group: String,
    pub name: String,
    pub help: String,
    pub unit: String,
    pub kind: Kind,
    /// in the engine's words
    pub value: String,
    /// (what the person reads, the engine's word)
    pub options: Vec<(String, String)>,
    pub changed: bool,
    pub enabled: bool,
    /// not shown now, and why; the search still finds it
    pub hidden: Option<String>,
    pub why: Option<String>,
    /// may be left to somebody else (a material's own retraction); true: it is
    pub none: Option<bool>,
    /// the value in effect while the material has none of its own, and whether it comes from the print settings instead of the printer
    pub instead: String,
    pub by_print: bool,
    /// also takes a percentage
    pub free: bool,
}

/// What the rows are made from. Everything is the engine's own JSON.
#[derive(Clone, Copy)]
pub struct From<'a> {
    pub layout: &'a Value,
    pub schema: &'a Value,
    pub lists: &'a Value,
    /// `config.get` of this tab
    pub conf: &'a Value,
    /// the nozzle whose values a printer with several shows
    pub nozzle: usize,
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or("")
}
pub(crate) fn first<'a>(a: &'a str, b: &'a str) -> &'a str {
    if a.is_empty() { b } else { a }
}

impl From<'_> {
    fn value(&self, key: &str, at: usize) -> Option<String> {
        match &self.conf["values"][key] {
            Value::Null => None,
            Value::Array(a) => Some(a.get(at.min(a.len().saturating_sub(1))).map_or(String::new(), plain)),
            v => Some(plain(v)),
        }
    }
    /// "key#1" says it of one element, "key" of all
    fn said<'b>(&'b self, what: &str, key: &str, at: usize) -> &'b Value {
        let m = &self.conf[what];
        let one = &m[format!("{key}#{at}").as_str()];
        if one.is_null() { &m[key] } else { one }
    }
    fn listed(&self, what: &str, key: &str, at: usize) -> bool {
        let one = format!("{key}#{at}");
        self.conf[what].as_array().is_some_and(|l| l.iter().any(|k| k == key || k == one.as_str()))
    }
    fn describe(&self, o: &Value, key: &str) -> Value {
        let own = &self.layout["custom_defs"][key];
        if let Some(d) = o["custom_def"].as_object().filter(|d| !d.is_empty()) {
            let mut d: Map<String, Value> = d.clone();
            for (k, v) in own.as_object().into_iter().flatten() { d.insert(k.clone(), v.clone()); }
            return Value::Object(d);
        }
        let s = &self.schema[key];
        if s.is_null() { own.clone() } else { s.clone() }
    }

    /// All rows of the tab in the order of the pages, hidden ones too: a row keeps its number as long as the page is open.
    pub fn rows(&self, tab: &str) -> Vec<Row> {
        let mut out = vec![];
        let flavor = self.value("gcode_flavor", 0).unwrap_or_default();
        let marlin = ["marlin", "marlin2", "klipper", "reprapfirmware", "repetier"].contains(&flavor.as_str());
        for p in self.layout[tab].as_array().into_iter().flatten() {
            let gone = (p["marlin_only"] == true && !marlin).then_some("This printer's firmware does not have it.");
            let page = text(p, "title");
            for g in p["groups"].as_array().into_iter().flatten() {
                let group = first(text(g, "title"), page);
                for l in g["lines"].as_array().into_iter().flatten() { self.line(tab, page, group, gone, l, &mut out); }
            }
        }
        out
    }

    fn line(&self, tab: &str, page: &str, group: &str, gone: Option<&str>, l: &Value, out: &mut Vec<Row>) {
        if let Some(list) = l["expand"].as_str() {
            // a list only the engine knows
            for k in self.lists[list].as_array().into_iter().flatten() {
                for t in l["template"].as_array().into_iter().flatten() { let mut t = t.clone(); t["option"] = k.clone(); self.line(tab, page, group, gone, &t, out); }
            }
        } else if let Some(key) = l["custom"].as_str() {
            let d = self.describe(l, key);
            if key.starts_with("widget:") || text(&d, "type") == "app_bool" { return }
            let hidden = gone.map(str::to_string).or_else(|| (self.said("visible", key, 0) == false).then(|| self.why(key, 0)));
            out.push(Row { key: key.into(), at: 0, index: -1, page: page.into(), group: group.into(), name: first(text(l, "label"), first(text(&d, "label"), key)).into(), help: text(&d, "tooltip").into(), unit: String::new(), kind: Kind::Own,
                value: self.value(key, 0).unwrap_or_default(), options: vec![], changed: self.listed("dirty", key, 0), enabled: true, hidden, why: None, none: None, instead: String::new(), by_print: false, free: false });
        } else if let Some(list) = l["options"].as_array() {
            let shared = first(text(l, "tooltip"), l["tooltip_of"].as_str().map_or("", |k| text(&self.schema[k], "tooltip")));
            for o in list { self.option(tab, page, group, gone, o, text(o, "key"), Some((text(l, "label"), shared, list.len())), false, out); }
        } else if let Some(key) = l["option"].as_str() {
            self.option(tab, page, group, gone, l, key, None, l["override"] == true, out);
        }
    }

    fn why(&self, key: &str, at: usize) -> String {
        first(self.said("why", key, at).as_str().unwrap_or(""), "Another setting hides it.").to_string()
    }

    /// `line`: the label, the help and the number of settings of a line that holds several
    #[allow(clippy::too_many_arguments)]
    fn option(&self, tab: &str, page: &str, group: &str, gone: Option<&str>, o: &Value, key: &str, line: Option<(&str, &str, usize)>, own: bool, out: &mut Vec<Row>) {
        let d = self.describe(o, key);
        if d.is_null() { return }
        let raw = &self.conf["values"][key];
        if raw.is_null() && o["custom_def"].is_null() && self.layout["custom_defs"][key].is_null() { return }
        let at = match o["idx"].as_str().or(o["idx"].as_i64().map(|_| "")) { None => 0, Some("extruder_idx") => if tab == "printer" { self.nozzle } else { 0 }, Some(t) => t.parse().unwrap_or(o["idx"].as_u64().unwrap_or(0) as usize) };
        let say = |k: &str| first(o[k].as_str().unwrap_or(""), d[k].as_str().unwrap_or("")).to_string();
        let flag = |k: &str| o[k] == true || d[k] == true;
        let (kind_, gui, vector) = (text(&d, "type"), text(&d, "gui_type"), raw.is_array());
        let value = self.value(key, at).unwrap_or_else(|| text(&d, "default").to_string());
        let points = ["points", "point", "point3", "points_groups"].contains(&kind_);
        let whole = points && vector && o["idx"].is_null();
        let options: Vec<(String, String)> = if kind_ == "enum" || kind_ == "enums" {
            let (words, labels) = (d["enum_values"].as_array().cloned().unwrap_or_default(), &d["enum_labels"]);
            let may = self.conf["enums"][key].as_array();
            words.iter().enumerate().filter(|(_, w)| may.is_none_or(|m| m.contains(w)) || **w == value.as_str()).map(|(i, w)| (first(labels[i].as_str().unwrap_or(""), w.as_str().unwrap_or("")).to_string(), w.as_str().unwrap_or("").to_string())).collect()
        } else { vec![] };
        let string = kind_ == "string" || kind_ == "strings";
        let kind = if gui.starts_with("plugin") { Kind::Own }
            else if kind_ == "bool" || kind_ == "bools" { Kind::Switch }
            else if !options.is_empty() { Kind::Choice }
            else if gui == "color" || key.ends_with("_colour") || key.ends_with("_color") { Kind::Color }
            else if string && (flag("is_code") || flag("multiline")) { Kind::Code }
            else if points || string { Kind::Text }
            else { Kind::Number };
        // the name: its own, or that of the line it shares
        let label = first(o["label"].as_str().unwrap_or(""), first(self.conf["labels"][key].as_str().unwrap_or(""), first(text(&d, "label"), first(text(&d, "full_label"), key))));
        let name = match line {
            Some((l, _, n)) if n > 1 && !l.is_empty() && l != label => format!("{l}, {}", small(label)),
            Some((l, _, n)) if n > 1 || l.is_empty() => first(label, l).to_string(),
            Some((l, _, _)) => l.to_string(),
            None => label.to_string(),
        };
        let help = match line { Some((_, h, 1)) if !h.is_empty() => h.to_string(), Some((_, h, _)) => first(&say("tooltip"), h).to_string(), None => say("tooltip") };
        let help = self.said("notes", key, at).as_str().map_or(help.clone(), |n| format!("{help}\n{n}"));
        let unit = say("sidetext").trim().to_string();
        let hidden = gone.map(str::to_string).or_else(|| (self.said("visible", key, at) == false).then(|| self.why(key, at)));
        let enabled = self.said("enabled", key, at) != false && !flag("readonly");
        out.push(Row {
            key: key.into(), at, index: if vector && !whole { at as i64 } else { -1 }, page: page.into(), group: group.into(), name: clean(&name), help: clean(&help),
            // "mm or %": the unit of what is typed now
            unit: if value.ends_with('%') { String::new() } else { unit.trim_end_matches(" or %").to_string() }, free: unit.contains(" or "), kind,
            value: if kind == Kind::Switch { if value == "1" || value == "true" { "1".into() } else { "0".into() } } else if whole { raw.as_array().map_or(String::new(), |a| a.iter().map(plain).collect::<Vec<_>>().join(", ")) } else { value.clone() },
            options, changed: self.listed("dirty", key, at), enabled, why: (!enabled && hidden.is_none()).then(|| self.said("why", key, at).as_str().unwrap_or("").to_string()).filter(|w| !w.is_empty()), hidden,
            none: own.then(|| value == "nil" || raw.is_null()),
            instead: text(&self.conf["otherwise"], key).to_string(), by_print: self.conf["otherwise_print"].as_array().is_some_and(|l| l.iter().any(|k| k == key)),
        });
    }
}

fn plain(v: &Value) -> String {
    match v { Value::String(s) => s.clone(), Value::Null => String::new(), v => v.to_string() }
}
/// "Top surface" in the middle of a name: "top surface", but "PLA" stays
fn small(t: &str) -> String {
    let mut c = t.chars();
    match (c.next(), c.clone().next()) { (Some(a), Some(b)) if b.is_lowercase() => a.to_lowercase().collect::<String>() + c.as_str(), _ => t.into() }
}
fn clean(t: &str) -> String {
    t.trim().trim_end_matches(':').to_string()
}

/// The pages of a tab that show something now, in their order.
pub fn pages(rows: &[Row]) -> Vec<&str> {
    let mut p: Vec<&str> = vec![];
    for r in rows.iter().filter(|r| r.hidden.is_none()) { if p.last() != Some(&r.page.as_str()) && !p.contains(&r.page.as_str()) { p.push(&r.page); } }
    p
}

/// What was typed, as the engine wants it; nothing when it is no such value.
pub fn typed(r: &Row, t: &str) -> Option<String> {
    let t = t.trim().replace('\u{2212}', "-");
    match r.kind {
        Kind::Number => {
            let t = t.replace(',', ".").replace(' ', "");
            let t = t.strip_suffix(r.unit.as_str()).unwrap_or(&t);
            let (n, percent) = t.strip_suffix('%').map_or((t, false), |n| (n, true));
            let v: f64 = n.parse().ok().filter(|v: &f64| v.is_finite())?;
            // the engine writes a percentage with its sign: "15" typed over "15%" means percent
            let sign = percent || (r.value.ends_with('%') && !r.free);
            (!percent || r.free || r.value.ends_with('%') || r.unit == "%").then(|| format!("{}{}", number(v, 6), if sign { "%" } else { "" }))
        }
        Kind::Choice => r.options.iter().find(|o| o.1 == t || o.0 == t).map(|o| o.1.clone()),
        Kind::Switch => Some(if t == "1" || t == "true" { "1".into() } else { "0".into() }),
        _ => Some(t),
    }
}

/// "0.2" and "0.20" are the same value.
pub fn same(a: &str, b: &str) -> bool {
    a == b || matches!((a.trim_end_matches('%').parse::<f64>(), b.trim_end_matches('%').parse::<f64>()), (Ok(x), Ok(y)) if a.ends_with('%') == b.ends_with('%') && (x - y).abs() < 1e-9)
}

/// Which presets the slots get on another printer: (slot, name) for those that have to change. `kinds`: what they held, `now`: what the engine put
/// there (any that fits), `list`: what fits, `usual`: what the maker suggests. Each slot keeps its kind of material: the maker's suggestion of that
/// kind comes first, then a plain one. What this printer has nothing of becomes what the first slot has.
pub fn same_kinds(kinds: &[String], now: &[Value], list: &[Value], usual: &[String]) -> Vec<(usize, String)> {
    let of = |kind: &str| -> Option<String> {
        let l: Vec<&Value> = list.iter().filter(|m| text(m, "filament_type") == kind).collect();
        usual.iter().find(|u| l.iter().any(|m| text(m, "name") == *u)).cloned().or_else(|| l.iter().find(|m| text(m, "filament_vendor") == "Generic").or(l.first()).map(|m| text(m, "name").to_string()))
    };
    let mut out = vec![];
    let mut first = String::new();
    for (i, f) in now.iter().enumerate() {
        let kind = kinds.get(i).map_or("", String::as_str);
        let to = if !kind.is_empty() && text(f, "type") == kind { text(f, "name").to_string() }
            else { of(kind).filter(|_| !kind.is_empty()).unwrap_or_else(|| if i == 0 { of("PLA").unwrap_or_else(|| text(f, "name").into()) } else { first.clone() }) };
        if i == 0 { first = to.clone(); }
        if to != text(f, "name") { out.push((i, to)); }
    }
    out
}

/// The names of the materials that can be printed on this printer, and those its maker suggests, out of the setup wizard's data ("name({json})").
/// "models" is a list like "[Bambu Lab A1++0.4][…]"; an empty one fits every printer.
pub fn materials_for(script: &str, model: &str) -> (Vec<String>, Vec<String>) {
    let Some(j) = script.find('{').and_then(|a| script.rfind('}').map(|b| &script[a..=b])).and_then(|t| serde_json::from_str::<Value>(t).ok()) else { return Default::default() };
    let here = format!("[{model}++");
    let r = &j["response"];
    let fit = r["filament"].as_object().into_iter().flatten().filter(|(_, f)| f["models"].as_str().is_some_and(|m| m.is_empty() || m.contains(&here))).map(|(n, _)| n.clone()).collect();
    let usual = r["model"].as_array().into_iter().flatten().find(|m| m["model"] == model).map_or(vec![], |m| text(m, "materials").split(';').map(|t| t.trim().trim_matches('"').to_string()).filter(|t| !t.is_empty()).collect());
    (fit, usual)
}

/// The person's own presets out of the engine's files: {"process/My.json": text} -> [{at, kind, name, path, mark}], by kind and name. The mark is
/// another one when what is in the file has changed.
pub fn own(files: &Value) -> Vec<Value> {
    let mut l: Vec<(usize, String, String)> = files.as_object().into_iter().flatten().filter_map(|(path, t)| {
        let kind = ["process", "filament", "machine"].iter().position(|k| path.strip_prefix(k).is_some_and(|r| r.starts_with('/')))?;
        let j: Value = serde_json::from_str(t.as_str().filter(|_| path.ends_with(".json"))?).ok()?;
        Some((kind, j["name"].as_str().filter(|n| !n.is_empty())?.to_string(), path.clone()))
    }).collect();
    l.sort_by(|a, b| (a.0, a.1.to_lowercase()).cmp(&(b.0, b.1.to_lowercase())));
    l.into_iter().enumerate().map(|(i, (k, name, path))| serde_json::json!({"at": i, "kind": TABS[k].0, "name": name, "path": path, "mark": crate::preset_files::mark(files[&path].as_str().unwrap_or(""))})).collect()
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use serde_json::json;

    /// what the engine said for a Bambu Lab A1, packed (tests/data, made by test/data.mjs)
    pub fn real() -> Value {
        serde_json::from_slice(&unpack(include_bytes!("../tests/data/engine.json.gz"))).unwrap()
    }
    #[test]
    fn slots_on_another_printer() {
        let kinds = ["PLA", "PETG", "PLA", "PVA", "PETG"].map(String::from);
        let f = |n: &str, t: &str| json!({"name": n, "type": t});
        let now = [f("My PLA", "PLA"), f("Odd ABS", "ABS"), f("Odd ABS", "ABS"), f("Odd ABS", "ABS"), f("X PETG", "PETG")];
        let list = [("Odd ABS", "ABS", "Odd"), ("A PETG", "PETG", "A"), ("Generic PETG", "PETG", "Generic"), ("My PLA", "PLA", "M"), ("Maker PLA", "PLA", "Maker")].map(|(n, t, v)| json!({"name": n, "filament_type": t, "filament_vendor": v}));
        let usual = ["Gone PLA".to_string(), "Maker PLA".into()];
        assert_eq!(same_kinds(&kinds, &now, &list, &usual), [(1, "Generic PETG".to_string()), (2, "Maker PLA".into()), (3, "My PLA".into())]);
        // the engine put any one there: the first slot stays what it was, too
        let now = [f("Odd ABS", "ABS"), f("Odd ABS", "ABS")];
        assert_eq!(same_kinds(&["PLA".into(), "PC".into()], &now, &list, &usual), [(0, "Maker PLA".to_string()), (1, "Maker PLA".into())]);
        assert_eq!(same_kinds(&[], &now[..1], &list, &[]), [(0, "My PLA".to_string())]);
        assert!(same_kinds(&kinds, &[], &[], &[]).is_empty() && same_kinds(&["PC".into()], &[f("Odd ABS", "ABS")], &list[..1], &[]).is_empty());
    }
    #[test]
    fn materials_that_fit() {
        let t = r#"HandleStudio({"command":"x","response":{"model":[{"model":"Bambu Lab A1","materials":"B;A"}],"filament":{"A":{"models":""},"B":{"models":"[Bambu Lab A1++0.4][P1S++0.4]"},"C":{"models":"[Bambu Lab A1 mini++0.4]"}}}})"#;
        let s = |l: &[&str]| l.iter().map(|t| t.to_string()).collect::<Vec<_>>();
        assert_eq!(materials_for(t, "Bambu Lab A1"), (s(&["A", "B"]), s(&["B", "A"])));
        assert!(materials_for("", "x").0.is_empty() && materials_for("HandleStudio({)", "x").0.is_empty());
    }
    pub fn unpack(gz: &[u8]) -> Vec<u8> {
        // a gzip file without a name: 10 bytes, the packed data, 8 bytes
        assert_eq!((gz[..2].to_vec(), gz[3]), (vec![0x1f, 0x8b], 0));
        miniz_oxide::inflate::decompress_to_vec(&gz[10..gz.len() - 8]).unwrap()
    }
    pub fn of<'a>(d: &'a Value, tab: &str) -> From<'a> {
        From { layout: &d["layout"], schema: &d["schema"], lists: &d["lists"], conf: &d[tab], nozzle: 0 }
    }

    #[test]
    fn every_setting_of_the_engine_has_its_row() {
        let d = real();
        for (tab, least) in [("print", 350), ("filament", 95), ("printer", 110)] {
            let rows = of(&d, tab).rows(tab);
            assert!(rows.len() >= least, "{tab}: {}", rows.len());
            for r in &rows {
                assert!(!r.name.is_empty() && !r.page.is_empty() && !r.group.is_empty(), "{r:?}");
                assert!(r.kind != Kind::Choice || r.options.iter().any(|o| o.1 == r.value) || r.none == Some(true), "{} = {}: {:?}", r.key, r.value, r.options);
                assert!(r.kind != Kind::Number || r.value.is_empty() || r.none == Some(true) || r.value.trim_end_matches('%').parse::<f64>().is_ok(), "{} = {}", r.key, r.value);
                if r.kind == Kind::Number && !r.value.is_empty() && r.none != Some(true) { assert!(typed(r, &r.value).is_some_and(|t| same(&t, &r.value)), "{} = {}: {:?}", r.key, r.value, typed(r, &r.value)); }
            }
            // what is hidden says why
            assert!(rows.iter().all(|r| r.hidden.as_ref().is_none_or(|w| w.len() > 5)));
        }
        assert_eq!(pages(&of(&d, "print").rows("print")), ["Quality", "Strength", "Speed", "Support", "Multimaterial", "Others"]);
    }

    #[test]
    fn rows_say_what_the_engine_says() {
        let d = real();
        let rows = of(&d, "print").rows("print");
        let one = |k: &str| rows.iter().find(|r| r.key == k).unwrap();
        let h = one("layer_height");
        assert_eq!((h.name.as_str(), h.value.as_str(), h.unit.as_str(), h.kind, h.changed, h.enabled), ("Layer height", "0.2", "mm", Kind::Number, false, true));
        assert!(one("outer_wall_line_width").free && one("outer_wall_line_width").unit == "mm");
        assert_eq!(one("sparse_infill_density").value, "15%");
        assert!(one("sparse_infill_pattern").options.len() > 20 && one("sparse_infill_pattern").kind == Kind::Choice);
        // supports are off: their settings are hidden or off, with a reason
        assert!(rows.iter().filter(|r| r.page == "Support").any(|r| r.hidden.is_some() || !r.enabled));
        let f = of(&d, "filament").rows("filament");
        let o = f.iter().find(|r| r.key == "filament_retraction_length").unwrap();
        assert!(o.none.is_some());
        assert!(of(&d, "printer").rows("printer").iter().any(|r| r.key == "machine_start_gcode" && r.kind == Kind::Code));
    }

    #[test]
    fn what_people_type() {
        let r = |kind, value: &str, unit: &str, free| Row { key: "k".into(), at: 0, index: -1, page: String::new(), group: String::new(), name: String::new(), help: String::new(), unit: unit.into(), kind, value: value.into(), options: vec![("Gyroid".into(), "gyroid".into())], changed: false, enabled: true, hidden: None, why: None, none: None, instead: String::new(), by_print: false, free };
        let n = r(Kind::Number, "0.2", "mm", false);
        assert_eq!(["0.24", "0,24", " 0.24 mm", "\u{2212}1", "abc", "", "20%", "nan", "1e3"].map(|t| typed(&n, t)), [Some("0.24"), Some("0.24"), Some("0.24"), Some("-1"), None, None, None, None, Some("1000")].map(|o| o.map(String::from)));
        assert_eq!(typed(&r(Kind::Number, "15%", "", false), "40"), Some("40%".into()));
        assert_eq!((typed(&r(Kind::Number, "0.42", "mm", true), "105%"), typed(&r(Kind::Number, "105%", "", true), "0.5")), (Some("105%".into()), Some("0.5".into())));
        assert_eq!((typed(&r(Kind::Choice, "", "", false), "Gyroid"), typed(&r(Kind::Choice, "", "", false), "Grid")), (Some("gyroid".into()), None));
        assert!(same("0.20", "0.2") && !same("20%", "20") && same("a", "a") && !same("a", "b"));
    }

    #[test]
    fn nothing_there_gives_no_rows() {
        let n = Value::Null;
        assert!(From { layout: &n, schema: &n, lists: &n, conf: &n, nozzle: 3 }.rows("print").is_empty());
        let l = json!({"print": [{"title": "P", "groups": [{"title": "", "lines": [{"option": "a"}, {"custom": "b"}, {"options": [{"key": "c"}]}, {"expand": "x", "template": [{"option": "?"}]}, 5]}]}]});
        assert_eq!(From { layout: &l, schema: &n, lists: &n, conf: &n, nozzle: 0 }.rows("print").len(), 1);
    }
}
