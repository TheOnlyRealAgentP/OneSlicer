//! Colors for the editor: which part of the text is a word of the language, a text, a number, a note ...

use crate::text::Utf16;
use ruff_python_ast::token::{TokenKind, Tokens};
use ruff_text_size::Ranged;

/// The kinds the screen knows, in this order (the number goes to the screen).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Kind {
    Keyword = 0,
    Text = 1,
    Number = 2,
    Comment = 3,
    /// the name after `def` and `class`
    Defined = 4,
    /// `@orca.plugin`
    Decorator = 5,
    /// names Python itself brings along: print, len, range ...
    Builtin = 6,
    /// `orca` and what comes after its dot
    Host = 7,
    /// `self`
    Itself = 8,
    /// a value at the top of the file, written in capitals
    Constant = 9,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub kind: Kind,
}

/// Colored parts in rising order, never overlapping. Byte offsets.
pub fn spans(text: &str, tokens: &Tokens) -> Vec<Span> {
    let t: Vec<_> = tokens.iter().filter(|t| !matches!(t.kind(), TokenKind::NonLogicalNewline | TokenKind::Indent | TokenKind::Dedent)).collect();
    let mut out: Vec<Span> = Vec::with_capacity(t.len() / 2);
    // inside `orca.host.model` every name after the first belongs to it
    let mut host = false;
    for (i, tok) in t.iter().enumerate() {
        let (a, b) = (tok.range().start().to_usize(), tok.range().end().to_usize());
        let prev = i.checked_sub(1).map(|p| t[p].kind());
        let next = t.get(i + 1).map(|n| n.kind());
        let kind = match tok.kind() {
            TokenKind::Comment => Some(Kind::Comment),
            TokenKind::Int | TokenKind::Float | TokenKind::Complex => Some(Kind::Number),
            TokenKind::String | TokenKind::FStringStart | TokenKind::FStringMiddle | TokenKind::FStringEnd
            | TokenKind::TStringStart | TokenKind::TStringMiddle | TokenKind::TStringEnd => Some(Kind::Text),
            TokenKind::At if matches!(prev, None | Some(TokenKind::Newline | TokenKind::Comment)) => Some(Kind::Decorator),
            TokenKind::Identifier => {
                let word = &text[a..b];
                if matches!(prev, Some(TokenKind::Def | TokenKind::Class)) {
                    Some(Kind::Defined)
                } else if prev == Some(TokenKind::Dot) {
                    host.then_some(Kind::Host)
                } else {
                    host = word == "orca";
                    if host {
                        Some(Kind::Host)
                    } else if matches!(word, "self" | "cls") {
                        Some(Kind::Itself)
                    } else if next != Some(TokenKind::Equal) && crate::names::is_builtin(word) {
                        Some(Kind::Builtin)
                    } else if word.len() > 1 && word.bytes().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_') && word.bytes().any(|c| c.is_ascii_uppercase()) {
                        Some(Kind::Constant)
                    } else {
                        None
                    }
                }
            }
            k if k.is_keyword() => Some(Kind::Keyword),
            _ => None,
        };
        if !matches!(tok.kind(), TokenKind::Identifier | TokenKind::Dot) {
            host = false;
        }
        if let Some(kind) = kind.filter(|_| b > a) {
            // neighbors of one kind become one part
            match out.last_mut() {
                Some(l) if l.kind == kind && l.end == a => l.end = b,
                _ => out.push(Span { start: a, end: b, kind }),
            }
        }
    }
    out
}

/// The same as a flat list for the screen: start, length (in UTF-16 units), kind, start, length, kind ...
pub fn flat(text: &str, spans: &[Span]) -> Vec<usize> {
    let mut u = Utf16::new(text);
    let mut out = Vec::with_capacity(spans.len() * 3);
    for s in spans {
        let a = u.at(s.start);
        let b = u.at(s.end);
        out.extend([a, b - a, s.kind as usize]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn colored(text: &str) -> Vec<(String, Kind)> {
        let p = crate::parse(text);
        let s = spans(text, p.tokens());
        let mut last = 0;
        for x in &s {
            assert!(x.start >= last && x.end > x.start && x.end <= text.len(), "{x:?} in {text:?}");
            last = x.end;
        }
        s.iter().map(|s| (text[s.start..s.end].to_string(), s.kind)).collect()
    }

    #[test]
    fn a_plugin() {
        let c = colored("import orca\n# note\nHEIGHT_MM = 10.5\n@orca.plugin\nclass A(orca.base):\n    def go(self):\n        print(len(f'x{HEIGHT_MM}'), None)\n");
        let has = |w: &str, k| assert!(c.contains(&(w.to_string(), k)), "{w} {k:?} in {c:?}");
        has("import", Kind::Keyword);
        has("orca", Kind::Host);
        has("# note", Kind::Comment);
        has("HEIGHT_MM", Kind::Constant);
        has("10.5", Kind::Number);
        has("@", Kind::Decorator);
        has("plugin", Kind::Host);
        has("base", Kind::Host);
        has("A", Kind::Defined);
        has("go", Kind::Defined);
        has("self", Kind::Itself);
        has("print", Kind::Builtin);
        has("len", Kind::Builtin);
        has("f'x", Kind::Text);
        has("None", Kind::Keyword);
    }

    #[test]
    fn a_matrix_product_is_no_decorator() {
        assert!(!colored("a = b @ c\n").iter().any(|c| c.1 == Kind::Decorator));
    }

    #[test]
    fn broken_and_odd_texts() {
        for t in ["", "\n", "'", "'''open", "f'{", "f'{a!", "(", "\t \x0c", "def", "class", "@", "\u{feff}x=1", "a\u{1f600}b = '\u{1f600}'", "\0", "x = 1\\", "\\", "\u{2028}", "if x:\n\ty\n        z", "!ls", "?x", "%x"] {
            colored(t);
        }
        let t = "x = '\u{1f600}' # \u{e4}\n";
        let p = crate::parse(t);
        assert_eq!(flat(t, &spans(t, p.tokens())), [4, 4, 1, 9, 3, 3]);
    }
}
