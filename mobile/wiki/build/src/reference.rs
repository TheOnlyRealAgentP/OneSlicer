//! The reference of the settings, from what the engine says about them itself (`config.schema` and the layout of its pages, as
//! `web/test/data.mjs` stores them) and from the list of Intermediate (`lookkit`).
use crate::page::{Page, Source};
use crate::render::{Body, Part};
use crate::{Places, Res, escape, slug};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};

/// One setting of the engine.
#[derive(Clone, Debug, Default)]
pub struct Opt {
    pub key: String,
    pub label: String,
    pub help: String,
    pub unit: String,
    pub default: String,
    pub from: Option<f64>,
    pub to: Option<f64>,
    pub choices: Vec<String>,
    /// "a value with % is a part of ..."
    pub share_of: Option<String>,
    pub code: bool,
    pub mode: String,
}

/// Where it stands: page and group of the settings, and the name of its line when several settings share one.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub kind: String,
    pub page: String,
    pub group: String,
    pub line: String,
}

pub struct Settings {
    pub opts: BTreeMap<String, Opt>,
    pub places: HashMap<String, Place>,
    /// kind -> pages -> groups -> keys, in the order of the screens
    pub pages: Vec<(String, String, Vec<(String, Vec<String>)>)>,
    /// key -> (group, name) in Intermediate
    pub middle: HashMap<String, (String, String)>,
    /// the version of the program these answers are from; files from before 0.13.0 don't say it
    pub version: Option<String>,
}

/// where the engine's answers are kept
pub const DATA: &str = "web/pagekit/tests/data/engine.json.gz";

pub fn kind_name(kind: &str) -> &'static str {
    match kind {
        "print" => "Process",
        "filament" => "Filament",
        "printer" => "Printer",
        _ => "",
    }
}

/// the head of a page that is made here
pub fn page(name: &str, kind: &str, title: &str, section: &str) -> Res<Page> {
    let low = title.to_lowercase();
    let (t, short, about) = match kind {
        "print" => (format!("Process settings: {title}"), title.to_string(), format!("Every setting on the page \"{title}\" of OneSlicer, with what it does, unit, range, default and where to find it.")),
        "filament" => ("Filament settings".into(), "Filament".into(), "Every filament setting of OneSlicer: temperatures, flow, cooling, retraction and more, with unit, range and default.".into()),
        "printer" => ("Printer settings".into(), "Printer".into(), "Every printer setting of OneSlicer: plate, limits, extruder, start and end code, with unit, range and default.".into()),
        "rest" => ("Settings without a page".into(), "Without a page".into(), "Values the slicing engine keeps in its files without showing them on a settings page, with their names in the project and preset files.".into()),
        _ => return Err(format!("menu.txt: {kind}/{low} is no page of the settings")),
    };
    Ok(Page { name: name.into(), title: t, short, about, section: section.into(), source: Source::Settings(kind.into(), title.into()) })
}

fn text(v: &Value, k: &str) -> String {
    let mut t = v[k].as_str().unwrap_or("").trim().to_string();
    // a long word of the engine's help texts for which there is a short one
    for (long, short) in [("utilized", "used"), ("utilizes", "uses"), ("utilizing", "using"), ("utilization", "use"), ("utilize", "use"), ("Utilize", "Use")] {
        t = t.replace(long, short);
    }
    t
}

impl Settings {
    pub fn load(at: &Places) -> Res<Settings> {
        let raw = std::fs::read(at.app.join(DATA)).map_err(|e| format!("{DATA}: {e}"))?;
        let bytes = gunzip(&raw).ok_or(format!("{DATA} is damaged"))?;
        Self::from(&serde_json::from_slice(&bytes).map_err(|e| format!("{DATA}: {e}"))?)
    }

    /// Settings of another version would tell people wrong things without anybody noticing.
    pub fn fits(&self, version: &str) -> Res<()> {
        match self.version.as_deref() {
            Some(v) if v == version => Ok(()),
            was => Err(format!(
                "{DATA} is {}, app/VERSION says {version}. Take it again from the page of {version} (web/test/data.mjs), or build with --other-settings while you work.",
                was.map(|v| format!("from version {v}")).unwrap_or("from a version it does not name".into())
            )),
        }
    }

