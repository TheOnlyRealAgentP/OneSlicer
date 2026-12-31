//! What a key does in the editor: a new line starts at the right place, Tab moves lines, brackets come in pairs.

use crate::text::{Utf16, byte_of_utf16, utf16_len};
use ruff_python_ast::token::TokenKind;
use ruff_text_size::Ranged;
use serde_json::{Value, json};

pub const STEP: usize = 4;

/// Replace `start..end` by `new`, then select `from..to` (all in UTF-16 units; from and to in the new text).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub start: usize,
    pub end: usize,
    pub new: String,
    pub from: usize,
    pub to: usize,
}

impl Edit {
    pub fn to_json(&self) -> Value {
        json!({"start": self.start, "end": self.end, "new": self.new, "from": self.from, "to": self.to})
    }
}

fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |n| n + 1)
}

fn line_end(text: &str, at: usize) -> usize {
    let e = text[at..].find('\n').map_or(text.len(), |n| at + n);
    if text[..e].ends_with('\r') && e > at { e - 1 } else { e }
}

fn space_of(line: &str) -> &str {
    &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
}

/// Is this place inside a text or a note? There brackets and quotes mean nothing.
fn in_words(text: &str, at: usize) -> bool {
    crate::parse(text).tokens().iter().any(|t| {
        let (a, b) = (t.range().start().to_usize(), t.range().end().to_usize());
        match t.kind() {
            TokenKind::Comment => a < at && at <= b,
            TokenKind::String | TokenKind::FStringMiddle | TokenKind::TStringMiddle => a < at && at < b,
            _ => false,
        }
    })
}

/// How far a new line below `before` (the text up to the cursor) starts to the right.
fn next_indent(text: &str, at: usize) -> usize {
    let p = crate::parse(&text[..at]);
    let line = &text[line_start(text, at)..at];
    // the brackets that are open here, and where they stand
    let mut open: Vec<usize> = Vec::new();
    let mut last = None;
    let mut first_of_statement = 0;
    let mut fresh = true;
    for t in p.tokens().iter() {
        let a = t.range().start().to_usize();
        match t.kind() {
            TokenKind::NonLogicalNewline | TokenKind::Comment | TokenKind::Indent | TokenKind::Dedent | TokenKind::EndOfFile => continue,
            TokenKind::Newline => {
                // the parser adds one at the end of the text
                if t.range().is_empty() {
                    continue;
                }
                fresh = true;
                last = Some(t.kind());
                open.clear();
                continue;
            }
            TokenKind::Lpar | TokenKind::Lsqb | TokenKind::Lbrace => open.push(a),
            TokenKind::Rpar | TokenKind::Rsqb | TokenKind::Rbrace => { open.pop(); }
            _ => {}
        }
        if fresh {
            first_of_statement = a;
            fresh = false;
        }
        last = Some(t.kind());
    }
    let columns = |s: &str| s.chars().map(|c| if c == '\t' { STEP } else { 1 }).sum::<usize>();
    if let Some(b) = open.last() {
        // inside brackets: one step right of the line with the bracket, or below what follows the bracket
        let l = line_start(text, *b);
        let behind = text[b + 1..line_end(text, *b).min(at)].trim_start();
        if behind.is_empty() || behind.starts_with('#') {
            return columns(space_of(&text[l..])) + STEP;
        }
        return columns(&text[l..=*b]);
    }
    let base = if fresh { columns(space_of(line)) } else { columns(space_of(&text[line_start(text, first_of_statement)..])) };
    if fresh || line.trim().is_empty() {
        return columns(space_of(line));
    }
    let word = text[first_of_statement..].split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("");
    match last {
        Some(TokenKind::Colon) => base + STEP,
        _ if matches!(word, "return" | "break" | "continue" | "pass" | "raise") => base.saturating_sub(STEP),
        _ => base,
    }
}

fn result(text: &str, start: usize, end: usize, new: String, from: usize, to: usize) -> Edit {
    // from and to come as byte offsets into the new text
    let whole = format!("{}{new}{}", &text[..start], &text[end..]);
    let (mut u, mut v) = (Utf16::new(text), Utf16::new(&whole));
    Edit { start: u.at(start), end: u.at(end), from: v.at(from), to: v.at(to), new }
}

