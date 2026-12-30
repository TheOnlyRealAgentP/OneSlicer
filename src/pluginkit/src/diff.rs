//! What a plugin changed in a print file: how many lines came and went, and the first places where that happened.

use serde_json::{Value, json};
use std::fs::File;
use std::io::Read;
use std::path::Path;

/// Places to show and lines of each.
const PLACES: usize = 40;
const LINES: usize = 12;
/// How far to look for the point where both files are the same again.
const FAR: usize = 400;

#[derive(Debug, Default, PartialEq)]
pub struct Place {
    /// line in the new file, from 1
    pub line: usize,
    /// "0.4": height of the layer it is in
    pub height: String,
    pub layer: usize,
    pub old: Vec<String>,
    pub new: Vec<String>,
    pub old_count: usize,
    pub new_count: usize,
}

#[derive(Debug, Default)]
pub struct Difference {
    pub added: usize,
    pub removed: usize,
    pub places: Vec<Place>,
    pub count: usize,
    pub old_lines: usize,
    pub new_lines: usize,
}

fn lines(b: &[u8]) -> Vec<&[u8]> {
    b.split(|c| *c == b'\n').map(|l| l.strip_suffix(b"\r").unwrap_or(l)).collect()
}

fn show(l: &[u8]) -> String {
    let t = String::from_utf8_lossy(&l[..l.len().min(400)]);
    let cut: String = t.chars().take(160).collect();
    if cut.len() < l.len() { cut + " …" } else { cut }
}

pub fn compare(old: &[u8], new: &[u8]) -> Difference {
    let (a, b) = (lines(old), lines(new));
    let mut d = Difference { old_lines: a.len(), new_lines: b.len(), ..Difference::default() };
    let (mut i, mut j) = (0, 0);
    let (mut height, mut layer) = (String::new(), 0);
    let mut far = FAR;
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i] == b[j] {
            if b[j].starts_with(b";LAYER_CHANGE") || b[j].starts_with(b"; CHANGE_LAYER") {
                layer += 1;
            } else if let Some(z) = b[j].strip_prefix(b";Z:").or_else(|| b[j].strip_prefix(b"; Z_HEIGHT:")) {
                height = show(z).trim().to_string();
            }
            i += 1;
            j += 1;
            continue;
        }
        // the nearest point where they go on together, for two lines (or to the end)
        let same = |x: usize, y: usize| x < a.len() && y < b.len() && a[x] == b[y] && (x + 1 >= a.len() || y + 1 >= b.len() || a[x + 1] == b[y + 1]);
        let mut meet = None;
        'search: for n in 1..=2 * far {
            for x in n.saturating_sub(far)..=n.min(far) {
                if same(i + x, j + n - x) {
                    meet = Some((i + x, j + n - x));
                    break 'search;
                }
            }
        }
        let (x, y) = meet.unwrap_or_else(|| if far == FAR && a.len() - i <= far && b.len() - j <= far { (a.len(), b.len()) } else { ((i + 1).min(a.len()), (j + 1).min(b.len())) });
        d.removed += x - i;
        d.added += y - j;
        // nothing in common for a while: it is one place, and there is no use in searching far any more
        let joined = d.places.last().is_some_and(|p| p.line + p.new_count == j + 1) && d.count > 0;
        if joined {
            let p = d.places.last_mut().unwrap();
            p.old.extend(a[i..x].iter().take(LINES.saturating_sub(p.old.len())).map(|l| show(l)));
            p.new.extend(b[j..y].iter().take(LINES.saturating_sub(p.new.len())).map(|l| show(l)));
            p.old_count += x - i;
            p.new_count += y - j;
        } else {
            d.count += 1;
            if d.places.len() < PLACES {
                d.places.push(Place { line: j + 1, height: height.clone(), layer, old: a[i..x].iter().take(LINES).map(|l| show(l)).collect(), new: b[j..y].iter().take(LINES).map(|l| show(l)).collect(), old_count: x - i, new_count: y - j });
            }
        }
        if d.count > 2000 || (meet.is_none() && d.added + d.removed > 20 * FAR) {
            far = 3; // every line is another one: count them, quickly
        }
        (i, j) = (x, y);
    }
    d
}