    pub fn from(d: &Value) -> Res<Settings> {
        let (schema, layout) = (d["schema"].as_object().ok_or("no schema")?, d["layout"].as_object().ok_or("no layout")?);
        let mut s = Settings { opts: BTreeMap::new(), places: HashMap::new(), pages: vec![], middle: HashMap::new(), version: d["version"].as_str().map(str::to_string) };
        for (k, v) in schema {
            s.opts.insert(k.clone(), opt(k, v));
        }
        for (k, v) in layout["custom_defs"].as_object().into_iter().flatten() {
            s.opts.insert(k.clone(), opt(k, v));
        }
        for kind in ["print", "filament", "printer"] {
            for p in layout[kind].as_array().ok_or("no pages")? {
                let (page, mut groups) = (text(p, "title"), vec![]);
                for g in p["groups"].as_array().into_iter().flatten() {
                    let (group, mut keys) = (text(g, "title"), Vec::<String>::new());
                    let mut put = |s: &mut Settings, key: &str, line: &str, label: &str| {
                        let Some(o) = s.opts.get_mut(key) else { return };
                        if !label.is_empty() {
                            o.label = label.to_string()
                        }
                        s.places.entry(key.to_string()).or_insert_with(|| Place { kind: kind.into(), page: page.clone(), group: group.clone(), line: line.into() });
                        if !keys.iter().any(|k| k == key) {
                            keys.push(key.to_string())
                        }
                    };
                    for l in g["lines"].as_array().into_iter().flatten() {
                        if let Some(list) = l["expand"].as_str() {
                            for k in d["lists"][list].as_array().ok_or(format!("no list {list}"))? {
                                put(&mut s, k.as_str().unwrap_or(""), "", "");
                            }
                        } else if let Some(k) = l["option"].as_str() {
                            put(&mut s, k, "", l["custom_def"]["label"].as_str().unwrap_or(""));
                        } else if let Some(many) = l["options"].as_array().filter(|a| !a.is_empty()) {
                            for o in many {
                                let own = if many.len() > 1 { text(o, "label") } else { String::new() };
                                put(&mut s, o["key"].as_str().unwrap_or(""), &text(l, "label"), &own);
                            }
                        } else if let Some(k) = l["custom"].as_str() {
                            put(&mut s, k, "", "");
                        }
                    }
                    groups.push((group, keys));
                }
                s.pages.push((kind.into(), page, groups));
            }
        }
        for g in lookkit::middle::GROUPS {
            for def in g.defs {
                for k in def.keys {
                    s.middle.insert(k.to_string(), (g.name.into(), def.name.into()));
                }
            }
        }
        for (_, keys) in lookkit::middle::PLATES {
            for k in *keys {
                let there = s.middle["hot_plate_temp"].clone();
                s.middle.insert(k.to_string(), there);
            }
        }
        Ok(s)
    }

    /// What people call it: its line on the screen, or its own name when it has no line.
    pub fn name(&self, key: &str) -> String {
        let Some(o) = self.opts.get(key) else { return key.into() };
        let line = self.places.get(key).map(|p| p.line.as_str()).unwrap_or("");
        match (line.is_empty(), o.label.is_empty()) {
            (false, false) if line != o.label => format!("{line}: {}", o.label),
            (false, true) => line.to_string(),
            (_, false) => o.label.clone(),
            _ => key.replace('_', " "),
        }
    }

    /// Its name where nothing around it says what it belongs to: "Line width: First layer", because other groups have a "First layer" too.
    pub fn full_name(&self, key: &str) -> String {
        let name = self.name(key);
        let same = |k: &String| k != key && self.name(k) == name;
        match self.places.get(key) {
            Some(p) if p.group != name && (name == "Default" || self.opts.keys().any(same)) => format!("{}: {name}", if p.group == "Advanced" || p.group.is_empty() { &p.page } else { &p.group }),
            _ => name,
        }
    }

