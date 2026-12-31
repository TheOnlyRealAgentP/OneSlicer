//! A drawing (SVG) on a part: the box of the app's SVG tool (`SvgPanel.kt`).
use crate::{extra::*, state::State, units};
use serde_json::Value;
use std::fmt::Write;

/// The shape as the engine tells it: closed rings, each a list of x, y.
fn preview(i: &Value) -> String {
    let mut d = String::new();
    let (mut w, mut h) = (0f64, 0f64);
    for ring in i["preview"].as_array().into_iter().flatten() {
        let p: Vec<f64> = ring.as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
        if p.len() < 6 { continue }
        for (k, c) in p.chunks_exact(2).enumerate() {
            (w, h) = (w.max(c[0]), h.max(c[1]));
            let _ = write!(d, "{}{:.4} {:.4}", if k == 0 { 'M' } else { 'L' }, c[0], c[1]);
        }
        d.push('Z');
    }
    if d.is_empty() || w <= 0. || h <= 0. { return String::new() }
    format!(r#"<svg class="shape" viewBox="0 0 {w:.4} {h:.4}" role="img" aria-label="The drawing"><path fill-rule="evenodd" d="{d}"/></svg>"#)
}
pub fn view(s: &State) -> String {
    let i = &s.info;
    if !b(i, "active") { return format!(r#"<p class="q" role="status">{}</p>{}"#, crate::words::escape(if t(i, "error").is_empty() { "Add a drawing: an SVG file." } else { t(i, "error") }), button("svg-pick", "x:svg:add", "Choose an SVG file", true)) }
    let l = &i["labels"];
    let mut o = preview(i);
    let _ = write!(o, r#"<p>{}.svg</p>"#, crate::words::escape(t(i, "name")));
    for w in strings(&i["warnings"]) { o += &warning(&w); }
    if !t(i, "error").is_empty() { o += &warning(t(i, "error")); }
    let _ = write!(o, r#"<div class="two">{}{}{}{}</div>"#, button("svg-change", "x:svg:change", t(l, "change_file"), true), button("svg-forget", "x:svg:forget", t(l, "forget"), b(i, "can_forget")),
        button("svg-bake", "x:svg:bake", t(l, "bake"), true), button("svg-save", "x:svg:save", t(l, "save_as"), true));
    // no "Reload": the page has a copy of the file, not the file; "Change file" takes it anew
    o += &length(s, "svg-depth", "x:svg:depth", t(l, "depth"), f(i, "depth"));
    o += &length(s, "svg-width", "x:svg:width", &format!("{}, X", t(l, "size")), f(i, "width"));
    o += &length(s, "svg-height", "x:svg:height", &format!("{}, Y", t(l, "size")), f(i, "height"));
    o += &check("svg-ratio", "x:svg:keep_ratio", "Keep the proportions", b(i, "keep_ratio"), true);
    if b(i, "scaled") { o += &button("svg-scale-reset", "x:svg:reset_scale", "Size as in the file", true); }
    o += &check("svg-surface", "x:svg:use_surface", t(l, "use_surface"), b(i, "use_surface"), b(i, "can_use_surface"));
    let d = (i["distance_range"][0].as_f64().unwrap_or(-10.), i["distance_range"][1].as_f64().unwrap_or(10.));
    o += &slider("svg-distance", "x:svg:distance", t(l, "distance"), &units::said(f(i, "distance"), s.unit(), 2), (d.0, d.1, 0.01), f(i, "distance"), b(i, "can_distance"));
    o += &slider("svg-rotation", "x:svg:rotation", t(l, "rotation"), &format!("{} \u{b0}", crate::words::number(f(i, "rotation"), 1)), (-180., 180., 1.), f(i, "rotation"), true);
    if b(i, "show_keep_up") { o += &check("svg-keep-up", "x:svg:keep_up", "Keep up", b(i, "keep_up"), true); }
    let _ = write!(o, r#"<p class="q">{}</p><div class="two">{}{}</div>"#, crate::words::escape(t(l, "mirror")), button("svg-mirror-x", "x:svg:mirror:x", "X", true), button("svg-mirror-y", "x:svg:mirror:y", "Y", true));
    o += &button("svg-face-camera", "x:svg:face_camera", t(l, "face_camera"), true);
    if b(i, "show_type") { o += &crate::text::kind(l, i, "svg"); }
    o
}

#[cfg(target_arch = "wasm32")]
pub mod run {
    use crate::{extra::run::*, page::*, units};
    use serde_json::{Value, json};
    use web_sys::File;

    async fn finish(r: Value) -> Result<(), String> {
        let close = r["close"] == true;
        with(|a| { if a.s.tool == "SVG" { if close { a.s.tool.clear(); a.s.info = Value::Null; } else if r.is_object() { a.s.info = r; } } a.files.clear(); });
        if close { call("gizmo.set", json!({"name": ""})).await?; }
        refresh().await
    }
    fn set(mut q: Value, done: bool) {
        if !done { q["final"] = json!(false); }
        job("", async move { let r = call("svg.set", q).await?; if done { finish(r).await } else { look(json!({"do": "redraw"})); Ok(()) } });
    }
    fn file(q: Value) {
        job("", async move { let r = call("svg.file", q).await?; finish(r).await });
    }
    /// Opens the tool with a drawing: a new part (or what `kind` says) of the chosen one, or a part of its own.
    pub async fn open(f: File, kind: String) -> Result<(), String> {
        show_tab(crate::state::Tab::Prepare);
        let path = write(&f, "").await?;
        with(|a| { a.s.tool = "SVG".into(); a.s.info = Value::Null; a.files.clear(); });
        let r = call("gizmo.set", json!({"name": "SVG", "path": path, "type": kind})).await?;
        with(|a| a.s.info = r);
        refresh().await
    }
    pub fn add(kind: String) {
        choose(".svg,image/svg+xml", false, "Adding the drawing", move |l| open(l[0].clone(), kind));
    }
    pub fn act(verb: &str, rest: &str, value: &str, done: bool) {
        match verb {
            "add" => add("part".into()),
            "change" => choose(".svg,image/svg+xml", false, "Reading the drawing", |l| async move { let p = write(&l[0], "").await?; let r = call("svg.file", json!({"what": "change", "path": p})).await?; finish(r).await }),
            "forget" | "bake" => file(json!({"what": verb})),
            "save" => job("Saving the drawing", async {
                let d = call("svg.file", json!({"what": "data"})).await?;
                save(d["data"].as_str().unwrap_or("").as_bytes(), d["name"].as_str().unwrap_or("shape.svg"))
            }),
            "depth" | "width" | "height" => match units::read(value, with(|a| a.s.unit())).filter(|v| *v > 0. && *v < 1e4) {
                Some(v) => { let mut q = json!({}); q[verb] = json!(v); set(q, true) }
                None => not_taken(value, "Size", "a length larger than 0"),
            },
            "keep_ratio" | "use_surface" | "keep_up" => { let mut q = json!({}); q[verb] = json!(value == "true"); set(q, true) }
            "distance" | "rotation" => { let mut q = json!({}); q[verb] = json!(value.parse::<f64>().unwrap_or(0.)); set(q, done) }
            "reset_scale" => set(json!({"reset_scale": true}), true),
            "face_camera" => set(json!({"face_camera": true}), true),
            "mirror" => set(json!({"mirror": rest}), true),
            "type" => set(json!({"type": rest}), true),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::sample;
    use crate::view::tests::sound;
    use serde_json::json;
    #[test]
    fn a_drawing_and_without_one() {
        let mut s = sample();
        s.info = json!({"active": true, "labels": {"depth": "Depth", "size": "Size", "mirror": "Mirror", "join": "Join"}, "name": "a<b", "preview": [[0, 0, 1, 0, 1, 1]], "depth": 2.0, "width": 30.0, "height": 15.0, "show_type": true});
        let h = view(&s);
        sound(&h);
        assert!(h.contains("a&lt;b.svg") && h.contains("fill-rule") && h.contains("Join"), "{h}");
        s.info = json!({"active": false});
        assert!(view(&s).contains("Choose an SVG file"));
    }
}
