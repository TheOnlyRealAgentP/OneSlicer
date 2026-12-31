//! Fewer triangles (`SimplifyPanel.kt`): the engine works while the box shows how far it is.
use crate::{extra::*, state::State};
use std::fmt::Write;

pub fn view(s: &State) -> String {
    let i = &s.info;
    if !t(i, "error").is_empty() { return warning(t(i, "error")) }
    if t(i, "name").is_empty() { return r#"<p class="q" role="status">Choose one part to simplify it.</p>"#.into() }
    let by_count = b(i, "use_count");
    let mut o = format!(r#"<div class="found"><span>Mesh name</span><b>{}</b></div><div class="found"><span>Triangles</span><b>{}</b></div>"#, crate::words::escape(t(i, "name")), f(i, "triangles"));
    let ways = [("false".to_string(), "Detail level".to_string()), ("true".to_string(), "Decimate ratio".to_string())];
    o += &seg("simplify-way", "How", "x:simplify:use_count", &ways, if by_count { "true" } else { "false" });
    if by_count {
        let v = f(i, "decimate_ratio").clamp(0., 100.);
        o += &slider("simplify-ratio", "x:simplify:decimate_ratio", "Decimate ratio", &format!("{} %", crate::words::number(v, 1)), (0., 100., 0.5), v, true);
    } else {
        let r = i["reduction"].as_i64().unwrap_or(2);
        o += &slider("simplify-level", "x:simplify:reduction", "Detail level", &crate::words::escape(i["levels"][r as usize].as_str().unwrap_or("")), (0., 4., 1.), r as f64, true);
    }
    let _ = write!(o, "<p>{}</p>", crate::words::escape(t(i, "count_text")));
    o += &check("simplify-wire", "x:simplify:wireframe", "Show wireframe", b(i, "wireframe"), true);
    if b(i, "running") { let _ = write!(o, r#"<p class="q" role="status" aria-busy="true">Working: {}%</p>"#, f(i, "progress")); }
    let _ = write!(o, r#"<div class="two">{}{}</div>"#, main_button("simplify-go", "x:simplify:apply", "Apply", !b(i, "running") && b(i, "ready")), button("simplify-no", "tool:", "Cancel", true));
    o
}

#[cfg(target_arch = "wasm32")]
pub mod run {
    use crate::{page::*, words::{Notice, Tone}};
    use serde_json::{Value, json};
    use std::cell::Cell;
    thread_local! { static WATCH: Cell<bool> = const { Cell::new(false) }; }
    fn unfinished(st: &Value) -> bool {
        st["running"] == true || st["cancelling"] == true || st["ready"] == false && st["error"].is_null() && st["name"].is_string()
    }
    pub async fn info() -> Result<Value, String> {
        let st = call("simplify.state", json!({})).await?;
        if unfinished(&st) { watch() }
        Ok(st)
    }
    /// Looks again a few times a second until the engine is done.
    fn watch() {
        if WATCH.replace(true) { return }
        wasm_bindgen_futures::spawn_local(async {
            for _ in 0..2400 {
                sleep(250).await;
                if with(|a| a.s.tool != "Simplify") { break }
                if with(|a| a.s.busy.is_some()) { continue }
                let Ok(st) = call("simplify.state", json!({})).await else { break };
                let done = !unfinished(&st);
                with(|a| if a.s.tool == "Simplify" { a.s.info = st });
                look(json!({"do": "redraw"}));
                render();
                if done { break }
            }
            WATCH.set(false);
        });
    }
    fn set(q: Value) {
        job("", async move { let st = call("simplify.set", q).await?; if unfinished(&st) { watch() } with(|a| a.s.info = st); look(json!({"do": "redraw"})); Ok(()) });
    }
    pub fn act(verb: &str, value: &str, done: bool) {
        // a slider is only taken when it is let go: every value starts the work anew
        if !done { return }
        let v = value.parse::<f64>().unwrap_or(0.);
        match verb {
            "reduction" => set(json!({"reduction": v as i64})),
            "decimate_ratio" => set(json!({"decimate_ratio": v})),
            "wireframe" => set(json!({"wireframe": value == "true"})),
            "apply" => job("Making it simpler", async {
                let r = call("simplify.apply", json!({})).await?;
                if let Some(n) = r["notice"].as_str().filter(|n| !n.is_empty()) { with(|a| a.s.notices.push(Notice::new(Tone::Warn, n, "", &[]))); }
                with(|a| { a.s.tool.clear(); a.s.info = Value::Null; a.files.clear(); });
                call("gizmo.set", json!({"name": ""})).await?;
                refresh().await
            }),
            _ => {}
        }
    }
    /// The choice between level and ratio comes with its value in the name.
    pub fn way(by_count: bool) {
        set(json!({"use_count": by_count}));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::sample;
    use crate::view::tests::sound;
    use serde_json::json;
    #[test]
    fn level_or_ratio() {
        let mut s = sample();
        s.info = json!({"name": "a", "triangles": 1000, "reduction": 3, "levels": ["Extra high", "High", "Medium", "Low", "Extra low"], "count_text": "300 triangles", "ready": true});
        let h = view(&s);
        sound(&h);
        assert!(h.contains("Low") && h.contains("300 triangles") && !h.contains(r#"data-do="x:simplify:apply" disabled"#), "{h}");
        s.info["running"] = json!(true);
        assert!(view(&s).contains("Working:"));
    }
}
