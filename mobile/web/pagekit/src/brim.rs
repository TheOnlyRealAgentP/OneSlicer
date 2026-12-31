//! Brim ears (`BrimEarsPanel.kt`): little discs of brim at the corners that lift. A press on the part adds one.
use crate::{extra::*, state::State, units, words::escape as esc};
use std::fmt::Write;

pub fn view(s: &State) -> String {
    let i = &s.info;
    if !b(i, "active") { return r#"<p class="q" role="status">Choose one part.</p>"#.into() }
    let l = &i["labels"];
    let len = |v: f64| units::said(v, s.unit(), 2);
    let mut o = slider("brim-radius", "x:brim:radius", t(l, "brim_ear_radius"), &len(f(i, "radius")), (0.5, 20., 0.5), f(i, "radius").min(20.), true);
    o += &slider("brim-angle", "x:brim:max_angle", t(l, "max_angle"), &format!("{} \u{b0}", crate::words::number(f(i, "max_angle"), 0)), (0., 180., 1.), f(i, "max_angle"), true);
    let far = f(i, "detection_radius_max").max(1.);
    o += &slider("brim-detect", "x:brim:detection_radius", t(l, "detection_radius"), &len(f(i, "detection_radius")), (0., far, 0.1), f(i, "detection_radius"), true);
    let _ = write!(o, "<p>{}: {}</p>{}", esc(t(l, "create")), f(i, "count"), button("brim-auto", "x:brim:auto_generate", t(l, "auto_generate"), true));
    let _ = write!(o, r#"<p class="q">{}</p><div class="two">{}{}</div>"#, esc(t(l, "remove")), button("brim-remove", "x:brim:remove_selected", t(l, "remove_selected"), b(i, "any_selected")), button("brim-remove-all", "x:brim:remove_all", t(l, "remove_all"), f(i, "count") > 0.));
    if b(i, "brim_not_painted") { o += &warning(t(l, "warning_painted")); o += &button("brim-painted", "x:brim:painted", t(l, "set_painted"), true); }
    if f(i, "invalid") > 0. { o += &warning(t(l, "invalid")); }
    o + r#"<p class="q">Press the part to add an ear or choose one. The other button takes one away.</p>"#
}

#[cfg(target_arch = "wasm32")]
pub mod run {
    use crate::page::*;
    use serde_json::{Value, json};
    fn set(cmd: &'static str, q: Value) {
        job("", async move { let r = call(cmd, q).await?; with(|a| { if a.s.tool == "Brim ears" && r.is_object() { a.s.info = r; } a.files.clear(); }); refresh().await });
    }
    pub fn act(verb: &str, value: &str, done: bool) {
        let v = value.parse::<f64>().unwrap_or(0.);
        match verb {
            "radius" => set("brim_ears.set", json!({"radius": v, "final": done})),
            "max_angle" | "detection_radius" => if done { let mut q = json!({}); q[verb] = json!(v); set("brim_ears.set", q) },
            "painted" => set("brim_ears.set", json!({"painted": true})),
            "auto_generate" | "remove_selected" | "remove_all" => set("brim_ears.action", json!({"what": verb})),
            _ => {}
        }
    }
    pub fn tap(x: f64, y: f64, remove: bool) {
        set("brim_ears.tap", json!({"x": x, "y": y, "remove": remove}));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::sample;
    use crate::view::tests::sound;
    use serde_json::json;
    #[test]
    fn the_ears() {
        let mut s = sample();
        s.info = json!({"active": true, "radius": 4.0, "max_angle": 125, "detection_radius": 1.0, "detection_radius_max": 40, "count": 3, "any_selected": false, "brim_not_painted": true,
            "labels": {"auto_generate": "Auto-generate", "remove_all": "All", "remove_selected": "Selected", "set_painted": "Set it"}});
        let h = view(&s);
        sound(&h);
        assert!(h.contains("Auto-generate") && h.contains("Set it") && h.contains(r#"id="brim-remove" data-do="x:brim:remove_selected" disabled"#), "{h}");
    }
}
