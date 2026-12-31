//! The dovetail cut, which side each piece of a cut goes to (`CutPanel` of `GizmoPanel.kt`), and the small gaps of color painting.
use crate::{extra::*, state::State};
use serde_json::Value;

/// The rows between the height of the cut and what becomes of the halves. `c`: the engine's `gizmo.cut_info`.
pub fn rows(s: &State, c: &Value) -> String {
    let g = &c["groove"];
    let dove = g["mode"] == 1;
    if c["connectors"].as_u64().unwrap_or(0) > 0 { return String::new() }
    let ways = [("0".to_string(), "Planar".to_string()), ("1".to_string(), "Dovetail".to_string())];
    let mut o = seg("cut-mode", "Mode", "x:groove:mode", &ways, if dove { "1" } else { "0" });
    if !dove { return o }
    o += r#"<h3>Groove</h3>"#;
    let angle = |id: &str, key: &str, name: &str| field(id, &format!("x:groove:{key}"), name, &crate::words::number(f(g, key), 1), "\u{b0}");
    o += &length(s, "groove-depth", "x:groove:depth", "Depth", f(g, "depth"));
    o += &length(s, "groove-depth-tol", "x:groove:depth_tol", "Depth \u{b1}", f(g, "depth_tol"));
    o += &length(s, "groove-width", "x:groove:width", "Width", f(g, "width"));
    o += &length(s, "groove-width-tol", "x:groove:width_tol", "Width \u{b1}", f(g, "width_tol"));
    o += &angle("groove-flaps", "flaps_angle", "Flap Angle");
    o += &angle("groove-angle", "angle", "Groove Angle");
    o += &field("groove-count", "x:groove:count", "Count", &f(g, "count").to_string(), "");
    if f(g, "count") > 1. { o += &length(s, "groove-gap", "x:groove:gap", "Gap", f(g, "gap")); }
    if g["valid"] == false { o += &warning("Cut plane with groove is invalid"); }
    o + &button("groove-reset", "x:groove:reset", "Reset the groove", true)
}
/// Said under the cut: how a piece changes sides.
pub fn hint(c: &Value) -> String {
    if c["groove"]["mode"] == 1 { return String::new() }
    r#"<p class="q">A right click or a long press on a piece moves it to the other side.</p>"#.into()
}
/// Color painting: small patches can take the color around them (the app's "Gap area").
pub fn gaps(s: &State) -> String {
    // the engine does not tell the area back: it is remembered beside the choices of the cut
    let v = f(&s.cut, "gap_area");
    slider("paint-gap", "x:groove:gap_area", "Gap area", &crate::words::number(v, 1), (0., 5., 0.1), v, true) + &button("paint-gap-go", "x:groove:gap_fill", "Fill the small gaps", true)
}

#[cfg(target_arch = "wasm32")]
pub mod run {
    use crate::{page::*, units};
    use serde_json::{Value, json};
    fn set(cmd: &'static str, q: Value) {
        job("", async move { call(cmd, q).await?; tool_info().await?; render(); Ok(()) });
    }
    pub fn act(verb: &str, rest: &str, value: &str) {
        let v = value.trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0. && *v < 1e5);
        let mut q = json!({});
        match verb {
            "mode" => q["mode"] = json!(rest.parse::<i64>().unwrap_or(0)),
            "reset" => q["reset"] = json!(true),
            "depth" | "depth_tol" | "width" | "width_tol" | "gap" => match units::read(value, with(|a| a.s.unit())).filter(|v| *v >= 0. && *v < 1e5) {
                Some(v) => q[verb] = json!(v),
                None => return not_taken(value, "Groove", "a length"),
            },
            "flaps_angle" | "angle" => match v { Some(v) => q[verb] = json!(v), None => return not_taken(value, "Angle", "a number") },
            "count" => match v.filter(|v| *v >= 1.) { Some(v) => q["count"] = json!(v as i64), None => return not_taken(value, "Count", "a number from 1") },
            "gap_area" => { q["gap_area"] = json!(v.unwrap_or(0.)); return job("", async move { let area = q["gap_area"].clone(); let p = call("paint.set", q).await?; with(|a| { a.s.info["paint"] = p; if !a.s.cut.is_object() { a.s.cut = json!({}); } a.s.cut["gap_area"] = area; }); look(json!({"do": "redraw"})); Ok(()) }) }
            "gap_fill" => return job("", async { let p = call("paint.gap_fill", json!({})).await?; with(|a| { a.s.info["paint"] = p; a.files.clear(); }); refresh().await }),
            _ => return,
        }
        set("gizmo.cut_groove", q);
    }
    /// The piece under the pointer changes sides.
    pub fn toggle(x: f64, y: f64) {
        set("gizmo.cut_part_toggle", json!({"x": x, "y": y}));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::sample;
    use crate::view::tests::sound;
    use serde_json::json;
    #[test]
    fn planar_or_dovetail() {
        let s = sample();
        let mut c = json!({"groove": {"mode": 0}});
        let h = rows(&s, &c);
        assert!(h.contains("Dovetail") && !h.contains("Flap Angle") && !hint(&c).is_empty());
        c = json!({"groove": {"mode": 1, "depth": 5, "width": 8, "flaps_angle": 60, "count": 2, "gap": 10, "valid": false}});
        let h = rows(&s, &c);
        sound(&h);
        assert!(h.contains("Flap Angle") && h.contains("groove-gap") && h.contains("invalid"), "{h}");
        assert!(rows(&s, &json!({"connectors": 2})).is_empty());
        assert!(gaps(&s).contains("Fill the small gaps"));
    }
}
