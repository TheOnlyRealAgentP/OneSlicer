//! `{{name}}` on a line of its own in a page: a list that is made from the program's own data, so that it cannot grow old.
use crate::page::Page;
use crate::reference::Settings;
use crate::{Places, Res, escape, read};
use lookkit::drawings::{Draw, Mark, Shown, Tint, draw};
use serde_json::{Value, json};

/// A drawing of the program (lookkit/src/drawings.rs) in the colors of this site.
/// `name`: for what is cut off in it, used once on a page.
fn drawing(name: &str, what: Draw, shown: Shown, w: f64, h: f64) -> String {
    fn marks(list: &[Mark], name: &str, count: &mut usize, o: &mut String) {
        for m in list {
            let role = |t: &Tint| match t.0 { "signal" => "link", "ink" => "text", "ink2" | "ink3" => "dim", "field" => "panel", "raised" => "raised", _ => "edge" };
            *o += &match m {
                Mark::Fill { path, tint } => format!("<path fill=\"var(--{})\" opacity=\"{}\" d=\"{path}\"/>", role(tint), tint.1),
                Mark::Line { path, tint, width, .. } => format!("<path fill=\"none\" stroke=\"var(--{})\" opacity=\"{}\" stroke-width=\"{width:.2}\" d=\"{path}\"/>", role(tint), tint.1),
                Mark::Text { x, y, size, text, tint, .. } => format!("<text x=\"{x}\" y=\"{y}\" font-size=\"{size}\" fill=\"var(--{})\">{}</text>", role(tint), escape(text)),
                Mark::Shade { path, from, .. } => format!("<path fill=\"var(--{})\" d=\"{path}\"/>", role(from)),
                Mark::Inside { path, marks: inner } => {
                    *count += 1;
                    let (id, mut i) = (format!("{name}-{count}"), String::new());
                    marks(inner, name, count, &mut i);
                    format!("<clipPath id=\"{id}\"><path d=\"{path}\"/></clipPath><g clip-path=\"url(#{id})\">{i}</g>")
                }
            };
        }
    }
    let mut o = format!("<svg width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" aria-hidden=\"true\">");
    marks(&draw(what, shown, w, h, false), name, &mut 0, &mut o);
    o + "</svg>"
}
/// every pattern with the same amount and as large
fn patterns() -> String {
    let all = lookkit::infill::PATTERNS.iter().enumerate().filter(|(_, p)| !p.0.starts_with("monotonic") && !p.0.ends_with("zag"));
    let l: String = all.map(|(i, p)| format!("<li>{}<span>{}</span></li>\n", drawing(&format!("drawn-{}", p.0), Draw::InfillPattern, Shown { choice: i as i64, second: 15., ..Shown::default() }, 128., 96.), escape(p.1))).collect();
    format!("\n<ul class=\"drawn\">\n{l}</ul>\n")
}
/// all looks as the small pictures of the program, each as it is meant: dark or light
fn looks() -> String {
    let l: String = lookkit::theme::presets().iter().map(|t| format!("<li>{}<span><b>{}</b> {}</span></li>\n", lookkit::theme::svg(t, !t.light, 240., 150., &format!("drawn-{}", t.id)), escape(&t.name), escape(&t.note))).collect();
    format!("\n<ul class=\"drawn wide\">\n{l}</ul>\n")
}
/// the eight uses of Easy and what each chooses
fn uses() -> String {
    let named = |l: &[(&str, &'static str, &str)], id: &str| l.iter().find(|x| x.0 == id).map_or("", |x| x.1);
    let rows: String = lookkit::purpose::PURPOSES.iter().map(|p| {
        let extras: String = p.extras.iter().map(|e| format!(", **{}**", named(&lookkit::easy::EXTRAS, e))).collect();
        format!("| **{}** | {} | **{}**{extras}{} |\n", p.name, p.line, named(&lookkit::easy::STRENGTHS, p.strength), if p.quality == "fast" { ", the thickest layers your printer has" } else { "" })
    }).collect();
    format!("| It is for | That means | It chooses |\n|---|---|---|\n{rows}")
}
/// the five strengths, worked out from a preset with two walls and a grid of 15 %
fn strengths() -> String {
    let set = |v: &str| json!({"v": v, "p": v});
    let state = json!({"print": {"wall_loops": set("2"), "sparse_infill_density": set("15%"), "sparse_infill_pattern": set("grid"), "layer_height": set("0.2")}, "filaments": []});
    let told = lookkit::easy::ask("profile", &json!({"state": state, "choice": ""}));
    let l: String = told["cards"].as_array().into_iter().flatten().map(|c| {
        let (n, walls) = (|k: &str| c[k].as_f64().unwrap_or(0.), c["walls"].as_f64().unwrap_or(0.));
        format!("<li>{}<span><b>{}</b> {walls} walls, {} %</span></li>\n", drawing(&format!("drawn-{}", c["id"].as_str().unwrap_or("")), Draw::Strength, Shown { value: walls, choice: n("pattern") as i64, second: n("infill"), text: &format!("{} %", n("infill")), ..Shown::default() }, 104., 76.), escape(c["name"].as_str().unwrap_or("")), n("infill"))
    }).collect();
    format!("\n<ul class=\"drawn\">\n{l}</ul>\n")
}

/// The filament units, from the engine's source.
#[allow(dead_code, clippy::all)]
mod units {
    include!(concat!(env!("OUT_DIR"), "/units.rs"));
}

pub struct Lists<'a> {
    pub at: &'a Places,
    pub settings: &'a Settings,
    pub pages: &'a [Page],
    /// where the entry of a setting is
    pub link: &'a dyn Fn(&str) -> String,
}

impl Lists<'_> {
    pub fn expand(&self, page: &str, text: &str) -> Res<String> {
        let mut o = String::with_capacity(text.len());
        for l in text.lines() {
            match l.strip_prefix("{{").and_then(|l| l.strip_suffix("}}")) {
                Some(name) => o += &self.list(name.trim()).map_err(|e| format!("{page}: {l}: {e}"))?,
                None => o += l,
            }
            o.push('\n');
        }
        Ok(o)
    }

    fn list(&self, name: &str) -> Res<String> {
        let (name, rest) = name.split_once(' ').unwrap_or((name, ""));
        match name {
            "cards" => self.cards(rest),
            "settings" => Ok(format!("\n{}\n", self.settings.index(self.link))),
            "intermediate" => Ok(self.intermediate()),
            "objects" => self.objects(),
            "tours" => self.tours(),
            "lessons" => self.lessons(),
            "shortcuts" => self.shortcuts(),
            "patterns" => Ok(patterns()),
            "strengths" => Ok(strengths()),
            "looks" => Ok(looks()),
            "units" => Ok(format!("\n{}\n", units::markdown())),
            "unit-notes" => Ok(units::UNITS.iter().filter(|u| !u.note.is_empty()).map(|u| format!("- *{}:* {}\n", u.name, u.note)).collect()),
            "uses" => Ok(uses()),
            "makers" => self.makers(),
            "file" => {
                let text = read(&self.at.wiki().join(rest))?;
                let kind = rest.rsplit('.').next().unwrap_or("");
                Ok(format!("\n```{}\n{}\n```\n", if kind == "py" { "python" } else { kind }, text.trim_end()))
            }
            _ => Err("no such list".into()),
        }
    }

    /// every maker of the program (resources/makers/index.json, which a test of the engine keeps true), by what it begins with
    fn makers(&self) -> Res<String> {
        let all: Vec<Value> = serde_json::from_str(&read(&self.at.engine.join("resources/makers/index.json"))?).map_err(|e| e.to_string())?;
        let mut o = String::new();
        let mut shown = 0;
        for (id, name, ids) in MAKERS {
            o += &format!("\n### {name} {{#{id}}}\n\n| Maker | What you get |\n|---|---|\n");
            for i in ids.split(' ') {
                let m = all.iter().find(|m| m["id"] == i).ok_or(format!("there is no maker {i}"))?;
                o += &format!("| {} | {} |\n", cell(m["name"].as_str().unwrap_or("")), cell(m["line"].as_str().unwrap_or("")));
                shown += 1;
            }
        }
        if shown == all.len() { Ok(o) } else { Err(format!("{} makers, but {shown} are in a group: put the new ones into one (expand.rs)", all.len())) }
    }

    /// pages as boxes with their title and what they are about
    fn cards(&self, names: &str) -> Res<String> {
        let mut o = String::from("\n<ul class=\"cards\">\n");
        for n in names.split_whitespace() {
            let p = self.pages.iter().find(|p| p.name == n).ok_or(format!("there is no page {n}"))?;
            o += &format!("<li><a href=\"{n}.html\">{}</a>{}</li>\n", escape(&p.title), escape(&p.about));
        }
        Ok(o + "</ul>\n")
    }

    fn intermediate(&self) -> String {
        let mut o = String::new();
        for g in lookkit::middle::GROUPS {
            o += &format!("\n### {} {{#{}}}\n\n| Setting | What it does | In Pro |\n|---|---|---|\n", g.name, g.id);
            for d in g.defs {
                o += &format!("| {} | {} | [{}]({}) |\n", cell(d.name), cell(d.note), cell(&self.settings.full_name(d.key())), (self.link)(d.key()));
            }
        }
        o
    }

    /// the guided examples, as the engine's source has them (src/examples/src/content.rs)
    fn tours(&self) -> Res<String> {
        let src = read(&self.at.engine.join("src/examples/src/content.rs"))?;
        let list = src.split_once("EXAMPLES: &[Example] = &[").ok_or("the examples are written in another way now")?.1;
        let mut o = String::new();
        for e in list.split("    Example {").skip(1) {
            let field = |k: &str| e.split_once(&format!("\n        {k}: ")).and_then(|x| texts(x.1).into_iter().next()).ok_or(format!("an example without {k}"));
            let minutes = e.split_once("minutes: ").and_then(|x| x.1.split(',').next()).unwrap_or("?");
            o += &format!("\n## {} {{#{}}}\n\n{}. About {minutes} minutes.\n\n", field("name")?, field("id")?.replace('_', "-"), cell(&field("line")?));
            for s in e.split("step!(").skip(1) {
                let t = texts(s.split("),\n").next().unwrap_or(""));
                let [.., title, text] = &t[..] else { return Err("a step without texts".into()) };
                o += &format!("1. *{}.* {}\n", cell(title), cell(text));
            }
            o += &format!("\nWhat you know then: {}\n", cell(&field("learned")?));
        }
        Ok(o)
    }

    /// the lessons of the design tool
    fn lessons(&self) -> Res<String> {
        let mut o = String::new();
        let mut files: Vec<_> = std::fs::read_dir(self.at.engine.join("src/cadkit/lessons")).map_err(|e| e.to_string())?.flatten().map(|f| f.path()).collect();
        files.sort();
        for f in files {
            let list: Value = serde_json::from_str(&read(&f)?).map_err(|e| e.to_string())?;
            for l in list.as_array().into_iter().flatten() {
                let t = |v: &Value, k: &str| cell(v[k].as_str().unwrap_or(""));
                o += &format!("\n## {} {{#lesson-{}}}\n\n{} About {} min.\n\n", t(l, "title"), l["id"].as_str().unwrap_or("").replace('_', "-"), t(l, "about"), l["minutes"]);
                for s in l["steps"].as_array().into_iter().flatten() {
                    o += &format!("1. *{}.* {}\n", t(s, "title"), t(s, "text"));
                }
            }
        }
        Ok(o)
    }

    /// what the program answers to `shortcuts.pages` (wiki/data/take.steps)
    fn shortcuts(&self) -> Res<String> {
        let d: Value = serde_json::from_str(&read(&self.at.wiki().join("data/shortcuts.json"))?).map_err(|e| e.to_string())?;
        let mut o = String::new();
        for p in d["pages"].as_array().ok_or("no pages of shortcuts")? {
            let t = |k: &str| p[k].as_str().unwrap_or("");
            o += &format!("\n## {} {{#{}}}\n\n{}\n\n| What | Keys |\n|---|---|\n", t("title"), crate::slug(t("title")), t("caption"));
            for r in p["rows"].as_array().into_iter().flatten() {
                let keys: Vec<String> = r["keys"].as_array().into_iter().flatten().filter_map(|k| k.as_str()).map(|k| format!("<kbd>{}</kbd>", cell(k))).collect();
                // what has no key is only there so that somebody can give it one
                if !keys.is_empty() {
                    o += &format!("| {} | {} |\n", cell(r["description"].as_str().unwrap_or("")), keys.join(" "));
                }
            }
        }
        Ok(o)
    }

    /// the useful objects, by group, in the order of the shelf
    fn objects(&self) -> Res<String> {
        let mut all = vec![];
        for f in std::fs::read_dir(self.at.engine.join("resources/objects")).map_err(|e| e.to_string())?.flatten() {
            let v: Value = serde_json::from_str(&read(&f.path().join("entry.json"))?).map_err(|e| e.to_string())?;
            all.push(v);
        }
        all.sort_by_key(|v| (v["order"].as_i64().unwrap_or(0), v["name"].as_str().unwrap_or("").to_string()));
        let mut o = String::new();
        for (id, name) in GROUPS {
            o += &format!("\n### {name} {{#{id}}}\n\n| Object | What for | What you can set |\n|---|---|---|\n");
            for v in all.iter().filter(|v| v["group"] == *id) {
                let what: Vec<String> = v["sizes"].as_array().into_iter().flatten().chain(v["texts"].as_array().into_iter().flatten()).filter_map(|s| s["label"].as_str()).map(cell).collect();
                o += &format!("| {} | {} | {} |\n", cell(v["name"].as_str().unwrap_or("")), cell(v["line"].as_str().unwrap_or("")), what.join(", "));
            }
        }
        let shown = all.iter().filter(|v| GROUPS.iter().any(|g| v["group"] == g.0)).count();
        if shown == all.len() { Ok(o) } else { Err(format!("{} objects are in a group that is not named here", all.len() - shown)) }
    }
}

