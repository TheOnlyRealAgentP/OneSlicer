//! `{{name}}` on a line of its own in a page: a list that is made from the program's own data, so that it cannot grow old.
use crate::page::Page;
use crate::reference::Settings;
use crate::{Places, Res, escape, read};
use serde_json::Value;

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
            "file" => {
                let text = read(&self.at.wiki().join(rest))?;
                let kind = rest.rsplit('.').next().unwrap_or("");
                Ok(format!("\n```{}\n{}\n```\n", if kind == "py" { "python" } else { kind }, text.trim_end()))
            }
            _ => Err("no such list".into()),
        }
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
