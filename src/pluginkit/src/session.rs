//! An open file in the editor: its text and what can be taken back. Steps are kept as differences, so that a long
//! afternoon of typing stays small.

use std::collections::HashMap;
use std::sync::Mutex;

struct Step {
    /// where the texts differ (bytes)
    at: usize,
    old: String,
    new: String,
    /// where the cursor was before and after (UTF-16)
    before: (usize, usize),
    after: (usize, usize),
    ms: u64,
}

#[derive(Default)]
pub struct Session {
    pub text: String,
    pub sel: (usize, usize),
    done: Vec<Step>,
    undone: Vec<Step>,
    size: usize,
}

const MOST_STEPS: usize = 2000;
const MOST_BYTES: usize = 4 << 20;

fn difference(old: &str, new: &str) -> (usize, usize) {
    let mut a = old.bytes().zip(new.bytes()).take_while(|(x, y)| x == y).count();
    while !old.is_char_boundary(a) || !new.is_char_boundary(a) {
        a -= 1;
    }
    let most = old.len().min(new.len()) - a;
    let mut b = old.bytes().rev().zip(new.bytes().rev()).take(most).take_while(|(x, y)| x == y).count();
    while !old.is_char_boundary(old.len() - b) || !new.is_char_boundary(new.len() - b) {
        b -= 1;
    }
    (a, b)
}

impl Session {
    pub fn new(text: &str) -> Self {
        Self { text: text.to_string(), ..Self::default() }
    }

    /// The text is now this. Letters typed one after the other become one step (up to the next word or a second's rest).
    pub fn change(&mut self, new: &str, sel: (usize, usize), ms: u64) {
        if new == self.text {
            self.sel = sel;
            return;
        }
        let (a, b) = difference(&self.text, new);
        let old_part = self.text[a..self.text.len() - b].to_string();
        let new_part = new[a..new.len() - b].to_string();
        self.undone.clear();
        let word = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || c == '_');
        match self.done.last_mut() {
            // typing on
            Some(l) if old_part.is_empty() && l.old.is_empty() && a == l.at + l.new.len() && ms.saturating_sub(l.ms) < 1500 && word(&new_part) && word(&l.new) => {
                l.new.push_str(&new_part);
                l.after = sel;
                l.ms = ms;
            }
            // deleting on
            Some(l) if new_part.is_empty() && l.new.is_empty() && a + old_part.len() == l.at && ms.saturating_sub(l.ms) < 1500 && old_part.len() < 5 => {
                l.old.insert_str(0, &old_part);
                l.at = a;
                l.after = sel;
                l.ms = ms;
            }
            _ => self.done.push(Step { at: a, old: old_part, new: new_part, before: self.sel, after: sel, ms }),
        }
        self.text = new.to_string();
        self.sel = sel;
        self.size = self.done.iter().map(|s| s.old.len() + s.new.len() + 64).sum();
        while self.done.len() > 1 && (self.done.len() > MOST_STEPS || self.size > MOST_BYTES) {
            let s = self.done.remove(0);
            self.size -= s.old.len() + s.new.len() + 64;
        }
    }

    pub fn undo(&mut self) -> bool {
        let Some(s) = self.done.pop() else { return false };
        self.text.replace_range(s.at..s.at + s.new.len(), &s.old);
        self.sel = s.before;
        self.undone.push(s);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(s) = self.undone.pop() else { return false };
        self.text.replace_range(s.at..s.at + s.old.len(), &s.new);
        self.sel = s.after;
        self.done.push(s);
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }
}

/// The open files, by the id of their plugin.
static OPEN: Mutex<Option<HashMap<String, Session>>> = Mutex::new(None);

pub fn with<T>(id: &str, f: impl FnOnce(&mut Session) -> T) -> Option<T> {
    let mut o = OPEN.lock().unwrap_or_else(|e| e.into_inner());
    o.get_or_insert_default().get_mut(id).map(f)
}

pub fn open(id: &str, text: &str) {
    let mut o = OPEN.lock().unwrap_or_else(|e| e.into_inner());
    o.get_or_insert_default().insert(id.to_string(), Session::new(text));
}

pub fn close(id: &str) {
    let mut o = OPEN.lock().unwrap_or_else(|e| e.into_inner());
    o.get_or_insert_default().remove(id);
}