impl Difference {
    pub fn to_json(&self) -> Value {
        json!({"added": self.added, "removed": self.removed, "count": self.count, "old_lines": self.old_lines, "new_lines": self.new_lines,
               "places": self.places.iter().map(|p| json!({"line": p.line, "height": p.height, "layer": p.layer, "old": p.old, "new": p.new, "old_count": p.old_count, "new_count": p.new_count})).collect::<Vec<_>>()})
    }
}

pub fn compare_files(old: &Path, new: &Path) -> Result<Difference, String> {
    let read = |p: &Path| -> Result<Vec<u8>, String> {
        let mut b = Vec::new();
        File::open(p).and_then(|mut f| f.read_to_end(&mut b)).map_err(|e| format!("The print file cannot be read ({e})."))?;
        Ok(b)
    };
    Ok(compare(&read(old)?, &read(new)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gcode(layers: usize) -> String {
        (0..layers).map(|l| format!(";LAYER_CHANGE\n;Z:{:.1}\n;HEIGHT:0.2\n{}", 0.2 * (l + 1) as f64, (0..20).map(|i| format!("G1 X{l}.{i} Y{i} E.1\n")).collect::<String>())).collect()
    }

    #[test]
    fn a_pause() {
        let a = gcode(100);
        let b = a.replace(";LAYER_CHANGE\n;Z:10.2\n", "; pause\nM0\n;LAYER_CHANGE\n;Z:10.2\n");
        let d = compare(a.as_bytes(), b.as_bytes());
        assert_eq!((d.added, d.removed, d.count), (2, 0, 1));
        assert_eq!((d.places[0].new.as_slice(), d.places[0].layer, d.places[0].height.as_str()), (&["; pause".to_string(), "M0".into()][..], 50, "10.0"));
        let back = compare(b.as_bytes(), a.as_bytes());
        assert_eq!((back.added, back.removed), (0, 2));
    }

    #[test]
    fn same_empty_and_all_different() {
        let a = gcode(5);
        assert_eq!(compare(a.as_bytes(), a.as_bytes()).count, 0);
        assert_eq!(compare(b"", b"").count, 0);
        let d = compare(b"", a.as_bytes());
        assert_eq!(d.added, a.lines().count());
        let t = std::time::Instant::now();
        let big = gcode(3000);
        let d = compare(big.as_bytes(), big.replace("G1 X", "G1 F1 X").as_bytes());
        assert_eq!((d.added, d.removed), (60000, 60000));
        assert_eq!(d.places.len(), PLACES);
        // nothing in common at all
        let d = compare(big.as_bytes(), (0..70000).map(|i| format!("a{i}\n")).collect::<String>().as_bytes());
        assert_eq!((d.count, d.added), (1, 70001));
        assert!(t.elapsed().as_secs() < 20, "{:?}", t.elapsed());
    }

    #[test]
    fn numbers_always_add_up() {
        let mut r = 99u64;
        let mut next = |n: usize| { r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (r >> 33) as usize % n };
        for _ in 0..200 {
            let a: Vec<String> = (0..next(60)).map(|_| next(9).to_string()).collect();
            let mut b = a.clone();
            for _ in 0..next(8) {
                if b.is_empty() || next(2) == 0 { let at = next(b.len() + 1); b.insert(at, "x".into()) } else { let at = next(b.len()); b.remove(at); }
            }
            let (x, y) = (a.join("\n"), b.join("\n"));
            let d = compare(x.as_bytes(), y.as_bytes());
            assert_eq!(d.old_lines as isize - d.removed as isize + d.added as isize, d.new_lines as isize);
            assert_eq!(d.count == 0, x == y);
        }
    }
}
