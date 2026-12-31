//! Ready-made starts. Each one works as it is and does something useful; the values at its top can be changed in a form.

use serde_json::{Value, json};

pub struct Template {
    pub id: &'static str,
    pub kind: &'static str,
    pub title: &'static str,
    pub text: &'static str,
    /// what is needed to change it: 1 only values, 2 a little program text, 3 knowing Python helps
    pub level: u8,
    pub code: &'static str,
}

pub const TEMPLATES: [Template; 9] = [
    Template { id: "pause", kind: "slicing-pipeline", level: 1, title: "Pause at a height", text: "Stops the print at a height, to change the color or to put a magnet or a nut in.", code: include_str!("../templates/pause.py") },
    Template { id: "waves", kind: "slicing-pipeline", level: 1, title: "Wavy or twisted walls", text: "Bends straight walls into waves or twists the whole part. You see it in the preview.", code: include_str!("../templates/waves.py") },
    Template { id: "stamp", kind: "slicing-pipeline", level: 1, title: "Stamp the print file", text: "Writes your text, the date and the settings into every print file, so you know later how it was made.", code: include_str!("../templates/stamp.py") },
    Template { id: "report", kind: "script", level: 2, title: "Count and report", text: "Counts the parts on the plate and tells their size, weight and price.", code: include_str!("../templates/report.py") },
    Template { id: "check", kind: "script", level: 2, title: "Look before you print", text: "Warns about parts that may fall over, are too small or have holes. Add your own rules.", code: include_str!("../templates/check.py") },
    Template { id: "notebook", kind: "pages", level: 2, title: "A page for notes", text: "A page next to the other tabs that keeps what you write.", code: include_str!("../templates/notebook.py") },
    Template { id: "price", kind: "pages", level: 2, title: "A page that calculates", text: "Works out what a print costs. A good start for a calculator of your own.", code: include_str!("../templates/price.py") },
    Template { id: "textures", kind: "resource-texture", level: 3, title: "Your own textures", text: "Draws waves, dots, bricks and stripes for the texture tool. Every pattern is one short function.", code: include_str!("../templates/textures.py") },
    Template { id: "empty", kind: "script", level: 3, title: "Almost empty", text: "A button that says hello. For people who know Python.", code: include_str!("../templates/empty.py") },
];

pub fn list() -> Value {
    Value::Array(TEMPLATES.iter().map(|t| json!({"id": t.id, "kind": t.kind, "kind_title": crate::reach::kind_title(t.kind), "title": t.title, "text": t.text, "level": t.level, "icon": crate::header::read(t.code).icon, "lines": t.code.lines().count()})).collect())
}

/// Every plugin has a name for the person and one for each of its parts. When they were the same they stay the same:
/// two parts with one name cannot be on at the same time.
pub fn rename(text: &str, new: &str) -> String {
    let old = crate::header::read(text).name;
    let new = crate::header::clean("name", new);
    let mut out = crate::header::set(text, "name", &new);
    if old.is_empty() || old == new {
        return out;
    }
    // return "the old name" in get_name
    let p = crate::parse(&out);
    let mut places: Vec<(usize, usize)> = Vec::new();
    for s in p.suite() {
        let ruff_python_ast::Stmt::ClassDef(c) = s else { continue };
        for m in &c.body {
            let ruff_python_ast::Stmt::FunctionDef(f) = m else { continue };
            if f.name.id.as_str() != "get_name" {
                continue;
            }
            for r in &f.body {
                if let ruff_python_ast::Stmt::Return(r) = r && let Some(ruff_python_ast::Expr::StringLiteral(s)) = r.value.as_deref() && s.value.to_str() == old {
                    places.push((s.range.start().to_usize(), s.range.end().to_usize()));
                }
            }
        }
    }
    for (a, b) in places.into_iter().rev() {
        out.replace_range(a..b, &format!("\"{new}\""));
    }
    out
}

/// A plugin made from a template, with its own name and its maker's.
pub fn make(id: &str, name: &str, author: &str) -> Result<String, String> {
    let t = TEMPLATES.iter().find(|t| t.id == id).ok_or("This template does not exist.")?;
    let mut text = t.code.to_string();
    if !name.trim().is_empty() {
        text = rename(&text, name);
    }
    Ok(crate::header::set(&text, "author", author))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::{Level, check};

    fn api() -> crate::api::Api {
        crate::api::Api::from_json(&serde_json::from_str(include_str!("../tests/data/api.json")).unwrap())
    }

    #[test]
    fn all_are_right() {
        let api = api();
        for t in &TEMPLATES {
            let h = crate::header::read(t.code);
            assert!(h.odd.is_empty() && !h.icon.is_empty() && h.kind == t.kind && !h.description.is_empty(), "{}", t.id);
            assert_eq!(crate::check::kinds(t.code, &api), [t.kind], "{}", t.id);
            let f: Vec<_> = check(t.code, &api, None).into_iter().filter(|f| f.level != Level::Tip).collect();
            assert!(f.is_empty(), "{}: {f:#?}", t.id);
            assert!(!crate::knobs::find(t.code).is_empty(), "{} has no values for the form", t.id);
            assert!(crate::knobs::find(t.code).iter().all(|k| !k.note.is_empty()), "{}: a value without a note", t.id);
            assert!(!t.code.to_lowercase().contains("utili") && t.code.lines().all(|l| l.chars().count() <= 125), "{}", t.id);
            let r = crate::reach::reach(&[("a.py".into(), t.code.into())], &[], &[], &api);
            assert!(r.found.keys().all(|w| w.weight() == crate::reach::Weight::Normal || t.id == "textures"), "{}: {:?}", t.id, r.found);
            assert!(t.code.lines().count() < 90, "{} is too long to be read", t.id);
        }
        assert_eq!(list().as_array().unwrap().len(), TEMPLATES.len());
    }

    #[test]
    fn made_for_somebody() {
        let t = make("pause", "Magnets \"in\"", "Kim").unwrap();
        let h = crate::header::read(&t);
        assert_eq!((h.name.as_str(), h.author.as_str()), ("Magnets 'in'", "Kim"));
        assert!(t.contains("return \"Magnets 'in'\"") && !t.contains("return \"Pause at a height\""));
        assert!(make("nothing", "", "").is_err());
        // a part that has a name of its own keeps it
        let own = TEMPLATES[0].code.replace("return \"Pause at a height\"", "return \"Other\"");
        assert!(rename(&own, "X").contains("return \"Other\""));
        assert_eq!(rename("", "").lines().count(), 6);
    }
}
