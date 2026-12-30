//! Positions in a text. Rust counts bytes, the screens count UTF-16 units, people count lines and characters.

/// Turns byte offsets into UTF-16 offsets. Fast when asked in rising order (it walks the text once).
pub struct Utf16<'a> {
    text: &'a str,
    byte: usize,
    unit: usize,
}

impl<'a> Utf16<'a> {
    pub fn new(text: &'a str) -> Self {
        Self { text, byte: 0, unit: 0 }
    }

    /// The UTF-16 offset of a byte offset. An offset inside a character counts as its start, one past the end as the end.
    pub fn at(&mut self, byte: usize) -> usize {
        let byte = floor_boundary(self.text, byte);
        if byte < self.byte {
            self.byte = 0;
            self.unit = 0;
        }
        self.unit += utf16_len(&self.text[self.byte..byte]);
        self.byte = byte;
        self.unit
    }
}

pub fn utf16_len(s: &str) -> usize {
    // nearly all program text is plain ASCII
    if s.is_ascii() { s.len() } else { s.chars().map(char::len_utf16).sum() }
}

/// The byte offset of a UTF-16 offset (the middle of a surrogate pair counts as its start).
pub fn byte_of_utf16(text: &str, unit: usize) -> usize {
    let mut seen = 0;
    for (byte, c) in text.char_indices() {
        if seen + c.len_utf16() > unit {
            return byte;
        }
        seen += c.len_utf16();
    }
    text.len()
}

pub fn floor_boundary(text: &str, byte: usize) -> usize {
    let mut b = byte.min(text.len());
    while !text.is_char_boundary(b) {
        b -= 1;
    }
    b
}

/// Where the lines start. "\r\n", "\n" and a lone "\r" all end a line, as Python reads them.
pub struct Lines<'a> {
    text: &'a str,
    starts: Vec<usize>,
}

impl<'a> Lines<'a> {
    pub fn new(text: &'a str) -> Self {
        let b = text.as_bytes();
        let mut starts = vec![0];
        for (i, c) in b.iter().enumerate() {
            if *c == b'\n' || (*c == b'\r' && b.get(i + 1) != Some(&b'\n')) {
                starts.push(i + 1);
            }
        }
        Self { text, starts }
    }

    pub fn count(&self) -> usize {
        self.starts.len()
    }

    /// The line of a byte offset, counted from 1.
    pub fn line_of(&self, byte: usize) -> usize {
        self.starts.partition_point(|s| *s <= byte)
    }

    /// Line and column (in characters), both counted from 1.
    pub fn line_col(&self, byte: usize) -> (usize, usize) {
        let byte = floor_boundary(self.text, byte);
        let line = self.line_of(byte);
        (line, self.text[self.starts[line - 1]..byte].chars().count() + 1)
    }

    /// Byte range of a line without its line end. Lines past the end are empty and sit at the end.
    pub fn range(&self, line: usize) -> (usize, usize) {
        let Some(start) = line.checked_sub(1).and_then(|l| self.starts.get(l)).copied() else {
            return (self.text.len(), self.text.len());
        };
        let end = self.starts.get(line).copied().unwrap_or(self.text.len());
        (start, start + self.text[start..end].trim_end_matches(['\n', '\r']).len())
    }

    pub fn text_of(&self, line: usize) -> &'a str {
        let (a, b) = self.range(line);
        &self.text[a..b]
    }
}

/// The distance between two words: how many letters must be changed, added, removed or swapped with a neighbor.
fn distance(a: &[char], b: &[char]) -> usize {
    let w = b.len() + 1;
    let mut d: Vec<usize> = vec![0; (a.len() + 1) * w];
    for i in 0..=a.len() {
        for j in 0..=b.len() {
            d[i * w + j] = if i == 0 {
                j
            } else if j == 0 {
                i
            } else {
                let same = usize::from(a[i - 1] != b[j - 1]);
                let mut v = (d[(i - 1) * w + j] + 1).min(d[i * w + j - 1] + 1).min(d[(i - 1) * w + j - 1] + same);
                if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                    v = v.min(d[(i - 2) * w + j - 2] + 1);
                }
                v
            };
        }
    }
    d[a.len() * w + b.len()]
}

/// The word that was most likely meant, or nothing when none is close.
pub fn did_you_mean<'a>(word: &str, known: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let w: Vec<char> = word.to_lowercase().chars().collect();
    if w.is_empty() || w.len() > 60 {
        return None;
    }
    let limit = match w.len() { 1 | 2 => 1, 3..=5 => 2, _ => 3 };
    // equally close: rather the same case, rather a sign forgotten than one too many
    type Rank = (usize, bool, bool, usize);
    let mut best: Option<(Rank, &str)> = None;
    for k in known {
        if k == word {
            continue;
        }
        let low: Vec<char> = k.to_lowercase().chars().collect();
        if low.len().abs_diff(w.len()) > limit || low.len() > 60 {
            continue;
        }
        let d = distance(&w, &low);
        let mut rest = low.iter();
        let forgot = w.iter().all(|c| rest.any(|x| x == c));
        let case = word.starts_with(char::is_uppercase) != k.starts_with(char::is_uppercase);
        let rank = (d, case, !forgot, low.len().abs_diff(w.len()));
        // one letter for another in a two letter word says nothing
        if d <= limit && d < w.len().max(low.len()) && best.is_none_or(|b| rank < b.0) {
            best = Some((rank, k));
        }
    }
    best.map(|b| b.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_offsets() {
        let t = "a\u{e4}\u{1f600}b";
        let mut u = Utf16::new(t);
        assert_eq!([u.at(0), u.at(1), u.at(3), u.at(7), u.at(8), u.at(99)], [0, 1, 2, 4, 5, 5]);
        assert_eq!(u.at(1), 1); // going back works too
        assert_eq!(u.at(2), 1); // inside a character: its start
        for unit in 0..=5 {
            let b = byte_of_utf16(t, unit);
            assert!(t.is_char_boundary(b));
        }
        assert_eq!([byte_of_utf16(t, 2), byte_of_utf16(t, 3), byte_of_utf16(t, 4), byte_of_utf16(t, 50)], [3, 3, 7, 8]);
    }

    #[test]
    fn lines_of_all_kinds() {
        let l = Lines::new("a\r\nbb\rc\n");
        assert_eq!(l.count(), 4);
        assert_eq!([l.text_of(1), l.text_of(2), l.text_of(3), l.text_of(4), l.text_of(9), l.text_of(0)], ["a", "bb", "c", "", "", ""]);
        assert_eq!(l.line_col(4), (2, 2));
        assert_eq!(l.line_col(500), (4, 1));
        assert_eq!(Lines::new("").line_col(0), (1, 1));
        assert_eq!(Lines::new("\u{e4}\u{e4}x").line_col(4), (1, 3));
    }

    #[test]
    fn suggestions() {
        let k = ["print", "print_z", "slice_z", "height", "regions"];
        assert_eq!(did_you_mean("pritn", k), Some("print"));
        assert_eq!(did_you_mean("printz", k), Some("print_z"));
        assert_eq!(did_you_mean("Hieght", k), Some("height"));
        assert_eq!(did_you_mean("banana", k), None);
        assert_eq!(did_you_mean("x", ["y", "z"]), None);
        assert_eq!(did_you_mean("", k), None);
        assert_eq!(did_you_mean(&"x".repeat(5000), k), None);
    }
}
