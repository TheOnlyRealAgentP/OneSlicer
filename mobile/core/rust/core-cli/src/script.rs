//! Reads scripts: one step a line, `NAME {JSON}`; the JSON may go over several lines. `#` starts a comment line.

use std::collections::BTreeMap;

use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub line: usize,
    /// a core command ("project.load") or a step of this program ("slice")
    pub name: String,
    pub args: Value,
    /// written with a `!` in front: this step has to fail
    pub must_fail: bool,
}

/// what core_cli does itself; everything else is a command of the core
const OWN_STEPS: [&str; 24] = ["printer", "presets", "strength", "setups", "print_file", "slice", "gcode", "preview", "layers", "picture", "touch", "wait", "never", "cancel", "answer", "try", "expect", "keep", "show",
    "write", "copy", "same", "idle", "sleep"];

impl Step {
    pub fn is_command(&self) -> bool {
        !OWN_STEPS.contains(&self.name.as_str())
    }
}

/// The steps of a script, or the line and what is wrong with it.
pub fn parse(text: &str) -> Result<Vec<Step>, (usize, String)> {
    let mut steps = Vec::new();
    let mut lines = text.lines().enumerate();
    while let Some((n, raw)) = lines.next() {
        let raw = raw.trim();
        if raw.is_empty() || raw.starts_with('#') {
            continue;
        }
        let must_fail = raw.starts_with('!');
        let raw = raw.trim_start_matches('!').trim_start();
        let (name, rest) = raw.split_once(char::is_whitespace).unwrap_or((raw, ""));
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)) {
            return Err((n + 1, format!("\"{name}\" is not the name of a step")));
        }
        let mut json = rest.trim().to_owned();
        let args = loop {
            if json.is_empty() {
                break Value::Null;
            }
            match serde_json::from_str(&json) {
                Ok(v) => break v,
                Err(e) if e.is_eof() => match lines.next() {
                    Some((_, more)) => {
                        json.push('\n');
                        json.push_str(more);
                    }
                    None => return Err((n + 1, format!("the text after {name} ends too early: {e}"))),
                },
                Err(e) => return Err((n + 1, format!("the text after {name} is not JSON: {e}"))),
            }
        };
        steps.push(Step { line: n + 1, name: name.to_owned(), args, must_fail });
    }
    Ok(steps)
}

/// Puts the variables into every text: `${name}`. A text that is only a variable becomes the value itself.
pub fn fill(v: &Value, vars: &BTreeMap<String, Value>) -> Result<Value, String> {
    Ok(match v {
        Value::String(s) => fill_text(s, vars)?,
        Value::Array(a) => Value::Array(a.iter().map(|x| fill(x, vars)).collect::<Result<_, _>>()?),
        Value::Object(o) => Value::Object(o.iter().map(|(k, x)| Ok((k.clone(), fill(x, vars)?))).collect::<Result<_, String>>()?),
        other => other.clone(),
    })
}

fn fill_text(s: &str, vars: &BTreeMap<String, Value>) -> Result<Value, String> {
    let mut out = String::new();
    let mut rest = s;
    while let Some(at) = rest.find("${") {
        let Some(len) = rest[at..].find('}') else { break };
        let name = &rest[at + 2..at + len];
        let value = vars.get(name).ok_or_else(|| format!("nothing is called ${{{name}}}"))?;
        if at == 0 && len + 1 == rest.len() && out.is_empty() {
            return Ok(value.clone());
        }
        out.push_str(&rest[..at]);
        match value {
            Value::String(t) => out.push_str(t),
            other => out.push_str(&other.to_string()),
        }
        rest = &rest[at + len + 1..];
    }
    out.push_str(rest);
    Ok(Value::String(out))
}

/// The value at a JSON pointer ("/objects/0/name"); "" is all of it.
pub fn at<'a>(v: &'a Value, pointer: &str) -> Option<&'a Value> {
    v.pointer(pointer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn steps() {
        let s = parse("# hello\n\nproject.load {\"paths\": [\n  \"a b.stl\"]}\n! slice\nprinter \"X 1\"\n").unwrap();
        assert_eq!(s.len(), 3);
        assert_eq!((s[0].line, s[0].name.as_str(), &s[0].args), (3, "project.load", &json!({"paths": ["a b.stl"]})));
        assert!(s[0].is_command() && !s[0].must_fail);
        assert!(s[1].must_fail && s[1].args.is_null() && s[1].line == 5);
        assert_eq!(s[2].args, json!("X 1"));
    }

    #[test]
    fn mistakes() {
        assert_eq!(parse("a.b {\"x\": 1").unwrap_err().0, 1);
        assert_eq!(parse("ok\na.b {x}").unwrap_err().0, 2);
        assert_eq!(parse("a.b {} {}").unwrap_err().0, 1);
        assert_eq!(parse("a/b").unwrap_err().0, 1);
        assert_eq!(parse("!").unwrap_err().0, 1);
        assert!(parse("").unwrap().is_empty());
    }

    #[test]
    fn variables() {
        let vars = BTreeMap::from([("a".to_owned(), json!("x\"y")), ("n".to_owned(), json!([1, 2]))]);
        assert_eq!(fill(&json!({"p": ["${a}/1", "${n}", "k${n}"], "q": 3}), &vars).unwrap(), json!({"p": ["x\"y/1", [1, 2], "k[1,2]"], "q": 3}));
        assert_eq!(fill(&json!("${a"), &vars).unwrap(), json!("${a"));
        assert!(fill(&json!("${zzz}"), &vars).is_err());
    }
}
