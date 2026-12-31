//! Suggestions while typing: what can stand behind the dot, and which names are there.

use crate::api::{Api, Item, ItemKind, Type, plain_type, short};
use crate::scope::{Walk, before_dot};
use crate::text::{Utf16, byte_of_utf16};
use ruff_python_ast::StringFlags;
use ruff_python_ast::token::TokenKind;
use ruff_text_size::Ranged;
use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub label: String,
    /// "(text, title=…) gives text"
    pub detail: String,
    pub text: String,
    pub insert: String,
    /// where the cursor goes, counted from the end of what was put in
    pub back: usize,
}

fn plain(label: &str, detail: &str) -> Suggestion {
    Suggestion { label: label.into(), detail: detail.into(), text: String::new(), insert: label.into(), back: 0 }
}

fn of_item(api: &Api, i: &Item) -> Suggestion {
    let name = i.name();
    let call = matches!(i.kind, ItemKind::Function | ItemKind::Method | ItemKind::Class);
    let detail = match i.signatures.first() {
        Some(s) if call => {
            let gives = match api.result_of(i) {
                _ if i.kind == ItemKind::Class => String::new(),
                Type::List(t) => match *t { Type::Object(c) => format!(" → list of {}", short(&c)), _ => " → list".into() },
                Type::Object(c) => format!(" → {}", short(&c)),
                _ if s.returns.is_empty() || s.returns == "None" => String::new(),
                _ => format!(" → {}", plain_type(&s.returns)),
            };
            format!("{}{gives}", s.short("").trim())
        }
        Some(s) => match api.result_of(i) { Type::Object(c) => short(&c).to_string(), _ => plain_type(&s.returns) },
        None if call => "(…)".into(),
        None => match i.kind { ItemKind::Module => "more functions".into(), _ => String::new() },
    };
    // with nothing to fill in the cursor goes behind the brackets
    let needs = i.signatures.iter().any(|s| s.params.iter().any(|p| p.default.is_none()));
    let brackets = call && i.kind != ItemKind::Class;
    Suggestion {
        label: name.into(), detail, text: i.doc.lines().next().unwrap_or("").to_string(),
        insert: if brackets { format!("{name}()") } else { name.into() }, back: usize::from(brackets && needs),
    }
}

/// Start of the word before the cursor (byte offsets).
fn word_start(text: &str, at: usize) -> usize {
    text[..at].char_indices().rev().take_while(|(_, c)| c.is_alphanumeric() || *c == '_').last().map_or(at, |(i, _)| i)
}

/// What starts like the word, then what has it inside. Names with an underscore in front only when asked for.
fn fitting(word: &str, mut all: Vec<Suggestion>) -> Vec<Suggestion> {
    let w = word.to_lowercase();
    all.retain(|s| (!s.label.starts_with('_') || word.starts_with('_')) && s.label != word);
    let mut starts: Vec<Suggestion> = all.iter().filter(|s| s.label.to_lowercase().starts_with(&w)).cloned().collect();
    starts.sort_by_key(|s| !s.label.starts_with(word)); // the same capitals first
    if w.len() > 1 {
        starts.extend(all.into_iter().filter(|s| { let l = s.label.to_lowercase(); !l.starts_with(&w) && l.contains(&w) }));
    }
    starts.truncate(60);
    starts
}

pub struct Suggestions {
    pub start: usize,
    pub end: usize,
    pub items: Vec<Suggestion>,
}