/// Moves all lines of the selection by `by` steps; with no selection only the line of the cursor.
fn shift(text: &str, a: usize, b: usize, right: bool) -> Edit {
    let start = line_start(text, a);
    // a selection that ends at the start of a line does not mean that line
    let last = if b > a && line_start(text, b) == b { b - 1 } else { b };
    let end = line_end(text, last.max(start));
    let mut new = String::new();
    let (mut from, mut to) = (a as isize, b as isize);
    let mut at = start;
    for (n, l) in text[start..end].split('\n').enumerate() {
        if n > 0 {
            new.push('\n');
        }
        let change: isize;
        if right {
            if l.trim().is_empty() {
                change = 0;
                new.push_str(l);
            } else {
                change = STEP as isize;
                new.push_str(&" ".repeat(STEP));
                new.push_str(l);
            }
        } else {
            let cut = if l.starts_with('\t') { 1 } else { l.bytes().take(STEP).take_while(|c| *c == b' ').count() };
            change = -(cut as isize);
            new.push_str(&l[cut..]);
        }
        // the ends of the selection move with their lines
        let moved = |p: usize, q: isize| if p < at { q } else if change < 0 { q - (p - at).min((-change) as usize) as isize } else if p == at && b > a { q } else { q + change };
        from = moved(a, from);
        to = moved(b, to);
        at += l.len() + 1;
    }
    result(text, start, end, new, from.max(start as isize) as usize, to.max(start as isize) as usize)
}

/// Puts "# " before the lines of the selection, or takes it away when all have it.
fn note(text: &str, a: usize, b: usize) -> Edit {
    let start = line_start(text, a);
    let last = if b > a && line_start(text, b) == b { b - 1 } else { b };
    let end = line_end(text, last.max(start));
    let lines: Vec<&str> = text[start..end].split('\n').collect();
    let used: Vec<&&str> = lines.iter().filter(|l| !l.trim().is_empty()).collect();
    let off = !used.is_empty() && used.iter().all(|l| l.trim_start().starts_with('#'));
    let col = used.iter().map(|l| space_of(l).len()).min().unwrap_or(0);
    let new: Vec<String> = lines.iter().map(|l| {
        if l.trim().is_empty() {
            l.to_string()
        } else if off {
            let (s, r) = l.split_at(space_of(l).len());
            format!("{s}{}", r[1..].strip_prefix(' ').unwrap_or(&r[1..]))
        } else {
            format!("{}# {}", &l[..col], &l[col..])
        }
    }).collect();
    let new = new.join("\n");
    let n = new.len();
    if a == b {
        // the cursor stays at its sign
        let grown = n as isize - (end - start) as isize;
        let c = if a - start <= col { a } else { (a as isize + grown).max(start as isize) as usize };
        return result(text, start, end, new, c, c);
    }
    result(text, start, end, new, start, start + n)
}

/// What the key does; None: just what it always does. `sel` in UTF-16 units.
pub fn key(text: &str, key: &str, sel: (usize, usize)) -> Option<Edit> {
    let (a, b) = (byte_of_utf16(text, sel.0.min(sel.1)), byte_of_utf16(text, sel.0.max(sel.1)));
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    match key {
        "enter" => {
            let n = next_indent(text, a);
            let rest = &text[b..line_end(text, b)];
            // between two brackets the closing one gets a line of its own
            let pair = text[..a].chars().next_back().zip(rest.chars().next()).is_some_and(|p| matches!(p, ('(', ')') | ('[', ']') | ('{', '}'))) && !in_words(text, a);
            let skip = rest.len() - rest.trim_start_matches([' ', '\t']).len();
            let mut new = format!("{eol}{}", " ".repeat(n));
            let cursor = a + new.len();
            if pair {
                new += &format!("{eol}{}", " ".repeat(n.saturating_sub(STEP)));
            }
            Some(result(text, a, b + skip, new, cursor, cursor))
        }
        "tab" if a == b => {
            let l = line_start(text, a);
            // in front of the line's text: to the place it belongs or one step on; behind it: to the next step
            let col = text[l..a].chars().count();
            let n = STEP - col % STEP;
            Some(result(text, a, b, " ".repeat(n), a + n, a + n))
        }
        "tab" => Some(shift(text, a, b, true)),
        "backtab" => Some(shift(text, a, b, false)),
        "right" => Some(shift(text, a, b, true)),
        "comment" => Some(note(text, a, b)),
        "backspace" if a == b && a > 0 => {
            let l = line_start(text, a);
            let front = &text[l..a];
            if !front.is_empty() && front.bytes().all(|c| c == b' ') {
                // only spaces before the cursor: a whole step
                let n = match front.len() % STEP { 0 => STEP, r => r };
                return Some(result(text, a - n, a, String::new(), a - n, a - n));
            }
            let pair = text[..a].chars().next_back().zip(text[a..].chars().next()).is_some_and(|p| matches!(p, ('(', ')') | ('[', ']') | ('{', '}') | ('"', '"') | ('\'', '\'')));
            (pair && !text[..a - 1].ends_with(['"', '\'', '\\'])).then(|| result(text, a - 1, a + 1, String::new(), a - 1, a - 1))
        }
        "(" | "[" | "{" | "\"" | "'" => {
            let close = match key { "(" => ")", "[" => "]", "{" => "}", k => k };
            if a != b {
                // around what is selected
                let new = format!("{key}{}{close}", &text[a..b]);
                return Some(result(text, a, b, new, a + 1, b + 1));
            }
            let quote = key == close;
            let next = text[a..].chars().next();
            let prev = text[..a].chars().next_back();
            if quote && next.is_some_and(|c| key.starts_with(c)) {
                return Some(result(text, a, a, String::new(), a + 1, a + 1)); // step over the closing one
            }
            // no pair in front of a word, behind a word (it's), or inside a text
            if next.is_some_and(|c| c.is_alphanumeric() || c == '_') || (quote && prev.is_some_and(|c| c.is_alphanumeric() && !matches!(c, 'f' | 'r' | 'b' | 'F' | 'R' | 'B') || c == key.chars().next().unwrap())) || in_words(text, a) {
                return None;
            }
            Some(result(text, a, a, format!("{key}{close}"), a + 1, a + 1))
        }
        ")" | "]" | "}" if a == b && text[a..].starts_with(key) && !in_words(text, a) => {
            // step over a closing bracket that is already there, when every bracket has its partner
            let balanced = |o: char, c: char| text.matches(o).count() <= text.matches(c).count();
            let ok = match key { ")" => balanced('(', ')'), "]" => balanced('[', ']'), _ => balanced('{', '}') };
            ok.then(|| result(text, a, a, String::new(), a + 1, a + 1))
        }
        _ => None,
    }
}

