//! The things on the plate of a running print as Klipper names them, and which of them may be left out. The page asks
//! Klipper printers itself, so this file is also a part of `station` and needs nothing but `serde_json`.

use serde_json::Value;
use std::collections::HashMap;

/// Nobody can tell more of them apart in a picture.
pub const MAX: usize = 1000;
const POINTS_MAX: usize = 2000;
const NAME_MAX: usize = 500;

pub type Point = [f32; 2];

/// One of them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    /// As the printer calls it.
    pub id: String,
    /// For people.
    pub name: String,
    /// Seen from above, y toward the back. Empty when nobody knows it.
    pub outlines: Vec<Vec<Point>>,
}

/// Why nothing is left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Nothing,
    Unknown,
    Last,
}

impl Why {
    /// Kind, text and hint, as errors have them.
    pub fn words(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Why::Nothing => ("argument", "No part was chosen.", "Tap one in the picture or in the list."),
            Why::Unknown => ("not_found", "This part is not in the running print.", "Look at the plate again."),
            Why::Last => ("refused", "At least one part has to stay.", "To end the whole print, stop it."),
        }
    }
}

/// Which of `wanted` are really to be left out. At least one of `all` has to stay.
pub fn choose(all: &[String], skipped: &[String], wanted: &[String]) -> Result<Vec<String>, Why> {
    if wanted.is_empty() {
        return Err(Why::Nothing);
    }
    if wanted.iter().any(|id| !all.contains(id)) {
        return Err(Why::Unknown);
    }
    let mut fresh: Vec<String> = wanted.iter().filter(|id| !skipped.contains(id)).cloned().collect();
    fresh.sort();
    fresh.dedup();
    let left = all.iter().filter(|id| !skipped.contains(id) && !fresh.contains(id)).count();
    if left == 0 && !fresh.is_empty() { Err(Why::Last) } else { Ok(fresh) }
}

/// Text for people: one line without anything that cannot be seen.
fn line(text: &str) -> String {
    let hidden = |c: char| matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}');
    let clean: String = text.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).filter(|c| !c.is_control() && !hidden(*c)).collect();
    clean.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ").chars().take(200).collect()
}

fn number(value: &Value) -> Option<f32> {
    let number = value.as_f64().or_else(|| value.as_str()?.trim().parse().ok())?;
    (number.abs() < 1e5).then_some(number as f32)
}

/// The list of Klipper's `exclude_object`, which Creality's own software passes on: `name`, `center`, `polygon`.
pub fn klipper(list: &[Value]) -> Vec<Part> {
    let point = |value: &Value| Some([number(&value[0])?, number(&value[1])?]);
    let id = |object: &Value| object["name"].as_str().filter(|n| !n.is_empty() && n.len() <= NAME_MAX).map(str::to_owned);
    let ids: Vec<String> = list.iter().take(MAX).filter_map(id).collect();
    let names = names(&ids);
    let mut out: Vec<Part> = Vec::new();
    for object in list.iter().take(MAX) {
        let Some(id) = id(object).filter(|id| !out.iter().any(|p| p.id == *id)) else { continue };
        let outline: Vec<Point> = object["polygon"].as_array().into_iter().flatten().take(POINTS_MAX).filter_map(point).collect();
        let outlines = match (outline.len() >= 3, point(&object["center"])) {
            (true, _) => vec![outline],
            // a small square is better than nothing to tap
            (false, Some([x, y])) => vec![vec![[x - 5.0, y - 5.0], [x + 5.0, y - 5.0], [x + 5.0, y + 5.0], [x - 5.0, y + 5.0]]],
            _ => Vec::new(),
        };
        out.push(Part { name: names.get(&id).cloned().unwrap_or_default(), id, outlines });
    }
    out
}

/// How far the head can go, from Klipper's `toolhead`: left, front, right, back.
pub fn area(head: &Value) -> Option<[f32; 4]> {
    let (min, max) = (&head["axis_minimum"], &head["axis_maximum"]);
    let out = [number(&min[0])?, number(&min[1])?, number(&max[0])?, number(&max[1])?];
    (out[2] > out[0] && out[3] > out[1]).then_some(out)
}