/// the groups of the page about makers: anchor, heading, and the makers in it
const MAKERS: [(&str, &str, &str); 4] = [
    ("from-a-picture", "From a picture", "lithophane relief logo stamp cutter jigsaw layers"),
    ("with-words", "With your words", "name_letters name_sign_maker ornament token qr"),
    ("to-put-things-in", "To put things in", "box_lid jar_maker organizer gridfinity vase planter_maker"),
    ("for-home-and-workshop", "For the home and the workshop", "photo_frame coaster_maker cable_clip_maker shelf_bracket_maker phone_stand_maker ruler_maker dice_maker hinge_maker knob_maker hose_adapter_maker washer_maker"),
];

/// The texts between quotes in a piece of Rust, in order.
fn texts(s: &str) -> Vec<String> {
    let (mut out, mut c) = (vec![], s.chars());
    while let Some(x) = c.next() {
        if x != '"' {
            continue;
        }
        let mut t = String::new();
        while let Some(x) = c.next() {
            match x {
                '"' => break,
                '\\' => t.extend(c.next()),
                _ => t.push(x),
            }
        }
        out.push(t);
    }
    out
}

/// the groups of the shelf (src/examples/src/shelf.rs), in its order
const GROUPS: &[(&str, &str)] =
    &[("home", "Home"), ("kitchen", "Kitchen and bath"), ("desk", "Desk and cables"), ("workshop", "Workshop"), ("garden", "Garden"), ("printer", "For the printer"), ("blocks", "Building blocks")];

fn cell(s: &str) -> String {
    escape(s).replace('|', "\\|")
}
