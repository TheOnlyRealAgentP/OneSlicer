//! Error messages of a running plugin, in plain words, with the line they belong to.

use crate::api::plain_type;
use serde_json::{Value, json};

#[derive(Debug, Default, PartialEq)]
pub struct Trouble {
    /// "ValueError"
    pub kind: String,
    /// Python's own words
    pub message: String,
    pub plain: String,
    /// line in the plugin's file, 0: unknown
    pub line: usize,
    /// file name, line, function: the last call first
    pub calls: Vec<(String, usize, String)>,
    pub stopped: bool,
}

fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// Both ways the slicer writes them: `At:\n  file(12): execute` and `File "file", line 12, in execute`.
fn calls(text: &str) -> Vec<(String, usize, String)> {
    let mut out = Vec::new();
    let mut python = false;
    for l in text.lines() {
        let t = l.trim();
        if let Some(r) = t.strip_prefix("File \"") {
            let Some((file, r)) = r.split_once('"') else { continue };
            let Some(r) = r.split_once("line ").map(|r| r.1) else { continue };
            let n: String = r.chars().take_while(char::is_ascii_digit).collect();
            let f = r.split_once("in ").map_or("", |f| f.1);
            out.push((file.to_string(), n.parse().unwrap_or(0), f.trim().to_string()));
            python = true;
        } else if let Some((head, f)) = t.rsplit_once("): ")
            && let Some((file, n)) = head.rsplit_once('(')
            && let Ok(n) = n.parse::<usize>()
        {
            out.push((file.to_string(), n, f.trim().to_string()));
        }
    }
    if python {
        out.reverse(); // Python writes the first call first
    }
    out
}

fn between<'a>(s: &'a str, a: &str, b: &str) -> Option<&'a str> {
    let i = s.find(a)? + a.len();
    s[i..].find(b).map(|e| &s[i..i + e])
}