/// The part of the plate a picture shows: all parts with some room around them, so that small ones can be tapped, but never
/// less than a third of the plate, so that one sees where on it they stand. `plate`: left, front, right, back.
pub fn view(parts: &[Part], plate: Option<[f32; 4]>) -> Option<[f32; 4]> {
    let points = || parts.iter().flat_map(|p| p.outlines.iter().flatten());
    points().next()?;
    let edge = |i: usize, start: f32, pick: fn(f32, f32) -> f32| points().map(|p| p[i]).fold(start, pick);
    let (low, high) =
        ([edge(0, f32::MAX, f32::min), edge(1, f32::MAX, f32::min)], [edge(0, f32::MIN, f32::max), edge(1, f32::MIN, f32::max)]);
    let largest = (high[0] - low[0]).max(high[1] - low[1]).max(1.0);
    let mut out = [0.0; 4];
    for i in 0..2 {
        let whole = plate.map(|p| (p[i], p[i + 2])).filter(|(from, to)| from < to);
        let wide = (high[i] - low[i] + largest * 0.3).max(largest * 0.6).max(whole.map_or(0.0, |(from, to)| (to - from) / 3.0));
        let middle = f32::midpoint(low[i], high[i]);
        let (mut from, mut to) = (middle - wide / 2.0, middle + wide / 2.0);
        if let Some((first, last)) = whole.filter(|(first, last)| *first <= low[i] && high[i] <= *last) {
            // moved rather than cut off, so that the picture keeps its shape
            let by = (first - from).max(0.0) - (to - last).max(0.0);
            (from, to) = ((from + by).max(first), (to + by).min(last));
        }
        (out[i], out[i + 2]) = (from, to);
    }
    Some(out)
}

/// The name of a model without the ending of its file.
pub fn stem(name: &str) -> &str {
    let lower = name.to_ascii_lowercase();
    let end = [".stl", ".obj", ".3mf", ".step", ".stp", ".amf"].iter().find(|end| lower.ends_with(**end) && lower.len() > end.len());
    &name[..name.len() - end.map_or(0, |e| e.len())]
}

/// The orders for Klipper, one for each name. The names come from the printer itself; `None` for one that could be taken for
/// more than a name.
pub fn orders(names: &[String]) -> Option<String> {
    let one = |name: &String| {
        let odd = |c: char| c.is_control() || matches!(c, '"' | '\'' | '\\' | ';' | '#' | '*');
        let quote = if name.contains([' ', '=']) { "\"" } else { "" };
        (!name.chars().any(odd)).then(|| format!("EXCLUDE_OBJECT NAME={quote}{name}{quote}"))
    };
    Some(names.iter().map(one).collect::<Option<Vec<_>>>()?.join("\n"))
}

/// A list of names that may have been packed into a text.
pub fn names_in(value: &Value) -> Vec<String> {
    let inside: Option<Value> = value.as_str().and_then(|text| serde_json::from_str(text).ok());
    let list = inside.as_ref().unwrap_or(value).as_array();
    list.into_iter().flatten().take(MAX).filter_map(|n| n.as_str()).map(str::to_owned).collect()
}

/// The same for numbers, which come as numbers or as texts.
pub fn numbers_in(value: &Value) -> Vec<String> {
    let inside: Option<Value> = value.as_str().and_then(|text| serde_json::from_str(text).ok());
    let one = |v: &Value| v.as_u64().or_else(|| v.as_str()?.trim().parse().ok()).map(|n| n.to_string());
    inside.as_ref().unwrap_or(value).as_array().into_iter().flatten().take(MAX).filter_map(one).collect()
}

/// The answer of Creality's software to `reqPrintObjects`: the same list, but as text. `None`: this is no such answer.
pub fn creality(value: &Value) -> Option<Vec<Part>> {
    match value.get("objects")? {
        Value::Array(list) => Some(klipper(list)),
        Value::String(text) if text.trim().is_empty() => Some(Vec::new()),
        Value::String(text) => serde_json::from_str::<Value>(text).ok()?.as_array().map(|list| klipper(list)),
        _ => None,
    }
}

