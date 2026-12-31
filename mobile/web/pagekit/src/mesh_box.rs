//! How even the plate of a Klipper printer is: what it has measured, as a surface seen from the front. Drawn by the engine's
//! src/printers/src/mesh.rs, the same picture as in the app; the page only turns it into SVG.
use crate::words::escape as esc;
use serde_json::Value;
use station::{mesh::{self, Mesh, Spot}, wire::Trouble};
use std::fmt::Write;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bed {
    pub printer: String,
    pub mesh: Option<Mesh>,
    pub area: Option<[f64; 4]>,
    pub turn: f64,
    /// the page is dark right now
    pub dark: bool,
    pub trouble: Option<Trouble>,
}

fn mm(v: f64) -> String { format!("{}{:.2}", if v > 0.004 { "+" } else if v < -0.004 { "−" } else { "" }, v.abs()) }

/// Instead of the printers, while it is open.
pub fn shown(b: &Bed) -> String {
    let mut o = String::from(r#"<div class="for bed">"#);
    if let Some(t) = &b.trouble { let _ = write!(o, r#"<div class="say bad" role="alert"><b>{}</b><p>{}</p></div>"#, esc(&t.text), esc(&t.hint)); }
    match &b.mesh {
        None => if b.trouble.is_none() { o += r#"<div role="status"><p>Asking the printer</p><progress aria-label="Asking the printer"></progress></div>"#; },
        Some(m) => {
            let (low, high) = (m.lowest(), m.highest());
            let _ = write!(o, "<p>{}</p>", m.words());
            if !m.loaded { o += r#"<p class="q">This measurement is saved, but the printer does not use it right now.</p>"#; }
            o += &picture(m, b.area, b.turn, b.dark);
            let _ = write!(o, r#"<label class="turn"><span>Turn</span><input type="range" class="plain" id="bed-turn" data-do="plane-turn" min="-180" max="180" step="5" value="{:.0}"></label>"#, b.turn);
            let _ = write!(o, r#"<p>Lowest: {} mm, {}. Highest: {} mm, {}.</p><p class="q">Heights are drawn much larger than they are.</p>"#, mm(low.z), m.place(&low), mm(high.z), m.place(&high));
            if m.saved.len() > 1 {
                o += r#"<div class="chips" role="group" aria-label="Measurements">"#;
                for (i, n) in m.saved.iter().enumerate() { let _ = write!(o, r#"<button id="bed-saved-{i}" data-do="plane:saved:{i}" aria-pressed="{}">{}</button>"#, *n == m.name, esc(n)); }
                o += "</div>";
            }
            o += r#"<details><summary>All numbers</summary><div class="grid"><table><caption class="sr">From the back to the front, millimeters</caption>"#;
            for r in m.rows.iter().rev() { o += "<tr>"; for z in r { let _ = write!(o, "<td>{}</td>", mm(*z)); } o += "</tr>"; }
            o += r#"</table></div><p class="q">Front of the plate</p></details>"#;
        }
    }
    o + r#"<div class="two"><button class="wide" id="bed-again" data-do="plane:again">Read again</button><button class="wide" id="bed-close" data-do="plane:close">Back</button></div></div>"#
}

fn picture(m: &Mesh, area: Option<[f64; 4]>, turn: f64, dark: bool) -> String {
    let v = mesh::view(m, area, turn);
    let at = |p: &Value| (p[0].as_f64().unwrap_or(0.0), p[1].as_f64().unwrap_or(0.0));
    let (w, h) = at(&v["size"]);
    // letters as large as on the rest of the page, whatever the plate measures
    let unit = w.max(1.0) / 100.0;
    let line = |l: &Value| l.as_array().into_iter().flatten().map(|p| { let (x, y) = at(p); format!("{x},{y}") }).collect::<Vec<_>>().join(" ");
    let room = 8.0 * unit;
    let mut o = format!(r#"<svg class="surface" viewBox="{:.1} {:.1} {:.1} {:.1}" role="img" aria-label="The plate as a surface: lowest {} mm, highest {} mm"><polygon class="plate" points="{}"/>"#, -room, -room, w + 2.0 * room, h + 1.5 * room, mm(m.lowest().z), mm(m.highest().z), line(&v["plate"]));
    for f in v["faces"].as_array().into_iter().flatten() {
        let c = mesh::color(f[1].as_f64().unwrap_or(0.0), dark);
        let _ = write!(o, r#"<polygon points="{}" fill="{c}"/>"#, line(&f[0]));
    }
    for (key, s) in [("low", m.lowest()), ("high", m.highest())] { o += &mark(&v[key], s, unit, w); }
    let scale = v["scale"].as_f64().unwrap_or(1.0);
    let ends = [-1.0, 0.0, 1.0].map(|l| mesh::color(l, dark));
    o + &format!(r#"</svg><div class="scale-of" aria-hidden="true"><i style="background:linear-gradient(90deg,{},{},{})"></i><span>{} mm</span><span>0</span><span>{} mm</span></div>"#, ends[0], ends[1], ends[2], mm(-scale), mm(scale))
}
fn mark(v: &Value, s: Spot, unit: f64, wide: f64) -> String {
    let at = |p: &Value| (p[0].as_f64().unwrap_or(0.0), p[1].as_f64().unwrap_or(0.0));
    let ((x, y), (fx, fy)) = (at(&v[0]), at(&v[1]));
    let end = x > wide * 0.75;
    format!(r#"<line x1="{x}" y1="{y}" x2="{fx}" y2="{fy}"/><circle cx="{x}" cy="{y}" r="{:.2}"/><text x="{:.2}" y="{:.2}" font-size="{:.2}"{}>{}</text>"#, 1.1 * unit, if end { x - 2.0 * unit } else { x + 2.0 * unit }, y - 1.6 * unit, 4.0 * unit, if end { r#" text-anchor="end""# } else { "" }, mm(s.z))
}

// ---- what it does; only in a browser ---------------------------------------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
pub use on_page::{act, heard, turn};
#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use crate::page::{dark, doors, render, with};
    use wasm_bindgen_futures::spawn_local;

    fn look(name: Option<String>) {
        let Some(printer) = with(|a| { let b = a.s.net.bed.as_mut()?; b.trouble = None; Some(b.printer.clone()) }) else { return };
        render();
        spawn_local(async move {
            let r = match doors() {
                (Some(s), _) => match s.mesh(&printer, name).await { Ok(()) => return, Err(t) => Err(t) },
                (_, Some(d)) => d.mesh(name.as_deref()).await,
                _ => return,
            };
            with(|a| if let Some(b) = &mut a.s.net.bed { match r { Ok((m, area)) => (b.mesh, b.area) = (Some(m), area), Err(t) => b.trouble = Some(t) } });
            render();
        });
    }
    /// The answer that comes through a station.
    pub fn heard(printer: &str, m: &Value, area: Option<[f64; 4]>, trouble: Option<Trouble>) {
        with(|a| if let Some(b) = a.s.net.bed.as_mut().filter(|b| b.printer == printer) { b.trouble = trouble; if let Some(m) = Mesh::read(m) { (b.mesh, b.area) = (Some(m), area) } });
    }
    pub fn turn(value: &str) { let now = dark(); with(|a| if let Some(b) = &mut a.s.net.bed { (b.turn, b.dark) = (value.parse().unwrap_or(b.turn), now) }); render() }
    pub fn act(what: &str) {
        match what.split_once(':').unwrap_or((what, "")) {
            ("open", _) => { let dark = dark(); with(|a| a.s.net.bed = a.s.net.chosen().map(|p| Bed { printer: p.id.clone(), turn: -30.0, dark, ..Bed::default() })); look(None) }
            ("again", _) => look(with(|a| a.s.net.bed.as_ref()?.mesh.as_ref().map(|m| m.name.clone()).filter(|n| !n.is_empty()))),
            ("saved", i) => look(with(|a| a.s.net.bed.as_ref()?.mesh.as_ref()?.saved.get(i.parse::<usize>().ok()?).cloned())),
            _ => { with(|a| a.s.net.bed = None); render() }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::tests::sound;
    use serde_json::json;

    #[test]
    fn what_is_drawn() {
        let own = json!({"profile_name": "a<b>", "mesh_min": [10, 10], "mesh_max": [210, 210], "probed_matrix": [[-0.1, 0.0], [0.05, 0.22]], "profiles": {"a<b>": {}, "hot": {}}});
        let mut b = Bed { mesh: Mesh::klipper(&own, None), area: Some([0.0, 0.0, 220.0, 220.0]), turn: -30.0, ..Bed::default() };
        for dark in [false, true] {
            b.dark = dark;
            let h = shown(&b);
            sound(&h);
            assert!(h.contains("Lowest: −0.10 mm, front left. Highest: +0.22 mm, back right.") && h.contains("plane:saved:1") && h.contains("a&lt;b&gt;") && h.matches("<polygon").count() == 577 && !h.contains("NaN"), "{}", &h[..400]);
        }
        b.mesh = None;
        assert!(shown(&b).contains("Asking the printer"));
        b.trouble = Some(Trouble::new("not_found", "The plate has <not> been measured yet.", "Start it"));
        let h = shown(&b);
        sound(&h);
        assert!(h.contains("&lt;not&gt;") && !h.contains("Asking the printer"));
    }
}