pub fn suggest(text: &str, at: usize, api: &Api) -> Suggestions {
    let start = word_start(text, at);
    let word = &text[start..at];
    let none = Suggestions { start, end: at, items: Vec::new() };
    let p = crate::parse(text);
    // not inside notes and texts, but between the curly brackets of an f"..."
    let words = p.tokens().iter().any(|t| {
        let (a, b) = (t.range().start().to_usize(), t.range().end().to_usize());
        match t.kind() {
            TokenKind::Comment => a < at && at <= b,
            TokenKind::FStringMiddle | TokenKind::TStringMiddle => a < at && at <= b,
            // at the end of a text without its last quote we are still in it
            TokenKind::String => a < at && (at < b || (at == b && t.string_flags().is_some_and(|f| f.is_unclosed()))),
            _ => false,
        }
    });
    if words {
        return none;
    }
    if word.starts_with(|c: char| c.is_ascii_digit()) {
        return none;
    }
    let walk = Walk::at_place(text, p.suite(), api, at);
    let before = text[..start].trim_end_matches([' ', '\t']);
    if before.ends_with('.') && !before.ends_with("..") {
        let Some(value) = before_dot(p.suite(), before.len() - 1) else { return none };
        let t = walk.type_before(value);
        let mut all: Vec<Suggestion> = match &t {
            Type::Module(p) | Type::Object(p) | Type::Class(p) => api.members(p).into_iter().filter(|i| i.kind != ItemKind::Value || !matches!(t, Type::Object(_))).map(|i| of_item(api, i)).collect(),
            Type::List(_) => [("append()", "(one more)"), ("sort()", ""), ("reverse()", ""), ("index()", "(which one)"), ("count()", "(which one)"), ("copy()", "")]
                .iter().map(|(n, d)| Suggestion { label: n.trim_end_matches("()").into(), detail: (*d).into(), text: String::new(), insert: (*n).into(), back: usize::from(!d.is_empty()) }).collect(),
            _ => Vec::new(),
        };
        if matches!(value, ruff_python_ast::Expr::Name(n) if n.id.as_str() == "self") {
            let mine: Vec<Suggestion> = walk.own_names().into_iter().filter(|n| !all.iter().any(|a| a.label == *n)).map(|n| plain(n, "of this class")).collect();
            all.splice(0..0, mine);
        }
        return Suggestions { items: fitting(word, all), ..none };
    }
    if word.is_empty() {
        return none;
    }
    // a new name behind def, class, import, as: nothing to suggest
    let line = &text[text[..start].rfind('\n').map_or(0, |n| n + 1)..start];
    let last = line.split_whitespace().next_back().unwrap_or("");
    if matches!(last, "def" | "class" | "as") {
        return none;
    }
    if matches!(last, "import" | "from") {
        return Suggestions { items: fitting(word, ["orca", "json", "math", "os", "random", "re", "time", "datetime", "pathlib"].iter().map(|m| plain(m, "")).collect()), ..none };
    }
    let mut all: Vec<Suggestion> = walk.names().into_iter().map(|n| plain(n, "")).collect();
    for (n, d, back) in [("print()", "(what to show)", 1), ("len()", "(how many)", 1), ("range()", "(from, to)", 1), ("round()", "(number, digits)", 1), ("float()", "(text or number)", 1), ("int()", "(text or number)", 1), ("str()", "(anything)", 1), ("open()", "(file, how)", 1), ("sorted()", "(list)", 1), ("enumerate()", "(list)", 1), ("min()", "(numbers)", 1), ("max()", "(numbers)", 1), ("sum()", "(numbers)", 1), ("abs()", "(number)", 1), ("list()", "", 1), ("dict()", "", 1), ("isinstance()", "(thing, class)", 1)] {
        let label = n.trim_end_matches("()");
        if !all.iter().any(|a| a.label == label) {
            all.push(Suggestion { label: label.into(), detail: d.into(), text: String::new(), insert: n.into(), back });
        }
    }
    all.extend(["True", "False", "None", "return", "import", "from", "for", "while", "if", "elif", "else", "def", "class", "with", "try", "except", "finally", "not", "and", "or", "in", "is", "pass", "break", "continue", "raise", "global", "lambda", "yield"].iter().map(|w| plain(w, "")));
    Suggestions { items: fitting(word, all), ..none }
}