/// `BENCHY.STL_ID_0_COPY_1` becomes `Benchy (2)`; the number only where there are several.
fn names(ids: &[String]) -> HashMap<String, String> {
    let mut out: HashMap<String, String> = HashMap::new();
    for (id, name) in ids.iter().zip(names_of(ids)) {
        out.entry(id.clone()).or_insert(name);
    }
    out
}

/// The same for a list, in its order.
pub fn names_of(ids: &[String]) -> Vec<String> {
    let bare = |id: &String| {
        let lower = id.to_ascii_lowercase();
        let cut = lower.rfind("_id_").filter(|at| {
            // "_id_3_copy_0", as OrcaSlicer, Bambu Studio and PrusaSlicer write it
            let rest: Vec<&str> = lower[at + 4..].split('_').collect();
            matches!(rest[..], [a, "copy", b] if a.parse::<u32>().is_ok() && b.parse::<u32>().is_ok())
        });
        let words = line(&stem(&id[..cut.unwrap_or(id.len())]).replace('_', " "));
        // Klipper turns everything into capitals
        if words.chars().any(char::is_lowercase) {
            return words;
        }
        let mut letters = words.chars();
        letters.next().map(|first| first.to_uppercase().chain(letters.flat_map(char::to_lowercase)).collect()).unwrap_or_default()
    };
    let bares: Vec<String> = ids.iter().map(bare).collect();
    ids.iter().zip(numbered(&bares)).map(|(id, name)| if name.is_empty() { line(id) } else { name }).collect()
}

