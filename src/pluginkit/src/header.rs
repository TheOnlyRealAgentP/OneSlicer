//! The block at the top of a plugin file that says what it is called, who made it and which version it is:
//!
//! ```text
//! # /// script
//! # requires-python = ">=3.12"
//! #
//! # [tool.orcaslicer.plugin]
//! # name = "Pause at a height"
//! # author = "Kim"
//! # ///
//! ```
//!
//! The slicer reads it line by line (PluginFsUtils.cpp), so this reads it the same way and writes only what both that
//! reader and a real TOML reader understand.

const OPEN: &str = "# /// script";
const CLOSE: &str = "# ///";
const SECTION: &str = "[tool.orcaslicer.plugin]";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Header {
    pub found: bool,
    pub name: String,
    pub description: String,
    pub author: String,
    pub version: String,
    pub kind: String,
    /// name of a drawing of the app (our own key, other slicers skip it)
    pub icon: String,
    pub requires_python: String,
    pub dependencies: Vec<String>,
    /// lines (from 1) that the slicer will not read the way they are meant, with the reason
    pub odd: Vec<(usize, String)>,
}

/// What a person can change in the form above the editor.
pub const EDITABLE: [&str; 5] = ["name", "description", "author", "version", "icon"];

fn longest(key: &str) -> usize {
    match key { "description" => 400, "version" => 24, "icon" => 40, _ => 80 }
}

/// Makes a value safe to write: one line, no signs that end the text early, not endless.
pub fn clean(key: &str, value: &str) -> String {
    let mut s = String::new();
    for c in value.chars() {
        s.push(match c { '"' => '\'', '\\' => '/', c if c.is_control() || c == '\u{2028}' || c == '\u{2029}' => ' ', c => c });
    }
    if key == "name" {
        s = s.replace(';', ","); // the slicer keeps names in lists that ';' separates
    }
    let s: String = s.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    s.chars().take(longest(key)).collect::<String>().trim().to_string()
}

fn unquote(v: &str) -> &str {
    let b = v.as_bytes();
    if b.len() >= 2 && (b[0] == b'"' || b[0] == b'\'') && b[b.len() - 1] == b[0] { &v[1..v.len() - 1] } else { v }
}

/// `["a", 'b>=2']` -> a, b>=2. A comma inside quotes does not separate (extras: "x[a,b]").
fn list(v: &str) -> Vec<String> {
    let inner = v.trim().strip_prefix('[').unwrap_or(v).trim_end();
    let inner = inner.strip_suffix(']').unwrap_or(inner);
    let mut out = Vec::new();
    let mut quote = None;
    let mut item = String::new();
    for c in inner.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c == ',' => out.push(std::mem::take(&mut item)),
            _ => item.push(c),
        }
    }
    out.push(item);
    out.iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

struct Line<'a> {
    start: usize,
    end: usize, // without the line end
    text: &'a str,
}

fn lines(text: &str) -> Vec<Line<'_>> {
    let mut out = Vec::new();
    let mut at = 0;
    for l in text.split_inclusive('\n') {
        let t = l.strip_suffix('\n').unwrap_or(l);
        let t = t.strip_suffix('\r').unwrap_or(t);
        out.push(Line { start: at, end: at + t.len(), text: t });
        at += l.len();
    }
    out
}

/// The part of a header line after "# ", or None when the slicer skips the line.
fn content(line: &str) -> Option<&str> {
    match line.as_bytes() {
        b"#" => Some(""),
        [b'#', b' ' | b'\t', ..] => Some(line[2..].trim_matches([' ', '\t'])),
        _ => None,
    }
}

