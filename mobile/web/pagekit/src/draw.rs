//! Drawings and icons as SVG. The pictures of settings are true to the values, as in the app (`parts/Drawings.kt`).
use std::fmt::Write;

const OWN: &str = include_str!("../../../app/ui/icons/own.txt");

/// Ordinary icons are from Lucide (ISC license, app/ui/icons/lucide-license.txt).
const LUCIDE: &[(&str, &str)] = &[
    ("search", "M21 21l-4.34-4.34 M11 3a8 8 0 1 0 0 16 8 8 0 1 0 0-16z"),
    ("close", "M18 6L6 18 M6 6l12 12"),
    ("check", "M20 6L9 17l-5-5"),
    ("plus", "M5 12h14 M12 5v14"),
    ("minus", "M5 12h14"),
    ("right", "M9 18l6-6-6-6"),
    ("warn", "M21.73 18l-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3 M12 9v4 M12 17h.01"),
    ("info", "M12 2a10 10 0 1 0 0 20 10 10 0 1 0 0-20z M12 16v-4 M12 8h.01"),
    ("trash", "M3 6h18 M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6 M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2 M10 11v6 M14 11v6"),
    ("save", "M12 15V3 M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4 M7 10l5 5 5-5"),
    ("theme", "M12 2a10 10 0 1 0 0 20 10 10 0 1 0 0-20z M12 18a6 6 0 0 0 0-12v12z"),
    ("folder", "M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2z"),
];

/// A 24 x 24 icon; an unknown name gives an empty picture (and fails the test).
pub fn icon(name: &str) -> String {
    let mut o = String::from(r#"<svg class="ic" viewBox="0 0 24 24" aria-hidden="true" focusable="false">"#);
    if let Some((_, p)) = LUCIDE.iter().find(|x| x.0 == name) {
        let _ = write!(o, r#"<path class="s r" d="{p}"/>"#);
    } else if let Some(l) = OWN.lines().find(|l| l.split('|').next().is_some_and(|n| n.trim() == name)) {
        for part in l.split('|').skip(1) {
            let (kind, d) = part.trim().split_at(1);
            let _ = write!(o, r#"<path class="{kind}" d="{}"/>"#, d.trim());
        }
    }
    o + "</svg>"
}

/// The program's mark: a one of five layers, one of them lit (`icons/Mark.kt`).
pub fn mark() -> String {
    let mut o = String::from(r#"<svg class="mark" viewBox="0 0 24 24" aria-hidden="true" focusable="false">"#);
    for (i, [l, t, r, b]) in [[10, 3, 15, 6], [6, 7, 15, 10], [10, 11, 15, 14], [10, 15, 15, 18], [6, 19, 19, 22]].iter().enumerate() {
        let _ = write!(o, r#"<path class="{}" d="M{l} {t}H{r}V{b}H{l}z"/>"#, if i == 1 { "lit" } else { "f" });
    }
    o + "</svg>"
}

/// Quality: the same dome in finer and coarser layers.
pub fn dome(layer: f64) -> String {
    const BASE: f64 = 50.;
    let v = if layer.is_finite() { layer.clamp(0.04, 1.2) } else { 0.2 };
    let (r, cx) = (BASE - 6., 48.);
    let (s, wide) = (r / 3.2, 43. / r); // the dome is 3.2 mm high
    // half the width, bottom and top of each layer
    let steps: Vec<(f64, f64, f64)> = (0..100).map(|i| i as f64 * v).take_while(|z| z + v / 2. < 3.2).map(|z| {
        let mid = (z + v / 2.) * s;
        ((r * r - mid * mid).max(0.).sqrt() * wide, BASE - z * s, BASE - (z + v) * s)
    }).collect();
    let (mut body, mut lines) = (String::new(), String::new());
    for (i, (half, a, b)) in steps.iter().enumerate() {
        let _ = write!(body, "{}{:.1} {a:.1}V{b:.1}", if i == 0 { 'M' } else { 'L' }, cx - half);
        if i > 0 { let _ = write!(lines, "M{:.1} {a:.1}H{:.1}", cx - half, cx + half); }
    }
    for (half, a, b) in steps.iter().rev() { let _ = write!(body, "L{:.1} {b:.1}V{a:.1}", cx + half); }
    format!(r#"<svg class="pic" viewBox="0 0 96 56" aria-hidden="true" focusable="false"><path class="body" d="{body}z"/><path class="thin" d="{lines}"/><path class="plate" d="M2 {BASE}H94"/></svg>"#)
}

/// Strength: a cut through the part with its walls and its infill.
pub fn strength(walls: i64, infill: i64) -> String {
    let (x0, y0, x1, y1, lw) = (6f64, 5f64, 90f64, 51f64, 2.4f64);
    let n = walls.clamp(0, 8) as f64;
    let mut o = String::from(r#"<svg class="pic" viewBox="0 0 96 56" aria-hidden="true" focusable="false">"#);
    let (l, t, r, b) = (x0 + n * lw, y0 + n * lw, x1 - n * lw, y1 - n * lw);
    if infill > 0 && r > l && b > t {
        // lines at 45 degrees, cut at the inner edge by hand, so that no picture needs a name of its own for a clip
        let gap = 230. / infill.clamp(4, 100) as f64;
        let mut d = String::new();
        let (w, h) = (r - l, b - t);
        let mut c = gap / 2.;
        while c < w + h {
            let (a, e) = (((c - h).max(0.), c.min(h)), (c.min(w), (c - w).max(0.)));
            let _ = write!(d, "M{:.1} {:.1}L{:.1} {:.1}M{:.1} {:.1}L{:.1} {:.1}", l + a.0, t + a.1, l + e.0, t + e.1, l + a.0, b - a.1, l + e.0, b - e.1);
            c += gap;
        }
        let _ = write!(o, r#"<path class="thin" d="{d}"/>"#);
    }
    for i in 0..walls.clamp(0, 8) {
        let k = (i as f64 + 0.5) * lw;
        let _ = write!(o, r#"<path class="wall" d="M{:.1} {:.1}H{:.1}V{:.1}H{:.1}z"/>"#, x0 + k, y0 + k, x1 - k, y1 - k, x0 + k);
    }
    o + "</svg>"
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finer_layers_give_more_steps() {
        let n = |v| dome(v).matches('V').count();
        assert!(n(0.12) > n(0.2) && n(0.2) > n(0.28));
        for odd in [0., -1., f64::NAN, 9.] { assert!(dome(odd).len() < 9000 && !dome(odd).contains("NaN"), "{odd}"); }
    }
    #[test]
    fn walls_and_infill_are_drawn_as_many_as_there_are() {
        assert_eq!(strength(4, 15).matches("wall").count(), 4);
        assert!(strength(2, 30).len() > strength(2, 10).len());
        for (w, i) in [(0, 0), (-3, 200), (99, 50)] { assert!(!strength(w, i).contains("NaN")); }
    }
    #[test]
    fn every_icon_that_is_asked_for_is_there() {
        let src = [include_str!("view.rs"), include_str!("page.rs")].concat();
        for name in src.split("icon(\"").skip(1).map(|t| t.split('"').next().unwrap()) { assert!(icon(name).contains("<path"), "{name}"); }
    }
}