/// Puts a number behind names that come more than once.
pub fn numbered(names: &[String]) -> Vec<String> {
    let mut total: HashMap<&str, usize> = HashMap::new();
    names.iter().for_each(|n| *total.entry(n).or_default() += 1);
    let mut seen: HashMap<&str, usize> = HashMap::new();
    let mut out = Vec::new();
    for name in names {
        let number = seen.entry(name).or_default();
        *number += 1;
        out.push(if total[name.as_str()] > 1 { format!("{name} ({number})") } else { name.clone() });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn texts(list: &[&str]) -> Vec<String> {
        list.iter().map(|t| (*t).to_owned()).collect()
    }

    #[test]
    fn one_always_stays() {
        let all = texts(&["a", "b", "c"]);
        assert_eq!(choose(&all, &[], &texts(&["b"])).unwrap(), ["b"]);
        assert_eq!(choose(&all, &[], &texts(&["b", "a", "b"])).unwrap(), ["a", "b"]);
        assert_eq!(choose(&all, &texts(&["a"]), &texts(&["a"])).unwrap(), Vec::<String>::new());
        for (skipped, wanted) in [(vec![], vec!["a", "b", "c"]), (vec!["a", "b"], vec!["c"]), (vec!["c"], vec!["a", "c", "b"])] {
            assert_eq!(choose(&all, &texts(&skipped), &texts(&wanted)), Err(Why::Last));
        }
        assert_eq!(choose(&texts(&["a"]), &[], &texts(&["a"])), Err(Why::Last));
        assert_eq!(choose(&all, &[], &texts(&["x"])), Err(Why::Unknown));
        assert_eq!(choose(&all, &[], &[]), Err(Why::Nothing));
    }

    #[test]
    fn names_for_people() {
        let list = json!([
            {"name": "BENCHY.STL_ID_0_COPY_0", "center": [50, 60], "polygon": [[40, 40], [60, 40], [60, 80]]},
            {"name": "BENCHY.STL_ID_0_COPY_1", "center": ["70", 60]},
            {"name": "Mein_Haken.3mf_id_12_copy_0", "polygon": [[1, 2]]},
            {"name": "GRID_ID_7", "polygon": "nonsense"}, {"name": ""}, {"center": [1, 1]}, 5
        ]);
        let parts = klipper(list.as_array().unwrap());
        let names: Vec<_> = parts.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["Benchy (1)", "Benchy (2)", "Mein Haken", "Grid id 7"]);
        assert_eq!(parts[0].outlines, [[[40.0, 40.0], [60.0, 40.0], [60.0, 80.0]]]);
        assert_eq!((parts[1].outlines[0][0], parts[2].outlines.len()), ([65.0, 55.0], 0));
        assert_eq!(parts[0].id, "BENCHY.STL_ID_0_COPY_0");
    }

    #[test]
    fn orders_and_edges() {
        assert_eq!(orders(&texts(&["BOX_ID_1", "A B"])).unwrap(), "EXCLUDE_OBJECT NAME=BOX_ID_1\nEXCLUDE_OBJECT NAME=\"A B\"");
        for odd in ["A\nG28", "A\"", "A;B", "A#B", "A\\"] {
            assert_eq!(orders(&texts(&["B", odd])), None, "{odd}");
        }
        assert_eq!(area(&json!({"axis_minimum": [0, -5.0, 0, 0], "axis_maximum": [235.0, 235, 250, 0]})), Some([0.0, -5.0, 235.0, 235.0]));
        assert_eq!(area(&json!({"axis_minimum": [0, 0], "axis_maximum": [0, 5]})), None);
        assert_eq!(area(&json!(null)), None);
    }

    #[test]
    fn what_the_picture_shows() {
        let square =
            |x: f32, y: f32, s: f32| Part { outlines: vec![vec![[x, y], [x + s, y], [x + s, y + s], [x, y + s]]], ..Part::default() };
        let plate = Some([0.0, 0.0, 300.0, 300.0]);
        let inside = |v: [f32; 4], p: [f32; 4]| v[0] <= p[0] && v[1] <= p[1] && v[2] >= p[2] && v[3] >= p[3];
        // two small ones in the middle: a third of the plate around them
        let v = view(&[square(140.0, 140.0, 10.0), square(160.0, 140.0, 10.0)], plate).unwrap();
        assert_eq!(v, [105.0, 95.0, 205.0, 195.0]);
        // in a corner the picture ends with the plate
        let v = view(&[square(2.0, 285.0, 10.0)], plate).unwrap();
        assert_eq!(v, [0.0, 200.0, 100.0, 300.0]);
        // all over the plate: the whole plate, and nothing beyond it
        assert_eq!(view(&[square(5.0, 5.0, 10.0), square(285.0, 285.0, 10.0)], plate).unwrap(), [0.0, 0.0, 300.0, 300.0]);
        // beside the plate: it is shown all the same
        let v = view(&[square(-20.0, 10.0, 10.0)], plate).unwrap();
        assert!(inside(v, [-20.0, 10.0, -10.0, 20.0]), "{v:?}");
        // nobody says how large the plate is
        let v = view(&[square(10.0, 10.0, 20.0)], None).unwrap();
        assert!(inside(v, [10.0, 10.0, 30.0, 30.0]) && v[2] - v[0] < 40.0, "{v:?}");
        assert_eq!(view(&[Part::default()], plate), None);
        assert_eq!((stem("Hook.STL"), stem("a.b"), stem(".stl"), stem("ü.step")), ("Hook", "a.b", ".stl", "ü"));
    }

    #[test]
    fn lists_packed_into_texts() {
        assert_eq!(names_in(&json!("[\"A\", 5, \"B\"]")), ["A", "B"]);
        assert_eq!(names_in(&json!(["A"])), ["A"]);
        assert!(names_in(&json!("A")).is_empty() && names_in(&json!(null)).is_empty());
        assert_eq!(numbers_in(&json!("[1, \"22\", -3, \"x\"]")), ["1", "22"]);
        assert_eq!(numbers_in(&json!([7])), ["7"]);
        assert_eq!(creality(&json!({"objects": "[{\"name\": \"A\"}]"})).unwrap()[0].name, "A");
        assert_eq!(creality(&json!({"objects": ""})), Some(vec![]));
        assert!(
            creality(&json!({"objects": 5})).is_none() && creality(&json!({})).is_none() && creality(&json!({"objects": "{"})).is_none()
        );
    }
}
