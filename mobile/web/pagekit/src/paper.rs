//! The drawing of a part on paper: the sheet, which lies where the 3D view is, and what can be chosen about it. The same words and order as in
//! the app (`LeafPage.kt`); the engine draws the sheet and says it as lines in millimeters.
use crate::{
    design::{note, said, section, seg, sentence, wide},
    draw::icon,
    state::{Mode, State},
    words::escape as esc,
};
use serde_json::Value;
use std::fmt::Write;

const PAPERS: [(&str, &str); 4] = [("a4", "A4"), ("a3", "A3"), ("letter", "Letter"), ("tabloid", "Tabloid")];
const SEATS: [(&str, &str); 4] = [("front", "Front"), ("side", "Side"), ("top", "From above"), ("slanted", "Slanted")];
/// Where paper is not A4.
const LETTER: [&str; 14] = ["us", "ca", "mx", "ph", "cl", "co", "ve", "gt", "cr", "pa", "do", "sv", "ni", "pr"];

/// Is Letter the usual paper where the browser is ("en-US", "es_MX")?
pub fn letter(language: &str) -> bool {
    language.to_ascii_lowercase().split(['-', '_']).skip(1).any(|p| LETTER.contains(&p))
}

fn t<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn list<'a>(v: &'a Value, k: &str) -> impl Iterator<Item = &'a Value> + Clone {
    v[k].as_array().map(Vec::as_slice).unwrap_or_default().iter()
}
fn numbers(v: &Value) -> Vec<f64> {
    v.as_array().into_iter().flatten().filter_map(Value::as_f64).collect()
}

/// Width and height of the sheet in mm.
pub fn size(paper: &Value) -> (f64, f64) {
    (paper["w"].as_f64().filter(|w| *w > 0.).unwrap_or(297.), paper["h"].as_f64().filter(|h| *h > 0.).unwrap_or(210.))
}

