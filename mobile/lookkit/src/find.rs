//! The search over all settings, tools and pages: what a person types is a few letters of a few words, in any order,
//! sometimes with a slip of the finger. The best match comes first.

use serde_json::{json, Value};

/// One thing that can be found.
pub struct Entry<'a> {
    pub name: &'a str,
    /// the engine's name of it: `sparse_infill_density`
    pub key: &'a str,
    /// where it is: tab, page and group
    pub place: &'a str,
    pub help: &'a str,
}

fn words(t: &str) -> impl Iterator<Item = &str> {
    t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty())
}

/// 0 for a whole word, 1 for its start, 3 for a piece in the middle.
fn within(word: &str, text: &str) -> Option<u32> {
    let mut best = None;
    for w in words(text) {
        let n = if w == word { 0 } else if w.starts_with(word) { 1 } else if word.chars().count() > 2 && w.contains(word) { 3 } else { continue };
        best = Some(best.map_or(n, |b: u32| b.min(n)));
    }
    best
}

/// One letter wrong, missing, too many, or two swapped; short words have to be right.
fn nearly(word: &str, text: &str) -> bool {
    let a: Vec<char> = word.chars().collect();
    a.len() >= 4 && words(text).any(|w| {
        let b: Vec<char> = w.chars().take(a.len() + 1).collect();
        // also against the start of a longer word: "infil" typed for "infill density"
        (a.len().saturating_sub(1)..=b.len()).any(|n| one_slip(&a, &b[..n.min(b.len())]))
    })
}

fn one_slip(a: &[char], b: &[char]) -> bool {
    let same = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let (a, b) = (&a[same..], &b[same..]);
    match (a.len(), b.len()) {
        (0, 0) => true,
        (0, 1) | (1, 0) => true,
        (0, _) | (_, 0) => false,
        _ => a[1..] == b[1..] || a[1..] == *b || *a == b[1..] || (a.len() > 1 && b.len() > 1 && a[0] == b[1] && a[1] == b[0] && a[2..] == b[2..]),
    }
}

fn score(query: &[String], e: &Entry, slips: bool) -> Option<u32> {
    let (name, key, place) = (e.name.to_lowercase(), e.key.to_lowercase(), e.place.to_lowercase());
    let mut help = None;
    let mut sum = 0;
    for w in query {
        let hit = within(w, &name).or_else(|| within(w, &key).map(|n| n + 4)).or_else(|| within(w, &place).map(|n| n + 8));
        let hit = hit.or_else(|| {
            if w.chars().count() < 4 { return None }
            within(w, help.get_or_insert_with(|| e.help.to_lowercase())).filter(|n| *n < 3).map(|n| n + 20)
        });
        let hit = if hit.is_none() && slips && (nearly(w, &name) || nearly(w, &key)) { Some(30) } else { hit };
        sum += hit?;
    }
    // of two names with the same words the shorter one is meant
    Some(sum * 100 + (name.chars().count() as u32).min(99))
}

/// The places of what fits, the best first.
pub fn find(query: &str, list: &[Entry]) -> Vec<usize> {
    let q: Vec<String> = words(&query.to_lowercase()).map(str::to_string).collect();
    if q.is_empty() { return Vec::new() }
    for slips in [false, true] {
        let mut hits: Vec<(u32, usize)> = list.iter().enumerate().filter_map(|(i, e)| score(&q, e, slips).map(|s| (s, i))).collect();
        if !hits.is_empty() {
            hits.sort();
            return hits.into_iter().map(|h| h.1).collect();
        }
    }
    Vec::new()
}

/// `{"q": "...", "list": [["name", "key", "place", "help"], ...]}` gives the numbers of the lines.
pub fn ask(q: &Value) -> Value {
    let text = |row: &Value, i: usize| row[i].as_str().unwrap_or("").to_string();
    let rows: Vec<[String; 4]> = q["list"].as_array().map(|a| a.iter().map(|r| std::array::from_fn(|i| text(r, i))).collect()).unwrap_or_default();
    let list: Vec<Entry> = rows.iter().map(|r| Entry { name: &r[0], key: &r[1], place: &r[2], help: &r[3] }).collect();
    json!(find(q["q"].as_str().unwrap_or(""), &list))
}

#[cfg(test)]
mod tests {
    use super::*;
    const LIST: [Entry; 7] = [
        Entry { name: "Sparse infill density", key: "sparse_infill_density", place: "Print, Strength, Infill", help: "Density of internal sparse infill" },
        Entry { name: "Sparse infill", key: "sparse_infill_speed", place: "Print, Speed, Other layers speed", help: "Speed of internal sparse infill" },
        Entry { name: "Outer wall", key: "outer_wall_speed", place: "Print, Speed, Other layers speed", help: "Speed of outer wall" },
        Entry { name: "Outer wall", key: "outer_wall_line_width", place: "Print, Quality, Line width", help: "" },
        Entry { name: "Enable support", key: "enable_support", place: "Print, Support, Support", help: "Enable support generation" },
        Entry { name: "Z-hop height", key: "z_hop", place: "Printer, Extruder, Retraction", help: "Whenever a retraction is done, the nozzle is lifted" },
        Entry { name: "Größe", key: "size", place: "", help: "" },
    ];
    fn hits(q: &str) -> Vec<&'static str> { find(q, &LIST).into_iter().map(|i| LIST[i].key).collect() }

    #[test]
    fn words_in_any_order_name_first() {
        assert_eq!(hits("infill"), ["sparse_infill_speed", "sparse_infill_density"]);
        assert_eq!(hits("infill dens"), ["sparse_infill_density"]);
        assert_eq!(hits("speed outer")[0], "outer_wall_speed");
        assert_eq!(hits("OUTER_WALL_LINE"), ["outer_wall_line_width"]);
        assert_eq!(hits("z hop"), ["z_hop"]);
    }

    #[test]
    fn the_help_counts_least() {
        assert_eq!(hits("lifted"), ["z_hop"]);
        assert_eq!(hits("support"), ["enable_support"]);
    }

    #[test]
    fn one_slip_is_forgiven_only_when_nothing_fits() {
        for q in ["suport", "supprot", "supoort", "suppport", "densty"] {
            assert!(!hits(q).is_empty(), "{q}");
        }
        assert_eq!(hits("suport"), ["enable_support"]);
        assert!(hits("xyzzy").is_empty());
        assert!(hits("wal1x").is_empty());
    }

    #[test]
    fn odd_input() {
        assert!(hits("").is_empty() && hits("  --  ").is_empty());
        assert_eq!(hits("größe"), ["size"]);
        assert_eq!(ask(&json!({"q": "hop", "list": [["Z-hop", "z", "", ""], 5, null]})), json!([0]));
        assert_eq!(ask(&json!({})), json!([]));
    }
}
