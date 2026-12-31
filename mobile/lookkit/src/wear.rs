//! Less wear of the plate: what arrange has put together is moved, as a whole, to where the plate was printed on least. Everything keeps its place
//! to each other. What was printed where is known from "Prints" (prints.rs, `History::wear`): the newest prints count most.
use serde_json::{Value, json};

/// so far from the edge the parts stay: room for a brim and for the line that cleans the nozzle
const EDGE: f64 = 12.0;
/// a place is looked for in such steps
const STEP: f64 = 5.0;
/// a part of the wear: for less than this nothing is moved
const WORTH: f64 = 0.05;

/// `map`: `w` × `d` squares of 10 mm; `spots`: x, y, width, depth of each part; `plate`: its size; `avoid`: places nothing may stand on. How far
/// everything goes: nowhere (0, 0) when it stands well; nothing when it does not fit anywhere. In doubt it is the place nearest to the middle.
pub fn place(map: &[f32], w: usize, d: usize, spots: &[[f64; 4]], plate: [f64; 2], avoid: &[[f64; 4]]) -> Option<[f64; 2]> {
    if spots.is_empty() || map.len() != w * d || spots.iter().chain(avoid).flatten().chain(&plate).any(|v| !v.is_finite()) { return None }
    let lo = [0, 1].map(|k| spots.iter().map(|s| s[k]).fold(f64::MAX, f64::min)); let hi = [0, 1].map(|k| spots.iter().map(|s| s[k] + s[k + 2]).fold(f64::MIN, f64::max)); let room = [0, 1].map(|k| (EDGE - lo[k], plate[k] - EDGE - hi[k])); if room.iter().any(|r| r.0 > r.1) { return None }
    let steps = |k: usize| { let (a, b) = room[k]; let n = ((b - a) / STEP).floor().clamp(0.0, 400.0) as usize; (0..=n).map(move |i| a + (b - a - n as f64 * STEP) / 2.0 + i as f64 * STEP) };
    // the sum of any rectangle of the map in four looks
    let mut sum = vec![0f64; (w + 1) * (d + 1)]; for j in 0..d { for i in 0..w { sum[(j + 1) * (w + 1) + i + 1] = f64::from(map[j * w + i]) + sum[j * (w + 1) + i + 1] + sum[(j + 1) * (w + 1) + i] - sum[j * (w + 1) + i] } }
    let most = map.iter().copied().fold(0f32, f32::max).max(1.0); let middle = [0, 1].map(|k| plate[k] / 2.0 - (lo[k] + hi[k]) / 2.0); let far = (plate[0] + plate[1]).max(1.0); 
    let cost = |x: f64, y: f64| -> Option<f64> {
        let hits = |a: &[f64; 4]| spots.iter().any(|s| s[0] + x < a[0] + a[2] && a[0] < s[0] + x + s[2] && s[1] + y < a[1] + a[3] && a[1] < s[1] + y + s[3]); if avoid.iter().any(hits) { return None }
        let (mut worn, mut area) = (0.0, 0.0); for s in spots { let c = |v: f64, n: usize| ((v / 10.0).max(0.0) as usize).min(n); let (i, j, k, l) = (c(s[0] + x, w), c(s[1] + y, d), c((s[0] + x + s[2] + 9.999).floor(), w), c((s[1] + y + s[3] + 9.999).floor(), d)); worn += sum[l * (w + 1) + k] - sum[j * (w + 1) + k] - sum[l * (w + 1) + i] + sum[j * (w + 1) + i]; area += ((k - i) * (l - j)) as f64 }
        Some(worn / area.max(1.0) / f64::from(most) + 0.02 * ((x - middle[0]).hypot(y - middle[1]) / far))
    };
    // where arrange has put it is good enough as long as no other place is clearly better
    let mut best = if room.iter().all(|r| r.0 <= 0.0 && r.1 >= 0.0) { cost(0.0, 0.0).map(|c| (c - WORTH, [0.0, 0.0])) } else { None };
    for y in steps(1) { for x in steps(0) { if let Some(c) = cost(x, y) && best.is_none_or(|b| c < b.0 - 1e-9) { best = Some((c, [x, y])) } } }
    best.map(|b| b.1)
}

/// The answer to the question "spare": `facts` as the engine's "print.facts" tells them, and the map of the printer.
pub fn answer(facts: &Value, map: (usize, usize, Vec<f32>)) -> Value {
    let boxes = |k: &str| -> Vec<[f64; 4]> { facts[k].as_array().into_iter().flatten().filter_map(|b| Some([b[0].as_f64()?, b[1].as_f64()?, b[2].as_f64()?, b[3].as_f64()?])).collect() };
    if facts["movable"] != true { return json!({"none": true}) } let at = place(&map.2, map.0, map.1, &boxes("spots"), [0, 1].map(|k| facts["plate"][k].as_f64().unwrap_or(0.0)), &boxes("avoid"));
    match at { Some([x, y]) if x.abs() > 0.5 || y.abs() > 0.5 => json!({"dx": x, "dy": y}), _ => json!({"none": true}) }
}