/// White paper with black lines. One millimeter is one point here; the page moves and enlarges all of it (`#marks`, --k, --x, --y).
pub fn sheet(paper: &Value) -> String {
    let (w, h) = size(paper);
    let mut o = format!(r#"<svg id="sheet" viewBox="0 0 {w} {h}" width="{w}" height="{h}" role="img" aria-label="The sheet"><rect width="{w}" height="{h}"/>"#);
    let way = |l: &[f64]| {
        let mut o = String::new();
        for (i, p) in l.chunks_exact(2).enumerate() { let _ = write!(o, "{}{:.2} {:.2}", if i == 0 { 'M' } else { 'L' }, p[0], h - p[1]); }
        o
    };
    // the lines of each pen as one path
    let mut pens: Vec<(String, String)> = Vec::new();
    for l in list(paper, "lines") {
        let dash: Vec<String> = numbers(&l[2]).iter().map(f64::to_string).collect();
        let pen = format!(r#"style="--w:{}px{}""#, l[1].as_f64().unwrap_or(0.25), if dash.is_empty() { String::new() } else { format!(";stroke-dasharray:{}", dash.join(" ")) });
        let d = way(&numbers(&l[3]));
        match pens.iter_mut().find(|p| p.0 == pen) { Some(p) => p.1 += &d, None => pens.push((pen, d)) }
    }
    for (pen, d) in pens { let _ = write!(o, r#"<path {pen} d="{d}"/>"#); }
    let arrows: String = list(paper, "arrows").map(|a| way(&numbers(a)) + "Z").collect();
    if !arrows.is_empty() { let _ = write!(o, r#"<path class="tips" d="{arrows}"/>"#); }
    let picked: String = list(paper, "picked").map(|a| way(&numbers(a))).collect();
    if !picked.is_empty() { let _ = write!(o, r#"<path class="picked" d="{picked}"/>"#); }
    let at = numbers(&paper["size"]);
    for x in list(paper, "words") {
        let n = |k: &str| x[k].as_f64().unwrap_or(0.);
        let on = at.len() == 2 && (at[0] - n("x")).hypot(at[1] - n("y")) < n("h") * 1.5;
        let (x0, y0, turn) = (n("x"), h - n("y"), n("turn"));
        let _ = write!(o, r#"<text x="{x0:.2}" y="{y0:.2}" font-size="{:.2}" text-anchor="{}"{}{}>{}</text>"#, n("h") / 0.7, ["start", "middle", "end"][(n("hold") as usize).min(2)],
            if on { r#" class="picked""# } else if x["small"] == true { r#" class="small""# } else { "" }, if turn == 0. { String::new() } else { format!(r#" transform="rotate({} {x0:.2} {y0:.2})""#, -turn) }, esc(t(x, "text")));
    }
    o + "</svg>"
}

/// How the sheet lies in the picture: points for a millimeter, and where its upper left corner is. It is never lost out of the picture.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub k: f64,
    pub x: f64,
    pub y: f64,
}
const MARGIN: f64 = 20.;
impl Place {
    /// as large as fits, below what is said
    pub fn fit(sheet: (f64, f64), room: (f64, f64)) -> Place {
        let k = ((room.0 - 2. * MARGIN) / sheet.0).min((room.1 - 2. * MARGIN) / sheet.1).max(0.05);
        Place { k, x: (room.0 - sheet.0 * k) / 2., y: (room.1 - sheet.1 * k) / 2. }
    }
    /// larger or smaller around a point that stays where it is, and moved
    pub fn moved(self, by: f64, around: (f64, f64), way: (f64, f64), sheet: (f64, f64), room: (f64, f64)) -> Place {
        let fit = Self::fit(sheet, room).k;
        let k = (self.k * by).clamp(fit * 0.5, fit * 40.);
        let one = |a: f64, o: f64, w: f64, s: f64, r: f64| { let edge = (2. * MARGIN).min(r / 2.); (a - (a - o) * (k / self.k) + w).clamp(edge - s * k, (r - edge).max(edge - s * k)) };
        Place { k, x: one(around.0, self.x, way.0, sheet.0, room.0), y: one(around.1, self.y, way.1, sheet.1, room.1) }
    }
    /// where on the paper that is, from its lower left corner, and how far a finger reaches there
    pub fn on_paper(self, at: (f64, f64), sheet: (f64, f64)) -> (f64, f64, f64) {
        ((at.0 - self.x) / self.k, sheet.1 - (at.1 - self.y) / self.k, 14. / self.k)
    }
}

/// The tools over the sheet, and what there is to say.
pub fn over(s: &State) -> String {
    let (d, l) = (&s.design, &s.design.v["leaf"]);
    let b = |id: &str, name: &str, ic: &str| format!(r#"<button id="d-{id}" data-do="d-paper_{id}" title="{name}">{}<span>{name}</span></button>"#, icon(ic));
    let mut o = format!(r#"<div class="tools all designs" role="toolbar" aria-label="The sheet"><div>{}{}{}</div></div>"#, b("fit", "Fit", "fit"), b("closer", "Closer", "plus"), b("farther", "Farther", "minus"));
    let work = crate::design::busy(d);
    let many = s.mode() != Mode::Easy;
    let words = work.as_ref().map(|(w, p, _)| if *p >= 0 { format!("{w}  {p} %") } else { w.clone() }).or_else(|| said(&d.v, "message")).or_else(|| said(l, "said"))
        .or_else(|| (many && list(l, "sizes").next().is_none() && list(l, "offers").next().is_none()).then(|| "Touch a line or a circle for its size, or two for the distance between them.".to_string()));
    if let Some(w) = words {
        let _ = write!(o, r#"<div class="told" id="d-told" role="status"{}><p>{}</p>{}</div>"#, if work.is_some() { r#" aria-busy="true""# } else { "" }, esc(&w), if work.is_some_and(|b| b.2) { r#"<button id="d-cancel" data-do="d-cancel_open">Cancel</button>"# } else { "" });
    }
    o
}

pub fn main_action(s: &State, id: &str) -> String {
    let able = s.design.v["leaf"]["ready"] == true && list(&s.design.paper, "lines").next().is_some();
    format!(r#"<button class="main" id="go{id}" data-do="d-paper_save:pdf"{}>{}<span>Save as PDF</span></button>"#, if able { "" } else { " disabled" }, icon("save"))
}

fn switch(id: &str, name: &str, sub: &str, on: bool, able: bool) -> String {
    format!(r#"<label class="switch"><span><b>{name}</b>{}</span><input type="checkbox" role="switch" id="d-paper-{id}" data-do="d-paper_set:{id}"{}{}><i></i></label>"#, if sub.is_empty() { String::new() } else { format!("<small>{sub}</small>") }, if on { " checked" } else { "" }, if able { "" } else { " disabled" })
}
fn pick(id: &str, name: &str, options: &[(String, String)], now: &str) -> String {
    let l: String = options.iter().map(|(v, t)| format!(r#"<option value="{}"{}>{}</option>"#, esc(v), if v == now { " selected" } else { "" }, esc(t))).collect();
    format!(r#"<label class="line-num"><span>{name}</span><select id="d-paper-{id}" data-do="d-paper_set:{id}">{l}</select></label>"#)
}

pub fn panel(s: &State) -> String {
    let l = &s.design.v["leaf"];
    let more = s.mode() != Mode::Easy;
    let ready = l["ready"] == true;
    let mut o = format!(r#"<header class="named"><h2 id="d-title">Drawing on paper</h2><button class="quiet" id="d-done" data-do="d-paper_close">{}<span>Done</span></button></header>"#, icon("check"));
    o += &section("Save as", &format!(r#"<div class="two">{}{}</div>"#, wide("d-save-pdf", "d-paper_save:pdf", "", "PDF", ready), wide("d-save-dxf", "d-paper_save:dxf", "", "DXF", ready)));
    // what was touched comes first, it is what one is doing
    let offers: String = list(l, "offers").map(|x| format!(r#"<button class="chip" id="d-size-{0}" data-do="d-act:size:{0}">{1}</button>"#, esc(t(x, "id")), esc(&sentence(&x["name"])))).collect();
    if !offers.is_empty() { o += &section("Add a size", &format!(r#"<div class="offers">{offers}</div>"#)); }
    if more {
        let sizes: String = list(l, "sizes").map(|z| {
            let words = if z["lost"] == true { "Its line is gone".to_string() } else { esc(t(z, "text")) };
            format!(r#"<li{}><span>{words}</span><button class="quiet square" id="d-unsize-{1}" data-do="d-act:unsize:{1}" aria-label="Remove this size: {words}">{2}</button></li>"#, if z["lost"] == true { r#" class="bad""# } else if z["picked"] == true { r#" class="on""# } else { "" }, z["id"], icon("close"))
        }).collect();
        if !sizes.is_empty() { o += &section("Added sizes", &format!(r#"<ul class="steps">{sizes}</ul>"#)); }
    }
    let bodies: Vec<(String, String)> = list(l, "bodies").map(|b| (b[0].to_string(), b[1].as_str().unwrap_or("").to_string())).collect();
    if bodies.len() > 1 { o += &section("", &pick("body", "Part", &bodies, &l["body"].to_string())); }
    o += &section("Paper", &seg("d-paper-paper", "Paper", &PAPERS, t(l, "paper"), "d-paper_set:paper"));
    let third = l["third"] == true;
    o += &section("Arrangement", &(seg("d-paper-third", "Arrangement", &[("off", "European"), ("on", "American")], if third { "on" } else { "off" }, "d-paper_set:third") + &note(if third { "The view from above stands above, the right side to the right." } else { "The view from above stands below, the left side to the right." })));
    if more {
        let seats: Vec<&str> = list(l, "seats").filter_map(Value::as_str).collect();
        let mut b: String = SEATS.iter().map(|(id, name)| switch(id, name, "", seats.contains(id), !seats.contains(id) || seats.len() > 1)).collect();
        let auto = t(l, "scale") == "auto";
        let mut scales = vec![("auto".to_string(), if auto && !t(l, "drawn").is_empty() { format!("As large as fits, {}", t(l, "drawn")) } else { "As large as fits".into() })];
        scales.extend(list(l, "scales").filter_map(Value::as_str).map(|x| (x.to_string(), x.to_string())));
        b += &pick("scale", "Scale", &scales, t(l, "scale"));
        b += &switch("hidden", "Hidden lines", "Dashed, what lies behind", l["hidden"] == true, true);
        b += &switch("holes", "Sizes of holes and pins", "", l["holes"] == true, true);
        b += &switch("cut", "Cut open", "The front view shows the inside", l["cut"] == true, seats.contains(&"front"));
        o += &section("Views", &b);
        o += &section("Title block", &[("material", "Material"), ("person", "Drawn by"), ("note", "Note")].map(|(k, name)| format!(r#"<label class="typed"><span>{name}</span><input type="text" id="d-paper-{k}" data-do="d-paper_set:{k}" value="{}" autocomplete="off"></label>"#, esc(t(l, k)))).concat());
    }
    o + &section("", &(note("Printed at 100 % the PDF has the scale it says. The sheet follows when the part changes.") + &if more { String::new() } else { note("Intermediate has more: other views and scales, sizes by touch, a view cut open.") }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Tab;
    use serde_json::json;

    fn sample() -> State {
        let mut s = crate::state::tests::sample();
        s.tab = Tab::Design;
        s.design.v = json!({"leaf": {"number": 4, "paper": "a4", "third": false, "scale": "auto", "drawn": "2:1", "scales": ["1:1", "2:1"], "seats": ["front", "top"], "hidden": true, "holes": false, "cut": false, "body": 2, "bodies": [[1, "Box"], [2, "Lid <2>"]],
            "material": "PLA", "person": "", "note": "", "date": "2026-12-30", "sizes": [{"id": 7, "text": "20", "picked": true, "lost": false}, {"id": 8, "text": "", "picked": false, "lost": true}], "offers": [{"id": "long", "name": {"msg": "Length", "args": []}}], "said": null, "ready": true}});
        s.design.paper = json!({"w": 297.0, "h": 210.0, "lines": [["outline", 0.5, [], [10.0, 10.0, 20.0, 10.0, 20.0, 30.0]], ["outline", 0.5, [], [1.0, 1.0, 2.0, 2.0]], ["hidden", 0.25, [2.0, 1.0], [0.0, 0.0, 5.0, 5.0]]],
            "arrows": [[1.0, 1.0, 2.0, 2.0, 3.0, 1.0]], "words": [{"x": 100.0, "y": 50.0, "h": 3.5, "text": "a < b", "turn": 90.0, "hold": 1, "small": false}], "picked": [[10.0, 10.0, 20.0, 10.0]], "size": [100.0, 50.0]});
        s
    }

    #[test]
    fn the_sheet_is_drawn_from_the_lines() {
        let s = sample();
        let h = sheet(&s.design.paper);
        crate::view::tests::sound(&h);
        // two lines of one pen are one path; up on the paper is up
        assert_eq!(h.matches("<path").count(), 4, "{h}");
        assert!(h.contains("M10.00 200.00L20.00 200.00L20.00 180.00M1.00 209.00") && h.contains("stroke-dasharray:2 1") && h.contains(r#"rotate(-90 100.00 160.00)"#) && h.contains("a &lt; b") && h.contains(r#"<text x="100.00" y="160.00" font-size="5.00" text-anchor="middle" class="picked""#), "{h}");
        assert_eq!(size(&Value::Null), (297., 210.));
    }

    #[test]
    fn everything_about_the_sheet_can_be_chosen() {
        let mut s = sample();
        s.choice.mode = "easy".into();
        let easy = panel(&s);
        crate::view::tests::sound(&easy);
        assert!(easy.contains("Length") && !easy.contains("Title block") && easy.contains("Intermediate has more") && easy.contains(r#"id="d-paper-paper-a4" data-do="d-paper_set:paper:a4" checked"#), "{easy}");
        assert!(!over(&s).contains("d-told"));
        s.choice.mode = "middle".into();
        s.design.v["leaf"]["offers"] = json!([]);
        let h = panel(&s);
        crate::view::tests::sound(&h);
        for x in ["Added sizes", "Its line is gone", "As large as fits, 2:1", "Lid &lt;2&gt;", r#"id="d-paper-hidden" data-do="d-paper_set:hidden" checked"#, "Drawn by", r#"<option value="2" selected>"#] { assert!(h.contains(x), "{x}: {h}"); }
        assert!(main_action(&s, "2").contains(r#"id="go2""#) && !main_action(&s, "").contains("disabled"));
        s.design.v["leaf"]["sizes"] = json!([]);
        let h = over(&s);
        crate::view::tests::sound(&h);
        assert!(h.contains("Touch a line or a circle"));
        // one view has to stay
        s.design.v["leaf"]["seats"] = json!(["top"]);
        let h = panel(&s);
        assert!(h.contains(r#"id="d-paper-top" data-do="d-paper_set:top" checked disabled"#) && h.contains(r#"data-do="d-paper_set:cut" disabled"#));
    }

    #[test]
    fn the_sheet_is_never_lost() {
        let (paper, room) = ((297., 210.), (1014., 716.));
        let f = Place::fit(paper, room);
        assert!((f.y - 20.).abs() < 0.01 && f.x > 20. && (f.k - 676. / 210.).abs() < 0.001);
        // a place under a finger stays there while the sheet grows
        let p = f.moved(2., (300., 200.), (0., 0.), paper, room);
        let (a, b) = (f.on_paper((300., 200.), paper), p.on_paper((300., 200.), paper));
        assert!((a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9 && (a.2 / b.2 - 2.).abs() < 1e-9);
        let mut seed = 3u64;
        let mut r = |from: f64, to: f64| { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); from + (seed >> 33) as f64 / (1u64 << 31) as f64 * (to - from) };
        for _ in 0..2000 {
            let room = (r(60., 2000.), r(60., 1500.));
            let mut p = Place::fit(paper, room);
            for _ in 0..12 {
                p = p.moved(r(0.3, 3.), (r(0., room.0), r(0., room.1)), (r(-900., 900.), r(-900., 900.)), paper, room);
                assert!(p.x < room.0 - 9. && p.x + paper.0 * p.k > 9. && p.y < room.1 - 9. && p.y + paper.1 * p.k > 9., "{p:?} {room:?}");
            }
        }
    }

    #[test]
    fn paper_is_what_is_usual_there() {
        for (l, yes) in [("en-US", true), ("es_MX", true), ("en-GB", false), ("de", false), ("en-Latn-CA", true), ("", false), ("us", false)] { assert_eq!(letter(l), yes, "{l}"); }
    }
}