    /// the page of the wiki a setting is on
    pub fn home<'a>(&self, key: &str, pages: &'a [Page]) -> Option<&'a Page> {
        self.opts.get(key)?;
        let place = self.places.get(key);
        pages.iter().find(|p| match (&p.source, place) {
            (Source::Settings(kind, title), Some(at)) => *kind == at.kind && (title == "*" || *title == at.page),
            (Source::Settings(kind, _), None) => kind == "rest",
            _ => false,
        })
    }

    /// One page of the reference.
    pub fn body(&self, kind: &str, title: &str, link: &dyn Fn(&str) -> String) -> Body {
        let mut b = Body::default();
        if kind == "rest" {
            self.rest(&mut b);
            return b;
        }
        let pages: Vec<_> = self.pages.iter().filter(|p| p.0 == kind && (title == "*" || p.1 == title)).collect();
        let intro = match kind {
            "print" => format!("These settings belong to the process: how the part is printed. In Pro they stand on the page <b>{}</b>. The names here are those of Pro; where a setting is in Intermediate too, its place there is given. How to use them is in the pages under \"Settings explained\".", escape(title)),
            "filament" => "These settings belong to one filament and are kept with it. In Pro they open with the button beside the filament.".to_string(),
            _ => "These settings belong to the printer. Its preset brings the right values, so most people never change them.".to_string(),
        };
        b.html += &format!("<p>{intro}</p>\n<p>The default is what the engine starts from. The presets of your printer and filament usually bring another value, so look at the program for the one that counts for you.</p>\n");
        b.parts.push(Part { anchor: String::new(), title: String::new(), text: crate::check::strip(&intro) });
        // the anchors of the settings are their keys, and nothing else may take them
        let mut used: HashSet<String> = self.opts.keys().cloned().collect();
        for (_, page, groups) in &pages {
            let many = pages.len() > 1;
            if many {
                let id = format!("page-{}", slug(page));
                used.insert(id.clone());
                b.html += &format!("<h2 id=\"{id}\">{}</h2>\n", escape(page));
                b.toc.push((2, id, page.clone()));
            }
            for (group, keys) in groups.iter().filter(|g| !g.1.is_empty()) {
                let mut id = slug(group);
                while !used.insert(id.clone()) {
                    id = format!("{}-{id}", slug(page));
                }
                let n = if many { 3 } else { 2 };
                if group != page {
                    b.html += &format!("<h{n} id=\"{id}\">{}</h{n}>\n", escape(group));
                    b.toc.push((n, id, group.clone()));
                }
                for k in keys {
                    // the same setting can stand on two pages (a filament can overrule the printer): it is explained where it is first
                    if self.places.get(k).is_some_and(|p| p.kind == kind && p.page == *page && p.group == *group) {
                        self.entry(&mut b, k, n + 1, link);
                    }
                }
            }
        }
        b
    }

    fn entry(&self, b: &mut Body, key: &str, level: u8, link: &dyn Fn(&str) -> String) {
        let (o, name) = (&self.opts[key], self.name(key));
        let mut facts: Vec<(&str, String)> = vec![];
        if !o.unit.is_empty() {
            facts.push(("Unit", escape(&o.unit)));
        }
        if !o.default.is_empty() {
            facts.push(("Default", escape(&o.default)));
        }
        match (o.from, o.to) {
            (Some(a), Some(z)) => facts.push(("Range", format!("{} to {}", number(a), number(z)))),
            (Some(a), None) => facts.push(("At least", number(a))),
            (None, Some(z)) => facts.push(("At most", number(z))),
            _ => {}
        }
        if let Some(p) = self.places.get(key) {
            facts.push(("In Pro", escape(&[kind_name(&p.kind), &p.page, &p.group].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(", "))));
        }
        if let Some((group, name)) = self.middle.get(key) {
            facts.push(("In Intermediate", escape(&format!("{group}, {name}"))));
        }
        let mut h = format!("<section class=\"opt\" id=\"{key}\"><h{level}><a href=\"#{key}\">{}</a></h{level}> <code>{key}</code>\n{}", escape(&name), paragraphs(&o.help));
        if o.code {
            h += "<p>This is print code. The names it can use are the same as in OrcaSlicer.</p>";
        }
        if !o.choices.is_empty() {
            h += &format!("<p class=\"choices\"><span>Choices</span> {}</p>", o.choices.iter().map(|c| escape(c)).collect::<Vec<_>>().join(" · "));
        }
        if let Some(of) = o.share_of.as_deref().filter(|k| self.opts.contains_key(*k)) {
            h += &format!("<p class=\"share\">A value with % is a part of <a href=\"{}\">{}</a>.</p>", link(of), escape(&self.full_name(of)));
        }
        h += "<dl>";
        for (k, v) in &facts {
            h += &format!("<div><dt>{k}</dt><dd>{v}</dd></div>");
        }
        h += "</dl></section>\n";
        b.html += &h;
        let text = format!("{} {}", key, o.help.split_whitespace().collect::<Vec<_>>().join(" "));
        b.words += text.split(' ').count();
        b.parts.push(Part { anchor: key.into(), title: self.full_name(key), text });
    }

    /// what no page of the settings shows: a line each
    fn rest(&self, b: &mut Body) {
        b.html += "<p>The engine keeps more values than the settings pages show: facts about the printer, choices made with a button of their own (the kind of plate, the amounts to purge), values the program works out by itself, and those of resin printers, which OneSlicer doesn't use. You meet these names when you open a preset or a project file in an editor.</p>\n<div class=\"table\" role=\"region\" aria-label=\"Table\" tabindex=\"0\"><table><thead><tr><th>Name in the file</th><th>What it is</th><th>Default</th></tr></thead><tbody>\n";
        b.parts.push(Part { anchor: String::new(), title: String::new(), text: "Values the engine keeps without showing them on a settings page".into() });
        for (k, o) in self.opts.iter().filter(|(k, _)| !self.places.contains_key(*k)) {
            let help = if o.help.is_empty() { o.label.clone() } else if o.label.is_empty() { o.help.clone() } else { format!("{}: {}", o.label, o.help) };
            b.html += &format!("<tr id=\"{k}\"><td><code>{k}</code></td><td>{}</td><td>{} {}</td></tr>\n", escape(&help), escape(&o.default), escape(&o.unit));
            b.words += help.split_whitespace().count() + 1;
            b.parts.push(Part { anchor: k.clone(), title: if o.label.is_empty() { k.clone() } else { o.label.clone() }, text: format!("{k} {}", o.help) });
        }
        b.html += "</tbody></table></div>\n";
    }

    /// every setting with a link to its entry, by its name; the program opens `settings.html#KEY`, which leads on from here
    pub fn index(&self, link: &dyn Fn(&str) -> String) -> String {
        let mut all: Vec<_> = self.opts.keys().map(|k| (self.full_name(k), k)).collect();
        all.sort_by_key(|(n, k)| (n.to_lowercase(), k.to_string()));
        let mut h = String::from("<ul class=\"keys\" data-forward>\n");
        for (name, k) in all {
            h += &format!("<li id=\"{k}\"><a href=\"{}\">{}</a> <code>{k}</code></li>\n", link(k), escape(&name));
        }
        h + "</ul>\n"
    }
}

