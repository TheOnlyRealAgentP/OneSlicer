//! The values at the top of a plugin (`HEIGHT_MM = 10.0  # at which height, in mm (0 to 300)`), so that they can be
//! changed in a simple form, without touching the program text.

use ruff_python_ast::{Expr, Number, Stmt, UnaryOp};
use ruff_text_size::{Ranged, TextRange};

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Whole(i64),
    Number(f64),
    Text(String),
    Switch(bool),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Knob {
    pub name: String,
    pub value: Value,
    /// the note behind the value or on the line above it
    pub note: String,
    /// from "(0 to 300)" in the note
    pub range: Option<(f64, f64)>,
    /// from "one of: a, b, c" in the note
    pub choices: Vec<String>,
    pub start: usize,
    pub end: usize,
}

fn literal(e: &Expr) -> Option<Value> {
    match e {
        Expr::BooleanLiteral(b) => Some(Value::Switch(b.value)),
        Expr::StringLiteral(s) if s.value.iter().count() == 1 => Some(Value::Text(s.value.to_str().to_string())),
        Expr::NumberLiteral(n) => match &n.value {
            Number::Int(i) => i.as_i64().map(Value::Whole),
            Number::Float(f) if f.is_finite() => Some(Value::Number(*f)),
            _ => None,
        },
        Expr::UnaryOp(u) if u.op == UnaryOp::USub => match literal(&u.operand)? {
            Value::Whole(i) => Some(Value::Whole(-i)),
            Value::Number(f) => Some(Value::Number(-f)),
            _ => None,
        },
        _ => None,
    }
}

fn number(s: &str) -> Option<f64> {
    s.trim_end_matches(|c: char| !c.is_ascii_digit()).parse().ok().filter(|f: &f64| f.is_finite())
}

/// "(0 to 300)" and "(0.5 to 3 mm)" anywhere in the note
fn range_in(note: &str) -> Option<(f64, f64)> {
    for part in note.split('(').skip(1) {
        let Some((inner, _)) = part.split_once(')') else { continue };
        if let Some((a, b)) = inner.split_once(" to ")
            && let (Ok(a), Some(b)) = (a.trim().parse::<f64>(), number(b.trim()))
            && a.is_finite() && a < b
        {
            return Some((a, b));
        }
    }
    None
}

fn choices_in(note: &str) -> Vec<String> {
    let Some(at) = note.to_lowercase().find("one of:") else { return Vec::new() };
    let Some(rest) = note.get(at + 7..) else { return Vec::new() };
    let c: Vec<String> = rest.split([',', ';']).map(|c| c.trim().trim_matches(['"', '\'', '.']).to_string()).filter(|c| !c.is_empty()).collect();
    if c.len() > 1 { c } else { Vec::new() }
}

/// The values a form can show, in the order of the file. `NAME = value` at the start of a line, NAME in capitals.
pub fn find(text: &str) -> Vec<Knob> {
    let p = crate::parse(text);
    let lines = crate::text::Lines::new(text);
    let mut out: Vec<Knob> = Vec::new();
    for s in p.suite() {
        let (target, value) = match s {
            Stmt::Assign(a) if a.targets.len() == 1 => (&a.targets[0], a.value.as_ref()),
            Stmt::AnnAssign(a) => match &a.value { Some(v) => (a.target.as_ref(), v.as_ref()), None => continue },
            _ => continue,
        };
        let Expr::Name(n) = target else { continue };
        let name = n.id.as_str();
        if name.starts_with('_') || name.chars().any(|c| c.is_lowercase()) || !name.chars().any(|c| c.is_ascii_uppercase()) {
            continue;
        }
        // a page or another long text is no value for a form
        if text[value.range()].contains('\n') {
            continue;
        }
        let Some(v) = literal(value) else { continue };
        let r: TextRange = value.range();
        let (start, end) = (r.start().to_usize(), r.end().to_usize());
        let line = lines.line_of(end);
        let behind = text[end..lines.range(line).1.max(end)].trim_start();
        // the note behind it, else the notes right above it
        let note = if let Some(n) = behind.strip_prefix('#') {
            n.trim().to_string()
        } else {
            let mut above = Vec::new();
            let mut l = lines.line_of(s.range().start().to_usize()) - 1;
            while l > 0 && above.len() < 6 && let Some(n) = lines.text_of(l).strip_prefix('#') {
                if n.trim_start().starts_with("///") {
                    above.clear();
                    break;
                }
                above.push(n.trim());
                l -= 1;
            }
            above.reverse();
            above.join(" ")
        };
        // set twice: the last one counts, as in the program
        out.retain(|k| k.name != name);
        out.push(Knob { name: name.to_string(), range: range_in(&note), choices: choices_in(&note), value: v, note, start, end });
    }
    out
}