fn plain(kind: &str, m: &str, file: &str) -> String {
    let guess = between(m, "Did you mean: '", "'").map(|g| format!(" Did you mean “{g}”?")).unwrap_or_default();
    let quoted = between(m, "'", "'").unwrap_or("");
    match kind {
        "NameError" | "UnboundLocalError" if m.contains("is not defined") => format!("“{quoted}” is not known here.{guess}"),
        "UnboundLocalError" => format!("“{quoted}” is used before it has a value."),
        "AttributeError" if m.contains("has no attribute") => {
            let attr = m.rsplit("has no attribute '").next().and_then(|r| r.split('\'').next()).unwrap_or("");
            let owner = quoted.rsplit('.').next().unwrap_or(quoted);
            if owner == "NoneType" { format!("There is nothing here (None), so “{attr}” cannot be asked for. Check for “is not None” first.") } else { format!("“{owner}” has no “{attr}”.{guess}") }
        }
        _ if m.contains("Unable to cast Python instance") && m.contains("ExecutionResult") => "“execute” did not give back an orca.ExecutionResult. It must end with “return orca.ExecutionResult.success(…)”.".into(),
        _ if m.contains("Unable to cast Python instance") => "A function gave back something of the wrong kind. “execute” must end with “return orca.ExecutionResult.success(…)”, “get_name” and “get_ui” must give back a text.".into(),
        "TypeError" if m.contains("incompatible function arguments") || m.contains("incompatible constructor arguments") => {
            let f = m.split('(').next().unwrap_or("").trim();
            let want = m.lines().find_map(|l| l.trim().strip_prefix("1. ")).and_then(|l| l.split_once('(')).and_then(|l| l.1.rsplit_once(')')).map(|l| l.0.to_string()).unwrap_or_default();
            let want: Vec<String> = want.split(", ").filter(|p| !p.starts_with("self:") && !p.is_empty()).map(|p| p.split_once(':').map_or(p.to_string(), |(n, t)| if n.starts_with("arg") { plain_type(t.split(" = ").next().unwrap_or(t)) } else { format!("{n} ({})", plain_type(t.split(" = ").next().unwrap_or(t))) })).collect();
            if want.is_empty() { format!("“{f}” takes nothing between the brackets.") } else { format!("“{f}” got values it cannot work with. It wants: {}.", want.join(", ")) }
        }
        "TypeError" if m.contains("missing") && m.contains("argument") => format!("“{}” needs more values between the brackets: {}.", m.split('(').next().unwrap_or("").rsplit('.').next().unwrap_or(""), m.split_once(": ").map_or("", |x| x.1).replace('\'', "")),
        "TypeError" if m.contains("takes") && m.contains("given") => format!("“{}” got too many values between the brackets.", m.split('(').next().unwrap_or("").rsplit('.').next().unwrap_or("")),
        "TypeError" if m.contains("unsupported operand type") || m.contains("can only concatenate") || m.contains("must be str, not") => "Here a number and a text (or nothing) are mixed. Use str(…) to make a text, float(…) to make a number.".into(),
        "TypeError" if m.contains("is not callable") => format!("“{quoted}” is not a function: the round brackets behind it are too much."),
        "TypeError" if m.contains("is not iterable") => format!("“{quoted}” is not a list, so “for … in …” cannot go through it. Are the brackets “()” missing behind a function?"),
        "TypeError" if m.contains("is not subscriptable") => format!("“{quoted}” is not a list, so “[…]” cannot pick something from it."),
        "ZeroDivisionError" => "Something is divided by zero.".into(),
        "IndexError" => "The list is shorter than that: there is no entry with this number.".into(),
        "KeyError" => format!("There is no entry “{}” in this table.", m.trim_matches('\'')),
        "ValueError" if m.contains("could not convert string to float") || m.contains("invalid literal for int") => format!("The text “{}” is not a number.", m.rsplit(": ").next().unwrap_or("").trim_matches('\'')),
        "ModuleNotFoundError" | "ImportError" if m.contains("numpy is required") => "This function needs the package numpy. Add “# dependencies = [\"numpy\"]” to the title block at the top.".into(),
        "ModuleNotFoundError" => format!("The package “{quoted}” is not there. If it exists, name it in the title block at the top: # dependencies = [\"{quoted}\"]"),
        "ImportError" => format!("“{quoted}” cannot be found in this package.{guess}"),
        "FileNotFoundError" => format!("The file “{}” does not exist.", file_name(m.rsplit(": ").next().unwrap_or("").trim_matches('\''))),
        "PermissionError" if m.contains("audited operation") => {
            let what = between(m, "\"", "\"").unwrap_or("");
            let target = m.rsplit(": ").next().unwrap_or("");
            let words = if what.starts_with("socket") || what.starts_with("http") || what.starts_with("urllib") { "use the network" } else if what.contains("thread") { "work in the background" } else if what.contains("Popen") || what.contains("exec") || what.contains("spawn") || what.contains("system") { "start a program" } else { "open a file" };
            let t = if target.contains("permission") || target.len() > 80 { String::new() } else { format!(" ({})", file_name(target)) };
            if m.contains("denied") { format!("The plugin tried to {words} that is off limits for plugins{t}.") } else { format!("The plugin was not allowed to {words}{t}. If you said yes just now, run it again.") }
        }
        "PermissionError" => "The system does not allow to open this file.".into(),
        "MemoryError" => "The plugin wanted more memory than it may have.".into(),
        "RecursionError" => "A function calls itself again and again without an end.".into(),
        "UnicodeDecodeError" => "This file is not a plain text. Open it with open(…, errors=\"replace\") or as “rb”.".into(),
        "SyntaxError" | "IndentationError" | "TabError" => format!("Python cannot read the file: {}.", m.split(" (").next().unwrap_or(m)),
        "SystemExit" => "The plugin ended itself with sys.exit(). Use “return” to stop early.".into(),
        "PluginStopped" | "KeyboardInterrupt" => "The plugin was stopped.".into(),
        "EOFError" => "Nobody can answer input() here.".into(),
        _ if m.contains("did not register a package class") || m.contains("decorate it with @orca.plugin") => "The part that signs the plugin in is missing: a class with “@orca.plugin” above it at the end of the file.".into(),
        _ if m.contains("did not register any capabilities") => "The plugin does not sign in any part: “orca.register_capability(…)” is missing.".into(),
        _ if m.contains("permission request denied") => "You said no to what it asked for, so it stays off. Turn it on again to be asked again.".into(),
        _ if m.contains("Tried to call pure virtual function") => format!("“{}” is missing in a class of the plugin.", between(m, "::", "\"").unwrap_or("a method").rsplit("::").next().unwrap_or("")),
        _ if m.contains("Capability name must not contain") => "The name that get_name gives must not have a “;” in it.".into(),
        _ if m.contains("collision") => format!("Another plugin already has a part with this name ({}). Change the name in get_name.", if quoted.is_empty() { file } else { quoted }),
        _ => String::new(),
    }
}