pub fn to_json(text: &str, cursor: usize, api: &Api) -> Value {
    let s = suggest(text, byte_of_utf16(text, cursor), api);
    let mut u = Utf16::new(text);
    let (start, end) = (u.at(s.start), u.at(s.end));
    json!({"start": start, "end": end, "items": s.items.iter().map(|i| json!({"label": i.label, "detail": i.detail, "text": i.text, "insert": i.insert, "back": i.back})).collect::<Vec<_>>()})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::tests::sample;

    /// `|` is the cursor
    fn at(t: &str) -> Vec<String> {
        let i = t.find('|').unwrap();
        suggest(&t.replace('|', ""), i, &sample()).items.into_iter().map(|s| s.label).collect()
    }

    #[test]
    fn behind_the_dot() {
        assert!(at("import orca\norca.host.|").contains(&"model".to_string()));
        assert_eq!(at("import orca\norca.host.mod|"), ["model", "Model", "ModelObject"]);
        assert_eq!(at("import orca\nfor o in orca.host.model().objects():\n    o.|\n"), ["name"]);
        assert!(at("import orca\nfor o in orca.host.model().objects():\n    print(o.|)\n").contains(&"name".to_string()));
        assert!(at("import orca\nx = orca.host.ExPolygon()\nx.|\nprint(1)\n").contains(&"rotate".to_string()));
        assert!(at("import orca\nx.|").is_empty());
        assert!(at("import orca\norca.host.model().objects().|").contains(&"sort".to_string()));
    }

    #[test]
    fn inside_methods() {
        let t = "import orca\nclass A(orca.slicing.SlicingPipelineCapabilityBase):\n    def __init__(self):\n        self.count = 0\n    def execute(self, ctx):\n        for layer in ctx.object.layers():\n            layer.|\n        return 1\n";
        assert!(at(t).contains(&"print_z".to_string()));
        assert!(at(&t.replace("layer.|", "ctx.st|")).contains(&"step".to_string()));
        assert!(at(&t.replace("layer.|", "self.|")).starts_with(&["count".to_string()]));
        assert!(at(&t.replace("layer.|", "self.get|")).contains(&"get_config".to_string()));
        assert!(at(&t.replace("layer.|", "la|")).contains(&"layer".to_string()));
        // on a new line at the end of the method
        assert!(at(&t.replace("layer.|", "pass").replace("        return 1\n", "        ct|")).contains(&"ctx".to_string()));
        assert!(!at("import orca\ndef f(inner):\n    pass\n\ninn|").contains(&"inner".to_string()));
    }

    #[test]
    fn quiet_where_nothing_helps() {
        for t in ["# pri|", "x = 'pri|'", "x = 'pri|", "12|", "|", "def pri|", "class A|", "import os as o|", "f'pri|'", "\u{1f600}|", "..|", "1.|"] {
            assert!(at(t).is_empty(), "{t}: {:?}", at(t));
        }
        assert!(at("f'{pri|}'").contains(&"print".to_string()));
        assert!(at("import js|").contains(&"json".to_string()));
    }

    #[test]
    fn cursor_goes_between_the_brackets() {
        let s = suggest("import orca\norca.host.ui.mes", 28, &sample());
        assert_eq!((s.items[0].insert.as_str(), s.items[0].back, &"import orca\norca.host.ui.mes"[s.start..s.end]), ("message()", 1, "mes"));
        let s = suggest("import orca\norca.host.model", 27, &sample());
        assert_eq!(s.items.iter().find(|i| i.label == "Model").map(|i| i.back), Some(0));
    }

    #[test]
    fn everywhere_in_a_text() {
        let t = "import orca\nclass A(orca.base):\n    def f(self, x=[a for a in 'b' if a]):\n        if x:\n            def g(): return self.f(x).y\n        return {x: f\"{x.y!r:>{x}}\"}\n";
        for i in 0..=t.len() {
            suggest(t, i, &sample());
            suggest(&t[..i], i, &sample());
        }
    }
}