/// Typing on a screen keyboard only shows the text before and after. When exactly one sign was put in, this is what the
/// key should have done instead (None: leave it as it is).
pub fn typed(old: &str, sel: (usize, usize), new: &str, cursor: usize) -> Option<Edit> {
    let (a, b) = (sel.0.min(sel.1), sel.0.max(sel.1));
    let grown = utf16_len(new) as isize - utf16_len(old) as isize;
    if grown == 1 - (b - a) as isize && cursor == a + 1 {
        let c = new[byte_of_utf16(new, a)..].chars().next()?;
        let k = match c { '\n' => "enter".to_string(), '(' | '[' | '{' | '"' | '\'' | ')' | ']' | '}' => c.to_string(), _ => return None };
        // the rest must be untouched: no word was replaced on the way
        let at = byte_of_utf16(old, a);
        if new.len() < at || old[..at] != new[..at] || !new.ends_with(&old[byte_of_utf16(old, b)..]) {
            return None;
        }
        return key(old, &k, sel);
    }
    if grown == -1 && a == b && cursor + 1 == a {
        let at = byte_of_utf16(old, cursor);
        if new.len() >= at && old[..at] == new[..at] && new[at..] == old[byte_of_utf16(old, a)..] {
            return key(old, "backspace", sel);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `|` marks the cursor, `‹ ›` a selection
    fn go(k: &str, t: &str) -> Option<String> {
        let (a, b, text) = if t.contains('‹') {
            let a = utf16_len(&t[..t.find('‹').unwrap()]);
            let b = utf16_len(&t[..t.find('›').unwrap()]) - 1;
            (a, b, t.replace(['‹', '›'], ""))
        } else {
            let a = utf16_len(&t[..t.find('|').unwrap()]);
            (a, a, t.replace('|', ""))
        };
        let e = key(&text, k, (a, b))?;
        let mut u: Vec<u16> = text.encode_utf16().collect();
        u.splice(e.start..e.end, e.new.encode_utf16());
        if e.from == e.to {
            u.splice(e.from..e.from, "|".encode_utf16());
        } else {
            u.splice(e.to..e.to, "›".encode_utf16());
            u.splice(e.from..e.from, "‹".encode_utf16());
        }
        Some(String::from_utf16(&u).unwrap())
    }

    #[track_caller]
    fn is(k: &str, t: &str, want: &str) {
        assert_eq!(go(k, t).as_deref(), Some(want), "{k} in {t:?}");
    }

    #[test]
    fn a_new_line_starts_at_the_right_place() {
        is("enter", "def f():|", "def f():\n    |");
        is("enter", "    if x:|", "    if x:\n        |");
        is("enter", "    x = 1|", "    x = 1\n    |");
        is("enter", "    return x|", "    return x\n|");
        is("enter", "        pass|\nz", "        pass\n    |\nz");
        is("enter", "|x = 1", "\n|x = 1");
        is("enter", "    x = 1|  + 2", "    x = 1\n    |+ 2");
        is("enter", "if x: # why?|", "if x: # why?\n    |");
        is("enter", "x = {1: 2}|", "x = {1: 2}\n|");
        is("enter", "print(|", "print(\n    |");
        is("enter", "print(|)", "print(\n    |\n)");
        is("enter", "    print(a,|", "    print(a,\n          |");
        is("enter", "    a = [|]", "    a = [\n        |\n    ]");
        is("enter", "x = foo(1,\n        2)|", "x = foo(1,\n        2)\n|");
        is("enter", "def f(a,\n      b):|", "def f(a,\n      b):\n    |");
        is("enter", "x = 'a:|", "x = 'a:\n|");
        is("enter", "x[1:|", "x[1:\n  |");
        is("enter", "    |", "    \n    |");
        is("enter", "a‹bc›d", "a\n|d");
        is("enter", "if x:\r\n    y|\r\n", "if x:\r\n    y\r\n    |\r\n");
        is("enter", "\u{1f600} = '\u{1f600}'|", "\u{1f600} = '\u{1f600}'\n|");
        is("enter", "|", "\n|");
    }

    #[test]
    fn tab_moves() {
        is("tab", "|x", "    |x");
        is("tab", "  |x", "    |x");
        is("tab", "x = 1|", "x = 1   |");
        is("tab", "‹a\nb›\nc", "‹    a\n    b›\nc");
        is("tab", "‹a\n›b", "‹    a\n›b");
        is("tab", "‹a\n\nb›", "‹    a\n\n    b›");
        is("backtab", "        x|", "    x|");
        is("backtab", "  x|", "x|");
        is("backtab", "x|", "x|");
        is("backtab", "\tx|", "x|");
        is("backtab", "‹    a\n    b›", "‹a\nb›");
        is("backtab", "  | a", "|a");
    }

    #[test]
    fn notes_on_and_off() {
        is("comment", "    x = 1|", "    # x = 1|");
        is("comment", "    # x = 1|", "    x = 1|");
        is("comment", "‹    a\n\n        b›", "‹    # a\n\n    #     b›");
        is("comment", "‹    # a\n\n    #     b›", "‹    a\n\n        b›");
        is("comment", "‹# a\nb›", "‹# # a\n# b›");
        is("comment", "|", "|");
    }

    #[test]
    fn pairs() {
        is("(", "print|", "print(|)");
        is("[", "x = |", "x = [|]");
    }

    #[test]
    fn no_pairs_where_they_disturb() {
        for (k, t) in [("(", "|x"), ("'", "it|"), ("\"", "x = 'a|b'"), ("(", "# a|"), ("'", "'|x"), ("{", "'a|b'")] {
            assert_eq!(go(k, t), None, "{k} in {t:?}");
        }
        is("'", "f|", "f'|'");
        is("'", "'|'", "''|");
        is("\"", "x = |", "x = \"|\"");
        is("(", "‹a + b› * 2", "(‹a + b›) * 2");
        is(")", "f(|)", "f()|");
        assert_eq!(go(")", "f((|)"), None);
        is("backspace", "f(|)", "f|");
        is("backspace", "        |x", "    |x");
        is("backspace", "      |x", "    |x");
        assert_eq!(go("backspace", "ab|"), None);
        assert_eq!(go("backspace", "|"), None);
        assert_eq!(go("backspace", "'''|'''"), None);
        assert_eq!(go("x", "|"), None);
    }

    #[test]
    fn typed_on_the_screen() {
        assert_eq!(typed("if x:", (5, 5), "if x:\n", 6).map(|e| e.new), Some("\n    ".into()));
        assert_eq!(typed("f", (1, 1), "f(", 2).map(|e| e.new), Some("()".into()));
        assert_eq!(typed("    x", (4, 4), "   x", 3).map(|e| (e.start, e.end)), Some((0, 4)));
        // several letters at once, a corrected word, a letter
        assert_eq!(typed("a", (1, 1), "abc", 3), None);
        assert_eq!(typed("teh", (3, 3), "the ", 4), None);
        assert_eq!(typed("a", (1, 1), "ab", 2), None);
        assert_eq!(typed("", (0, 0), "\n", 1).map(|e| e.new), Some("\n".into()));
        assert_eq!(typed("abc", (0, 3), "(", 1).map(|e| e.new), Some("(abc)".into()));
        assert_eq!(typed("ab", (2, 2), "", 0), None);
    }

    #[test]
    fn everywhere() {
        let t = "def f(a, b=[1,\n  2]):\n\tif a:\r\n        return '\u{1f600}' # x\n\n    x = {}\n";
        let n = utf16_len(t);
        for k in ["enter", "tab", "backtab", "comment", "backspace", "(", "\"", ")", "right"] {
            for a in 0..=n {
                for b in [a, (a + 3).min(n), n] {
                    if let Some(e) = key(t, k, (a, b)) {
                        let mut u: Vec<u16> = t.encode_utf16().collect();
                        assert!(e.start <= e.end && e.end <= u.len(), "{k} {a} {b} {e:?}");
                        u.splice(e.start..e.end, e.new.encode_utf16());
                        assert!(e.from <= e.to && e.to <= u.len(), "{k} {a} {b} {e:?}");
                        String::from_utf16(&u).unwrap();
                    }
                }
            }
        }
    }
}