/// The slicer could not get the packages a plugin needs ("uv pip install failed ...", with pip's own words).
fn installer(text: &str) -> Option<String> {
    let at = text.find("uv pip install ")?;
    let t = &text[at..];
    if t.starts_with("uv pip install timed out") {
        return Some("Fetching the packages this plugin needs took too long. Turn it on again when the connection is better.".into());
    }
    let has = |l: &[&str]| l.iter().any(|w| t.contains(w));
    if has(&["NewConnectionError", "NameResolutionError", "ConnectTimeout", "ConnectionError", "Network is unreachable", "No address associated", "Temporary failure in name resolution", "Failed to establish", "ReadTimeout", "dns error", "failed to lookup", "error sending request", "client error (Connect)"]) {
        return Some("This plugin needs packages that have to be fetched once, and there is no connection to the internet. Go online and turn it on again.".into());
    }
    if let Some(name) = t.split("No matching distribution found for ").nth(1).and_then(|r| r.split_whitespace().next()) {
        return Some(format!("The package “{name}”, which this plugin needs, does not exist for Android. So it cannot run here."));
    }
    // uv, on Linux: "Because foo was not found in the package registry ..."
    if let Some(name) = t.split(" was not found in the package registry").next().filter(|b| b.len() < t.len()).and_then(|b| b.split_whitespace().last()) {
        return Some(format!("The package “{name}”, which this plugin needs, does not exist."));
    }
    if has(&["No space left", "Errno 28"]) {
        return Some("There is no room left on this device for the packages this plugin needs.".into());
    }
    Some("The packages this plugin needs could not be installed.".into())
}

/// Takes an error text apart. `file`: name of the plugin's file, to find the line that belongs to it.
pub fn explain(text: &str, file: &str) -> Trouble {
    if let Some(plain) = installer(text) {
        return Trouble { kind: "Packages".into(), message: text.lines().rfind(|l| l.contains("ERROR")).unwrap_or("").trim().into(), plain, ..Trouble::default() };
    }
    let calls = calls(text);
    // the first line that looks like "SomethingError: words"; the slicer puts its own words in front of it
    let head = text.split("\n\nAt:").next().unwrap_or(text).split("\nTraceback (most").next().unwrap_or(text).trim();
    let mut kind = String::new();
    let mut message = head.to_string();
    let mut from = 0;
    for part in head.split(": ") {
        let w = part.rsplit([' ', '\n']).next().unwrap_or(part);
        let w = w.rsplit('.').next().unwrap_or(w).trim_end_matches(':');
        if w.len() > 3 && w.starts_with(|c: char| c.is_ascii_uppercase()) && w.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            && (w.ends_with("Error") || w.ends_with("Exit") || w.ends_with("Interrupt") || w.ends_with("Stopped") || w.ends_with("Exception") || w.ends_with("Warning") || w == "StopIteration")
        {
            kind = w.to_string();
            message = head.get(from + part.len() + 2..).unwrap_or("").trim().to_string();
            break;
        }
        from += part.len() + 2;
    }
    let stem = file_name(file);
    let mut line = calls.iter().find(|c| file_name(&c.0) == stem).map_or(0, |c| c.1);
    // "invalid syntax (My_plugin.py, line 3)"
    if let Some(n) = message.rsplit_once(&format!("({stem}, line ")).and_then(|r| r.1.split(')').next()).and_then(|n| n.parse().ok()) {
        line = n;
    }
    let p = plain(&kind, &message, stem);
    let first = message.lines().next().unwrap_or("").to_string();
    let plain = if !p.is_empty() { p } else if first.is_empty() { format!("The plugin stopped with an error{}.", if kind.is_empty() { String::new() } else { format!(" ({kind})") }) } else { first };
    let stopped = matches!(kind.as_str(), "PluginStopped" | "KeyboardInterrupt");
    Trouble { kind, message, plain, line, calls: calls.into_iter().map(|c| (file_name(&c.0).to_string(), c.1, c.2)).collect(), stopped }
}

impl Trouble {
    /// For a message that has to say which plugin it was.
    pub fn sentence(&self, name: &str) -> String {
        match (self.stopped, self.line) {
            (true, _) => format!("The plugin “{name}” was stopped."),
            (_, 0) => format!("The plugin “{name}”: {}", self.plain),
            (_, n) => format!("The plugin “{name}”, line {n}: {}", self.plain),
        }
    }