/// Where a text is found, all places, in UTF-16 units: start, end, start, end ...
pub fn find(text: &str, what: &str, exact: bool) -> Vec<usize> {
    let mut out = Vec::new();
    if what.is_empty() {
        return out;
    }
    let mut u = crate::text::Utf16::new(text);
    if exact {
        for (i, m) in text.match_indices(what) {
            out.extend([u.at(i), u.at(i + m.len())]);
        }
        return out;
    }
    // compare in small letters, sign by sign, so that the places stay right for every alphabet
    let want: Vec<char> = what.chars().flat_map(char::to_lowercase).collect();
    let signs: Vec<(usize, char)> = text.char_indices().collect();
    let mut i = 0;
    while i < signs.len() {
        let (mut n, mut k) = (0, i);
        while n < want.len() && k < signs.len() {
            let mut same = true;
            for l in signs[k].1.to_lowercase() {
                same &= want.get(n) == Some(&l);
                n += 1;
            }
            if !same {
                n = usize::MAX;
                break;
            }
            k += 1;
        }
        if n == want.len() {
            out.extend([u.at(signs[i].0), u.at(signs.get(k).map_or(text.len(), |s| s.0))]);
            i = k;
        } else {
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_is_taken_back_word_by_word() {
        let mut s = Session::new("");
        let mut ms = 0;
        for i in 1.."hello big world".len() + 1 {
            ms += 100;
            s.change(&"hello big world"[..i], (i, i), ms);
        }
        assert!(s.undo());
        assert_eq!((s.text.as_str(), s.sel), ("hello big ", (10, 10)));
        assert!(s.undo() && s.undo());
        assert_eq!(s.text, "hello ");
        assert!(s.redo());
        assert_eq!(s.text, "hello big");
        s.change("hello bug", (9, 9), ms + 9000);
        assert!(!s.can_redo());
        while s.undo() {}
        assert_eq!(s.text, "");
        while s.redo() {}
        assert_eq!(s.text, "hello bug");
    }

    #[test]
    fn deleting_and_signs_of_all_kinds() {
        let mut s = Session::new("ab\u{e4}\u{1f600}x");
        s.change("ab\u{e4}x", (3, 3), 1);
        s.change("abx", (2, 2), 2);
        s.change("ab\u{e5}x", (3, 3), 5000);
        s.change("ab\u{e4}x", (3, 3), 9000); // two signs that begin with the same byte
        while s.undo() {}
        assert_eq!(s.text, "ab\u{e4}\u{1f600}x");
        while s.redo() {}
        assert_eq!(s.text, "ab\u{e4}x");
    }

    #[test]
    fn many_changes_come_back_exactly() {
        // a simple random generator, always the same numbers
        let mut r = 12345u64;
        let mut next = |n: usize| { r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (r >> 33) as usize % n.max(1) };
        let mut s = Session::new("start");
        let mut all = vec!["start".to_string()];
        let parts = ["a", "\u{e4}\u{f6}", "\n", "    ", "\u{1f600}", "xyz", ""];
        for i in 0..3000 {
            let mut c: Vec<char> = s.text.chars().collect();
            let a = next(c.len() + 1);
            let b = (a + next(4)).min(c.len());
            c.splice(a..b, parts[next(parts.len())].chars());
            let t: String = c.into_iter().collect();
            s.change(&t, (0, 0), i * 5000);
            if all.last() != Some(&t) {
                all.push(t);
            }
        }
        let mut n = all.len() - 1;
        while s.undo() {
            n -= 1;
            assert_eq!(s.text, all[n]);
        }
        assert!(n >= all.len() - 1 - MOST_STEPS && s.done.is_empty());
    }

    #[test]
    fn finds() {
        assert_eq!(find("aXa\u{1f600}ax", "ax", false), [0, 2, 5, 7]);
        assert_eq!(find("aXa\u{1f600}ax", "ax", true), [5, 7]);
        assert_eq!(find("aaaa", "aa", false), [0, 2, 2, 4]);
        assert_eq!(find("\u{c4}\u{e4}", "\u{e4}", false), [0, 1, 1, 2]);
        assert_eq!(find("\u{130}x", "x", false), [1, 2]);
        assert!(find("abc", "", false).is_empty() && find("", "a", false).is_empty() && find("ab", "abc", false).is_empty());
    }
}