#[cfg(test)]
mod tests {
    use super::*;
    const PLATE: [f64; 2] = [220.0, 220.0];
    fn worn(map: &[f32], s: [f64; 4]) -> f32 { let mut n = 0.0; for j in 0..22 { for i in 0..22 { if (i as f64 * 10.0) < s[0] + s[2] && (i as f64 + 1.0) * 10.0 > s[0] && (j as f64 * 10.0) < s[1] + s[3] && (j as f64 + 1.0) * 10.0 > s[1] { n += map[j * 22 + i] } } } n }

    #[test]
    fn a_fresh_plate_is_used_in_the_middle_and_a_worn_one_is_not() {
        let mut map = vec![0f32; 22 * 22]; let part = [90.0, 90.0, 40.0, 40.0]; assert_eq!(place(&map, 22, 22, &[part], PLATE, &[]), Some([0.0, 0.0])); let at = place(&map, 22, 22, &[[0.0, 0.0, 40.0, 40.0]], PLATE, &[]).unwrap(); assert!((at[0] + 20.0 - 110.0).abs() < 3.0 && (at[1] + 20.0 - 110.0).abs() < 3.0, "it did not stand well: {at:?}");
        // ten prints, each time somewhere else: no place is used twice before there is no fresh one left
        for n in 0..10 { let at = place(&map, 22, 22, &[part], PLATE, &[]).unwrap(); let s = [part[0] + at[0], part[1] + at[1], 40.0, 40.0]; assert!(s[0] >= EDGE - 1e-9 && s[1] >= EDGE - 1e-9 && s[0] + 40.0 <= 220.0 - EDGE + 1e-9 && s[1] + 40.0 <= 220.0 - EDGE + 1e-9, "{s:?}"); if n < 5 { assert_eq!(worn(&map, s), 0.0, "print {n}: {s:?}") }
            for v in &mut map { *v *= 0.98 } for j in 0..22 { for i in 0..22 { if (i as f64) * 10.0 < s[0] + 40.0 && (i as f64 + 1.0) * 10.0 > s[0] && (j as f64) * 10.0 < s[1] + 40.0 && (j as f64 + 1.0) * 10.0 > s[1] { map[j * 22 + i] += 1.0 } } } }
    }
    #[test]
    fn it_stays_off_what_is_kept_free_and_never_leaves_the_plate() {
        let map = vec![1f32; 22 * 22]; let two = [[20.0, 20.0, 60.0, 30.0], [90.0, 30.0, 30.0, 60.0]]; let avoid = [[0.0, 0.0, 120.0, 220.0]]; let at = place(&map, 22, 22, &two, PLATE, &avoid); assert_eq!(at, None, "they do not fit beside it"); let at = place(&map, 22, 22, &two[1..], PLATE, &avoid).unwrap(); assert!(90.0 + at[0] >= 120.0);
        assert_eq!(place(&map, 22, 22, &[[5.0, 5.0, 210.0, 50.0]], PLATE, &[]), None); assert_eq!(place(&map, 22, 22, &[], PLATE, &[]), None); assert_eq!(place(&map, 5, 5, &two, PLATE, &[]), None); assert_eq!(place(&map, 22, 22, &[[f64::NAN, 0.0, 1.0, 1.0]], PLATE, &[]), None);
        let f = json!({"movable": true, "spots": [[2.0, 2.0, 30.0, 30.0]], "plate": [220.0, 220.0], "avoid": []}); assert!(answer(&f, (22, 22, vec![0.0; 484]))["dx"].as_f64().unwrap() > 60.0); let mut g = f.clone(); g["movable"] = json!(false); assert_eq!(answer(&g, (22, 22, vec![0.0; 484])), json!({"none": true})); g = f; g["spots"] = json!([[95.0, 95.0, 30.0, 30.0]]); assert_eq!(answer(&g, (22, 22, vec![0.0; 484])), json!({"none": true}), "it stands well already");
        // a large plate with a hundred parts is quick
        let many: Vec<[f64; 4]> = (0..100).map(|i| [20.0 + f64::from(i % 10) * 12.0, 20.0 + f64::from(i / 10) * 12.0, 10.0, 10.0]).collect(); let t = std::time::Instant::now(); assert!(place(&vec![0.5; 2500], 50, 50, &many, [500.0, 500.0], &[]).is_some()); assert!(t.elapsed().as_millis() < 500, "{:?}", t.elapsed());
    }
}
