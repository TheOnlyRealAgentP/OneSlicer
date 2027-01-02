//! Icons and the drawings of settings (`lookkit/src/drawings.rs`) as SVG.
use crate::drawings::{Draw, Mark, Shown, Tint, draw};
use crate::words::escape;
use std::fmt::Write;

include!(concat!(env!("OUT_DIR"), "/icons.rs"));

/// A 24 x 24 icon; an unknown name gives an empty picture (and fails the test).
pub fn icon(name: &str) -> String {
    let mut o = String::from(r#"<svg class="ic" viewBox="0 0 24 24" aria-hidden="true" focusable="false">"#);
    for (kind, d) in ICONS.iter().find(|i| i.0 == name).map_or(&[][..], |i| i.1) {
        let _ = write!(o, r#"<path class="{}" d="{d}"/>"#, match kind { 'f' => "f", 'l' => "s r", _ => "s" });
    }
    o + "</svg>"
}

/// The program's mark (`lookkit/src/mark.rs`), in its form for small sizes: what is still lines, and the finished part.
pub fn mark() -> String {
    use crate::mark::{SMALL_LINES, SMALL_PART};
    format!(r#"<svg class="mark" viewBox="0 0 24 24" aria-hidden="true" focusable="false"><path class="f" d="{SMALL_LINES}"/><path class="lit" d="{SMALL_PART}"/></svg>"#)
}

/// A drawing `w` x `h` large, as wide as its place on the page. `frame`: on a ground of its own.
pub fn picture(what: Draw, shown: Shown, w: f64, h: f64, big: bool, class: &str) -> String {
    let mut o = format!(r#"<svg class="{class}" viewBox="0 0 {w} {h}" aria-hidden="true" focusable="false">"#);
    marks(&draw(what, shown, w, h, big), &mut o);
    o + "</svg>"
}

/// A drawing that is never made larger or smaller: a mm is as long in every one of them.
pub fn piece(what: Draw, shown: Shown, w: f64, h: f64, class: &str) -> String {
    let mut o = format!(r#"<svg class="{class} piece" width="{w}" height="{h}" aria-hidden="true" focusable="false">"#);
    marks(&draw(what, shown, w, h, false), &mut o);
    o + "</svg>"
}

fn tint(name: &str, t: &Tint) -> String {
    if t.1 >= 1. { format!(r#"{name}="var(--{})""#, t.0) } else { format!(r#"{name}="var(--{})" {name}-opacity="{}""#, t.0, t.1) }
}
fn marks(list: &[Mark], o: &mut String) {
    for m in list {
        let _ = match m {
            Mark::Fill { path, tint: t } => write!(o, r#"<path {} d="{path}"/>"#, tint("fill", t)),
            Mark::Line { path, tint: t, width, dash } => write!(o, r#"<path fill="none" {} stroke-width="{:.2}"{} d="{path}"/>"#, tint("stroke", t), width, dash.map_or(String::new(), |(a, b)| format!(r#" stroke-dasharray="{a} {b}""#))),
            Mark::Text { x, y, at, size, text, tint: t } => write!(o, r#"<text x="{x:.1}" y="{:.1}" font-size="{size:.0}" text-anchor="{}" {}>{}</text>"#, y + size * 0.36, if *at < 0.3 { "start" } else if *at > 0.7 { "end" } else { "middle" }, tint("fill", t), escape(text)),
            Mark::Shade { path, from, to, at } => {
                let id = format!("{path}{}{}", from.0, to.0).bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
                let stop = |t: &Tint, at: u8| format!(r#"<stop offset="{at}" stop-color="var(--{})" stop-opacity="{}"/>"#, t.0, t.1);
                write!(o, r##"<linearGradient id="g{id:x}" gradientUnits="userSpaceOnUse" x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}">{}{}</linearGradient><path fill="url(#g{id:x})" d="{path}"/>"##, at[0], at[1], at[2], at[3], stop(from, 0), stop(to, 1))
            }
            Mark::Inside { path, marks: inner } => {
                // the same cut has the same name, wherever it is on the page: then a drawing that did not change stays the same text
                let id = path.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
                let _ = write!(o, r##"<clipPath id="c{id:x}"><path d="{path}"/></clipPath><g clip-path="url(#c{id:x})">"##);
                marks(inner, o);
                o.write_str("</g>")
            }
        };
    }
}

/// The small tile and the large picture of a setting. `w`: how wide its place is.
pub fn tile(what: Draw, shown: Shown, side: f64) -> String {
    picture(what, Shown { text: "", ..shown }, side, side, false, "tile")
}
pub fn large(what: Draw, shown: Shown) -> String {
    picture(what, shown, 344., 148., true, "large")
}

/// Quality: the same dome in finer and coarser layers.
pub fn dome(layer: f64) -> String {
    picture(Draw::Dome, Shown { value: layer, ..Default::default() }, 96., 56., false, "pic")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drawings_are_sound() {
        let s = large(Draw::Layer, Shown { value: 0.2, text: "0.20 mm", ..Default::default() });
        assert!(s.contains("0.20 mm</text>") && s.contains("var(--signal)") && s.contains("clip-path"));
        assert_eq!(s.matches("<g ").count(), s.matches("</g>").count());
        assert!(dome(0.12).len() > dome(0.28).len());
        for odd in [0., -1., f64::NAN, 9.] { assert!(dome(odd).len() < 60000 && !dome(odd).contains("NaN"), "{odd}"); }
        assert!(large(Draw::Layer, Shown { value: 0.2, text: "<b>", ..Default::default() }).contains("&lt;b&gt;"));
    }
    #[test]
    fn every_icon_that_is_asked_for_is_there() {
        assert!(ICONS.len() > 120);
        let src = [include_str!("queueing.rs"), include_str!("strengths.rs"), include_str!("skipping.rs"), include_str!("spoolman_box.rs"), include_str!("diary.rs"), include_str!("cable.rs"), include_str!("mesh_box.rs"), include_str!("takeover.rs"), include_str!("network.rs"), include_str!("view.rs"), include_str!("panel.rs"), include_str!("page.rs"), include_str!("tools.rs"), include_str!("extra.rs"), include_str!("part_menu.rs"), include_str!("plate_box.rs"), include_str!("measure.rs"), include_str!("combine.rs"), include_str!("costs.rs"), include_str!("stock_box.rs"), include_str!("prints_box.rs"), include_str!("compare_box.rs")].concat();
        for name in src.split("icon(\"").skip(1).map(|t| t.split('"').next().unwrap()) { assert!(icon(name).contains("<path"), "{name}"); }
        for g in crate::middle::GROUPS { assert!(icon(g.icon).contains("<path"), "{}", g.icon); }
    }
}
