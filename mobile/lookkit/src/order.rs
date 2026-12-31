//! The parts of a plate in another order: by name, filament, height or size, as OrcaSlicer's "Order By" does it. Parts
//! of other plates keep their places, and choosing the order they already have turns it around.

use serde_json::{json, Value};
use std::cmp::Ordering;

/// "Part 2" comes before "Part 10": runs of digits count as numbers, large and small letters are the same.
pub fn natural(a: &str, b: &str) -> Ordering {
    let (a, b): (Vec<char>, Vec<char>) = (a.to_lowercase().chars().collect(), b.to_lowercase().chars().collect());
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if a[i].is_ascii_digit() && b[j].is_ascii_digit() {
            let run = |t: &[char], from: usize| (from..t.len()).find(|&k| !t[k].is_ascii_digit()).unwrap_or(t.len());
            let (ei, ej) = (run(&a, i), run(&b, j));
            let start = |t: &[char], from: usize, to: usize| (from..to).find(|&k| t[k] != '0').unwrap_or(to);
            let (na, nb) = (&a[start(&a, i, ei)..ei], &b[start(&b, j, ej)..ej]);
            // without leading zeros the longer number is the larger one
            let by = na.len().cmp(&nb.len()).then_with(|| na.cmp(nb));
            if by != Ordering::Equal { return by }
            (i, j) = (ei, ej);
        } else {
            if a[i] != b[j] { return a[i].cmp(&b[j]) }
            i += 1;
            j += 1;
        }
    }
    (a.len() - i).cmp(&(b.len() - j))
}

/// `{"by": "name"|"filament"|"height"|"size", "plate": 0 or -1 for all, "objects": [{"name", "extruder", "size": [x, y, z],
/// "plate"}]}` gives the old places in the new order.
pub fn ask(q: &Value) -> Value {
    let none = Vec::new();
    let list = q["objects"].as_array().unwrap_or(&none);
    let by = q["by"].as_str().unwrap_or("name");
    let only = q["plate"].as_i64().unwrap_or(-1);
    let size = |i: usize| -> Vec<f64> { (0..3).map(|k| list[i]["size"][k].as_f64().unwrap_or(0.0)).collect() };
    let value = |i: usize| match by {
        "filament" => list[i]["extruder"].as_f64().unwrap_or(1.0).max(1.0),
        "height" => size(i)[2],
        _ => size(i).iter().product(),
    };
    let compare = |x: usize, y: usize| if by == "name" { natural(list[x]["name"].as_str().unwrap_or(""), list[y]["name"].as_str().unwrap_or("")) } else { value(x).total_cmp(&value(y)) };
    let plate = |i: usize| list[i]["plate"].as_i64().unwrap_or(-1);
    let mut plates: Vec<i64> = (0..list.len()).map(plate).filter(|p| only < 0 || *p == only).collect();
    plates.sort();
    plates.dedup();
    let sorted = |down: bool| {
        let mut order: Vec<usize> = (0..list.len()).collect();
        for p in &plates {
            let places: Vec<usize> = (0..list.len()).filter(|&i| plate(i) == *p).collect();
            let mut parts = places.clone();
            parts.sort_by(|&x, &y| if down { compare(y, x) } else { compare(x, y) });
            for (place, part) in places.iter().zip(parts) { order[*place] = part }
        }
        order
    };
    let up = sorted(false);
    json!(if up.iter().enumerate().all(|(i, p)| i == *p) { sorted(true) } else { up })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn part(name: &str, extruder: i64, size: [f64; 3], plate: i64) -> Value { json!({"name": name, "extruder": extruder, "size": size, "plate": plate}) }
    fn order(by: &str, plate: i64, objects: &[Value]) -> Vec<u64> { ask(&json!({"by": by, "plate": plate, "objects": objects})).as_array().unwrap().iter().map(|v| v.as_u64().unwrap()).collect() }

    #[test]
    fn numbers_in_names() {
        let mut n = ["Part 10", "part 2", "Part 1", "Arm", "Part 02b", ""];
        n.sort_by(|a, b| natural(a, b));
        assert_eq!(n, ["", "Arm", "Part 1", "part 2", "Part 02b", "Part 10"]);
        assert_eq!(natural("a007", "A7"), Ordering::Equal);
        assert_eq!(natural("99999999999999999999999", "100000000000000000000000"), Ordering::Less);
    }

    #[test]
    fn other_plates_keep_their_places() {
        let o = [part("c", 1, [1.0, 1.0, 9.0], 0), part("z", 1, [1.0; 3], 1), part("a", 2, [5.0, 5.0, 2.0], 0), part("b", 1, [2.0; 3], 1)];
        assert_eq!(order("name", 0, &o), [2, 1, 0, 3]);
        assert_eq!(order("name", -1, &o), [2, 3, 0, 1]);
        assert_eq!(order("height", 0, &o), [2, 1, 0, 3]);
        assert_eq!(order("size", 0, &o), [2, 1, 0, 3], "it was in that order: turned around");
        assert_eq!(order("filament", 0, &o), [2, 1, 0, 3]);
    }

    #[test]
    fn odd_input() {
        assert_eq!(ask(&json!({})), json!([]));
        assert_eq!(order("size", -1, &[json!(null), json!({"size": ["x"]})]).len(), 2);
    }
}