fn number(v: f64) -> String {
    let t = format!("{v:.3}");
    t.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn opt(key: &str, v: &Value) -> Opt {
    let kind = text(v, "type");
    let labels: Vec<String> = v["enum_labels"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).map(|s| s.trim().to_string()).collect();
    let values: Vec<&str> = v["enum_values"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).collect();
    let raw = text(v, "default");
    let first = raw.split(',').next().unwrap_or("");
    let default = if raw.contains("nil") {
        "not set, the printer's value counts".into()
    } else if kind.starts_with("bool") {
        if first == "1" { "on" } else if first == "0" { "off" } else { "" }.to_string()
    } else if kind.starts_with("enum") {
        values.iter().position(|x| *x == raw).and_then(|i| labels.get(i).cloned()).unwrap_or(raw)
    } else if kind.starts_with("string") {
        let t = raw.trim_matches('"').trim();
        if t.contains("\\n") || t.contains('\n') || t.chars().count() > 60 { String::new() } else { t.to_string() }
    } else if kind == "point" || kind.starts_with("points") {
        raw
    } else {
        first.to_string()
    };
    let num = |k: &str| v[k].as_f64().filter(|x| x.abs() < 1e6);
    let label = text(v, "label");
    Opt {
        key: key.into(),
        label: if label.is_empty() { text(v, "full_label") } else { label },
        help: text(v, "tooltip"),
        unit: text(v, "sidetext").replace('℃', "°C"),
        default,
        from: num("min"),
        to: num("max"),
        choices: if labels.len() > 1 { labels } else { vec![] },
        share_of: v["ratio_over"].as_str().map(str::to_string),
        code: v["is_code"].as_bool() == Some(true),
        mode: text(v, "mode"),
    }
}

/// The help texts of the engine: empty lines and line ends are its only marks, and "-" or "1." begin a point of a list.
fn paragraphs(t: &str) -> String {
    let (mut h, mut open) = (String::new(), false);
    for l in t.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let point = l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")).or_else(|| l.strip_prefix("• "));
        if point.is_some() != open {
            h += if open { "</ul>" } else { "<ul>" };
            open = !open;
        }
        match point {
            Some(p) => h += &format!("<li>{}</li>", escape(p)),
            None => h += &format!("<p>{}</p>", escape(l)),
        }
    }
    h + if open { "</ul>" } else { "" }
}