pub fn read(text: &str) -> Header {
    let mut h = Header::default();
    let (mut inside, mut plugin, mut deps) = (false, false, false);
    for (n, l) in lines(text).iter().enumerate() {
        if !inside {
            if l.text == OPEN {
                (inside, plugin, deps) = (true, false, false);
                h.found = true;
            }
            continue;
        }
        if l.text == CLOSE {
            inside = false;
            continue;
        }
        let Some(c) = content(l.text) else {
            h.odd.push((n + 1, "This line is inside the plugin's title block but does not start with “# ”.".into()));
            continue;
        };
        if c.is_empty() || c.starts_with('#') {
            continue;
        }
        if deps {
            if c == "]" {
                deps = false;
            } else {
                h.dependencies.extend(list(c));
            }
            continue;
        }
        if c.starts_with('[') {
            plugin = c == SECTION;
            continue;
        }
        let Some((k, v)) = c.split_once('=') else {
            h.odd.push((n + 1, "This line of the title block should look like: name = \"text\"".into()));
            continue;
        };
        let (k, v) = (k.trim_end(), v.trim());
        if !plugin {
            match k {
                "requires-python" => h.requires_python = unquote(v).to_string(),
                "dependencies" if v == "[" => deps = true,
                "dependencies" => h.dependencies = list(v),
                _ => {}
            }
            continue;
        }
        let q = v.as_bytes().first().filter(|q| matches!(**q, b'"' | b'\''));
        if matches!(k, "name" | "description" | "author" | "version" | "type" | "icon") && (v.len() < 2 || q.is_none() || v.as_bytes().last() != q) {
            h.odd.push((n + 1, format!("The {} must stand between quotes, with nothing after them.", if k == "type" { "kind" } else { k })));
        }
        let v = unquote(v).to_string();
        match k {
            "name" => h.name = v,
            "description" => h.description = v,
            "author" => h.author = v,
            "version" => h.version = v,
            "type" => h.kind = v,
            "icon" => h.icon = v,
            _ => {}
        }
    }
    if inside {
        h.odd.push((lines(text).iter().position(|l| l.text == OPEN).unwrap_or(0) + 1, "The title block is not closed: the line “# ///” is missing.".into()));
    }
    h
}