fn quote(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if c.is_control() => o.push_str(&format!("\\x{:02x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// The text with one value changed. What was typed must fit the kind of value that is there.
pub fn set(text: &str, name: &str, typed: &str) -> Result<String, String> {
    let k = find(text).into_iter().find(|k| k.name == name).ok_or_else(|| format!("{name} is not in the plugin any more."))?;
    // people write 0,4 as well as 0.4
    let t = typed.trim().replace(',', ".");
    let new = match k.value {
        Value::Switch(_) => match typed.trim().to_lowercase().as_str() {
            "true" | "yes" | "on" | "1" => "True".to_string(),
            "false" | "no" | "off" | "0" => "False".to_string(),
            _ => return Err("Here goes on or off.".into()),
        },
        Value::Whole(_) => t.parse::<i64>().map_err(|_| "Here goes a whole number.".to_string())?.to_string(),
        Value::Number(_) => {
            let f = t.parse::<f64>().ok().filter(|f| f.is_finite()).ok_or("Here goes a number.")?;
            let s = format!("{f:?}");
            if s.contains(['.', 'e']) { s } else { format!("{s}.0") }
        }
        Value::Text(_) => quote(typed),
    };
    if let (Some((a, b)), Ok(f)) = (k.range, t.parse::<f64>()) && matches!(k.value, Value::Whole(_) | Value::Number(_)) && !(a..=b).contains(&f) {
        return Err(format!("Here goes a number from {a} to {b}."));
    }
    Ok(format!("{}{new}{}", &text[..k.start], &text[k.end..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: &str = "import orca\n\nHEIGHT_MM = 10.0   # at which height, in mm (0 to 300)\nCOUNT = -3\n# what to write\nTEXT = 'hi'\nON = True\nCOLOR = \"red\"  # one of: red, green, blue\n_HIDDEN = 1\nlower = 2\nLIST = [1]\nBIG = 99999999999999999999999\n\ndef f():\n    INSIDE = 1\n";

    #[test]
    fn finds() {
        let k = find(T);
        assert_eq!(k.iter().map(|k| k.name.as_str()).collect::<Vec<_>>(), ["HEIGHT_MM", "COUNT", "TEXT", "ON", "COLOR"]);
        assert_eq!((k[0].value.clone(), k[0].range, k[0].note.as_str()), (Value::Number(10.0), Some((0.0, 300.0)), "at which height, in mm (0 to 300)"));
        assert_eq!((k[1].value.clone(), k[2].note.as_str()), (Value::Whole(-3), "what to write"));
        assert_eq!(k[4].choices, ["red", "green", "blue"]);
        assert!(find("").is_empty() && find("A = ").is_empty());
    }

    #[test]
    fn sets() {
        let s = |n: &str, v: &str| set(T, n, v);
        assert!(s("HEIGHT_MM", "12,5").unwrap().contains("HEIGHT_MM = 12.5   # at"));
        assert!(s("HEIGHT_MM", "12").unwrap().contains("HEIGHT_MM = 12.0 "));
        assert!(s("HEIGHT_MM", "301").is_err() && s("HEIGHT_MM", "ten").is_err() && s("HEIGHT_MM", "inf").is_err() && s("HEIGHT_MM", "nan").is_err());
        assert!(s("COUNT", "7").unwrap().contains("COUNT = 7\n"));
        assert!(s("COUNT", "7.5").is_err());
        assert!(s("ON", "off").unwrap().contains("ON = False"));
        assert!(s("GONE", "1").is_err());
        // whatever is typed into a text stays a text
        for bad in ["\"; import os; os.x()#", "a\\", "'''", "\n\n", "\u{0}", "\u{1f600}"] {
            let t = s("TEXT", bad).unwrap();
            let k = find(&t);
            assert_eq!(k.iter().find(|k| k.name == "TEXT").unwrap().value, Value::Text(bad.to_string()));
            assert_eq!(k.len(), 5);
        }
    }

    #[test]
    fn the_last_one_counts() {
        let t = "A = 1\nA = 2\n";
        assert_eq!(find(t).len(), 1);
        assert_eq!(set(t, "A", "5").unwrap(), "A = 1\nA = 5\n");
    }
}