/// what is in a gzip file of one part
pub fn gunzip(d: &[u8]) -> Option<Vec<u8>> {
    if d.len() < 18 || d[..3] != [0x1f, 0x8b, 8] {
        return None;
    }
    let (flags, mut at) = (d[3], 10);
    if flags & 4 != 0 {
        at += 2 + u16::from_le_bytes([*d.get(at)?, *d.get(at + 1)?]) as usize;
    }
    for f in [8, 16] {
        if flags & f != 0 {
            at += d.get(at..)?.iter().position(|b| *b == 0)? + 1;
        }
    }
    if flags & 2 != 0 {
        at += 2;
    }
    miniz_oxide::inflate::decompress_to_vec_with_limit(d.get(at..d.len() - 8)?, 64 << 20).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn all() -> Settings {
        Settings::load(&Places::find().unwrap()).unwrap()
    }
    #[test]
    fn the_engines_settings_are_read() {
        let s = all();
        assert!(s.opts.len() > 800, "{}", s.opts.len());
        assert_eq!(s.name("layer_height"), "Layer height");
        assert_eq!(s.places["layer_height"], Place { kind: "print".into(), page: "Quality".into(), group: "Layer height".into(), line: "".into() });
        assert_eq!(s.opts["enable_support"].default, "off");
        assert_eq!(s.opts["seam_position"].default, "Aligned");
        assert_eq!(s.middle["layer_height"], ("Layers".to_string(), "Layer height".to_string()));
        assert_eq!(s.middle["textured_plate_temp"].1, "Plate temperature");
        assert!(s.places.contains_key("retraction_length"), "lists that the engine fills are read too");
    }
    #[test]
    fn every_setting_has_one_entry() {
        let s = all();
        let mut found: HashMap<String, usize> = HashMap::new();
        for (kind, title) in [("print", "*"), ("filament", "*"), ("printer", "*"), ("rest", "*")] {
            for p in s.body(kind, title, &|k| k.into()).parts {
                *found.entry(p.anchor).or_default() += 1;
            }
        }
        for k in s.opts.keys() {
            assert_eq!(found.get(k), Some(&1), "{k}");
        }
    }
    #[test]
    fn settings_of_another_version_are_refused() {
        let mut s = all();
        s.version = Some("0.13.0".into());
        assert!(s.fits("0.13.0").is_ok());
        assert!(s.fits("0.13.1").unwrap_err().contains("from version 0.13.0, app/VERSION says 0.13.1"));
        s.version = None;
        assert!(s.fits("0.13.0").unwrap_err().contains("does not name"));
    }
    #[test]
    fn help_texts_become_paragraphs() {
        assert_eq!(paragraphs("A < B\n\n- one\n- two\nEnd"), "<p>A &lt; B</p><ul><li>one</li><li>two</li></ul><p>End</p>");
    }
}