/// The text with one value of the title block changed or added. Everything else stays as it was.
pub fn set(text: &str, key: &str, value: &str) -> String {
    if !EDITABLE.contains(&key) && key != "type" {
        return text.to_string();
    }
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let new = format!("# {key} = \"{}\"", clean(key, value));
    let ls = lines(text);
    let open = ls.iter().position(|l| l.text == OPEN);
    let close = open.and_then(|o| ls[o + 1..].iter().position(|l| l.text == CLOSE).map(|c| o + 1 + c));
    let (Some(open), Some(close)) = (open, close) else {
        if open.is_some() {
            return text.to_string(); // a block that never ends: nothing safe to do, the check tells about it
        }
        // no block yet: at the top, below "#!" and "# coding" lines and a byte order mark
        let mut at = if text.starts_with('\u{feff}') { 3 } else { 0 };
        for l in ls.iter().take(2) {
            if l.text.trim_start_matches('\u{feff}').starts_with("#!") || (l.text.starts_with('#') && l.text.contains("coding")) {
                at = text[l.end..].find('\n').map_or(text.len(), |n| l.end + n + 1);
            }
        }
        let block = [OPEN, "# requires-python = \">=3.12\"", "#", &format!("# {SECTION}"), &new, CLOSE].join(eol);
        // (the slicer compares whole lines: the block cannot start behind the byte order mark)
        let gap = if at > 0 && !text[..at].ends_with('\n') { eol } else { "" };
        return format!("{}{gap}{block}{eol}{}", &text[..at], &text[at..]);
    };
    let mut plugin = None; // the last line of the plugin's part
    let mut inside = false;
    for (i, l) in ls.iter().enumerate().take(close).skip(open + 1) {
        let Some(c) = content(l.text) else { continue };
        if c.starts_with('[') {
            inside = c == SECTION;
            if inside {
                plugin = Some(i);
            }
            continue;
        }
        if inside && !c.is_empty() {
            plugin = Some(i);
            if c.split_once('=').is_some_and(|(k, _)| k.trim_end() == key) {
                return format!("{}{new}{}", &text[..l.start], &text[l.end..]);
            }
        }
    }
    match plugin {
        Some(i) => format!("{}{eol}{new}{}", &text[..ls[i].end], &text[ls[i].end..]),
        None => format!("{}#{eol}# {SECTION}{eol}{new}{eol}{}", &text[..ls[close].start], &text[ls[close].start..]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: &str = "# /// script\n# requires-python = \">=3.12\"\n# dependencies = [\"numpy\", 'x[a,b]>=1']\n#\n# [tool.orcaslicer.plugin]\n# name = \"Twist\"\n# author = 'Kim'\n# version = \"0.1\"\n# type = \"slicing-pipeline\"\n# ///\nimport orca\n";

    #[test]
    fn reads() {
        let h = read(T);
        assert!(h.found && h.odd.is_empty(), "{h:?}");
        assert_eq!((h.name.as_str(), h.author.as_str(), h.version.as_str(), h.kind.as_str()), ("Twist", "Kim", "0.1", "slicing-pipeline"));
        assert_eq!(h.dependencies, ["numpy", "x[a,b]>=1"]);
        assert_eq!(read(&T.replace('\n', "\r\n")), h);
        assert!(!read("import orca\n").found && !read("").found);
        // several lines of packages
        let m = read("# /// script\n# dependencies = [\n#   \"a\",\n#   'b>1',\n# ]\n# [tool.orcaslicer.plugin]\n# name = \"n\"\n# ///\n");
        assert_eq!((m.dependencies, m.name), (vec!["a".to_string(), "b>1".into()], "n".to_string()));
    }

    #[test]
    fn tells_about_odd_lines() {
        assert_eq!(read("# /// script\n# [tool.orcaslicer.plugin]\n# name = Twist\n# ///\n").odd.len(), 1);
        assert_eq!(read("# /// script\n# [tool.orcaslicer.plugin]\n# name = \"Twist\" # hi\n# ///\n").odd.len(), 1);
        assert_eq!(read("# /// script\nname = 1\n# hello\n# ///\n").odd.len(), 2);
        assert_eq!(read("x = 1\n# /// script\n# [tool.orcaslicer.plugin]\n").odd, [(2, "The title block is not closed: the line “# ///” is missing.".to_string())]);
    }

    #[test]
    fn changes_one_value() {
        let t = set(T, "name", "My \"best\"; one\n\\o/");
        assert_eq!(read(&t).name, "My 'best', one /o/");
        assert_eq!(t.lines().count(), T.lines().count());
        assert_eq!(read(&set(T, "description", "Twists")).description, "Twists");
        let t = set(&set(T, "description", "a"), "description", "b");
        assert_eq!((read(&t).description.as_str(), t.matches("description").count()), ("b", 1));
        assert_eq!(set(T, "dependencies", "evil"), T); // only what the form shows
        // Windows line ends stay
        let w = set(&T.replace('\n', "\r\n"), "icon", "wave");
        assert!(!w.replace("\r\n", "").contains('\n'));
        assert_eq!(read(&w).icon, "wave");
    }

    #[test]
    fn makes_a_missing_block() {
        for t in ["", "import orca\n", "#!/usr/bin/python3\n# -*- coding: utf-8 -*-\nimport orca\n", "\u{feff}import orca\n", "#!x"] {
            let n = set(t, "name", "A");
            let h = read(&n);
            assert!(h.name == "A" && h.odd.is_empty(), "{t:?} -> {n:?}");
            assert_eq!(set(&n, "name", "B").replace("\"B\"", "\"A\""), n);
        }
        let n = set("# /// script\n# dependencies = [\"a\"]\n# ///\nx\n", "author", "Kim");
        assert_eq!((read(&n).author.as_str(), read(&n).dependencies.len()), ("Kim", 1));
        assert_eq!(set("# /// script\n", "author", "Kim"), "# /// script\n");
    }

    #[test]
    fn long_values_are_cut() {
        assert_eq!(clean("name", &"x".repeat(999)).len(), 80);
        assert_eq!(clean("version", "\u{0}\u{7}"), "");
    }
}