    pub fn to_json(&self, name: &str) -> Value {
        json!({"sentence": self.sentence(name), "kind": self.kind, "message": self.message, "text": self.plain, "line": self.line, "stopped": self.stopped,
               "calls": self.calls.iter().map(|c| json!({"file": c.0, "line": c.1, "function": c.2})).collect::<Vec<_>>()})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_ways_to_write_a_place() {
        let t = explain("NameError: name 'pritn' is not defined. Did you mean: 'print'?\n\nAt:\n  /data/x/Twist.py(12): helper\n  /data/x/Twist.py(20): execute\n", "Twist.py");
        assert_eq!((t.kind.as_str(), t.line, t.plain.as_str()), ("NameError", 12, "“pritn” is not known here. Did you mean “print”?"));
        assert_eq!(t.calls.len(), 2);
        let t = explain("Failed to load plugin module: Failed to import module: ZeroDivisionError: division by zero\nTraceback (most recent call last):\n  File \"/d/Twist.py\", line 3, in <module>\n  File \"/usr/lib/other.py\", line 9, in f", "/d/Twist.py");
        assert_eq!((t.kind.as_str(), t.line, t.plain.as_str()), ("ZeroDivisionError", 3, "Something is divided by zero."));
        assert_eq!(t.calls[0], ("other.py".to_string(), 9, "f".to_string()));
        let t = explain("Failed to import module: SyntaxError: '(' was never closed (Twist.py, line 7)", "Twist.py");
        assert_eq!((t.line, t.plain.as_str()), (7, "Python cannot read the file: '(' was never closed."));
    }

    #[test]
    fn known_ones() {
        let p = |t: &str| explain(t, "T.py").plain;
        assert!(p("AttributeError: 'orca.host.Layer' object has no attribute 'printz'. Did you mean: 'print_z'?").contains("“Layer” has no “printz”. Did you mean “print_z”?"));
        assert!(p("AttributeError: 'NoneType' object has no attribute 'layers'").contains("nothing here"));
        assert!(p("Unable to cast Python instance of type <class 'NoneType'> to C++ type 'Slic3r::ExecutionResult'").starts_with("“execute” did not"));
        assert!(p("Unable to cast Python instance to C++ type (#define PYBIND11_DETAILED_ERROR_MESSAGES or compile in debug mode for details)").contains("wrong kind"));
        assert!(p("TypeError: message(): incompatible function arguments. The following argument types are supported:\n    1. message(text: str, title: str = 'OrcaSlicer') -> str\n\nInvoked with: 5").contains("It wants: text (text), title (text)."));
        assert!(p("PermissionError: Plugin attempted audited operation \"open\" without permission: denied path: /data/user/0/x/OrcaSlicer.conf").contains("off limits"));
        assert!(p("PermissionError: Plugin attempted audited operation \"socket.connect\" without permission: audit permission required").contains("use the network"));
        assert_eq!(p("ValueError: my own words"), "my own words");
        assert_eq!(p("KeyError: 'x'"), "There is no entry “x” in this table.");
        assert_eq!(p("something else"), "something else");
        assert_eq!(p(""), "The plugin stopped with an error.");
        assert!(explain("KeyboardInterrupt: ", "T.py").stopped && explain("PluginStopped: x", "").stopped);
    }

    #[test]
    fn packages() {
        let p = |t: &str| explain(&format!("uv pip install failed (exit code 1): {t}"), "T.py");
        assert!(p("WARNING: Retrying (Retry(total=0)) after connection broken by 'NewConnectionError(...: [Errno 7] No address associated with hostname')': /simple/numpy/\nERROR: Could not find a version that satisfies the requirement numpy (from versions: none)\nERROR: No matching distribution found for numpy").plain.contains("no connection"));
        let t = p("ERROR: Could not find a version that satisfies the requirement foo>=2 (from versions: none)\nERROR: No matching distribution found for foo>=2");
        assert!(t.plain.contains("“foo>=2”") && t.message.contains("No matching") && t.line == 0);
        assert!(p("error: Request failed after 3 retries\n  Caused by: client error (Connect)\n  Caused by: dns error").plain.contains("no connection"));
        assert!(p("No solution found when resolving dependencies:\nBecause foo was not found in the package registry and you require foo").plain.contains("“foo”"));
        assert!(explain("uv pip install timed out after 120s", "").plain.contains("too long"));
        assert!(p("something else").plain.contains("could not be installed"));
    }

    #[test]
    fn sentences() {
        let t = explain("ValueError: too thin\n\nAt:\n  T.py(9): execute\n", "T.py");
        assert_eq!(t.sentence("Twist"), "The plugin “Twist”, line 9: too thin");
        assert_eq!(explain("PluginStopped: ", "T.py").sentence("Twist"), "The plugin “Twist” was stopped.");
        assert_eq!(explain("too thin", "T.py").sentence("Twist"), "The plugin “Twist”: too thin");
    }

    #[test]
    fn odd_ones() {
        for t in ["At:\n  (", "File \"", "File \"a\", line x", "a(5", "): ", ": : :", "Error: ", "\n\nAt:\n", "XError"] {
            explain(t, "");
        }
    }
}
