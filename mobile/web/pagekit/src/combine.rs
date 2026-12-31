//! Join, cut out or overlap two parts of one model (`MeshBooleanPanel.kt`).
use crate::{extra::*, state::State};
use std::fmt::Write;

pub fn view(s: &State) -> String {
    let i = &s.info;
    if !b(i, "active") { return r#"<p class="q" role="status">Choose a model that has two parts or more.</p>"#.into() }
    let l = &i["labels"];
    let mode = t(i, "mode");
    let modes: Vec<(String, String)> = ["union", "difference", "intersection"].iter().map(|m| (m.to_string(), t(l, m).to_string())).collect();
    let mut o = seg("combine-mode", "What is done", "x:combine:mode", &modes, mode);
    for (cap, which, name, reset) in [("cap1", "source", "src", "reset_src"), ("cap2", "tool", "tool", "reset_tool")] {
        let name = t(i, name);
        let _ = write!(o, r#"<div class="found"><span>{}</span><button class="wide" id="combine-{which}" data-do="x:combine:selecting:{which}" aria-pressed="{}">{}</button></div>"#, crate::words::escape(t(l, cap)), t(i, "selecting") == which, crate::words::escape(t(l, if name.is_empty() { "select" } else { "selected" })));
        if !name.is_empty() { let _ = write!(o, r#"<div class="found"><b>{}</b><button class="quiet square" id="combine-{reset}" data-do="x:combine:{reset}" aria-label="Choose it again">{}</button></div>"#, crate::words::escape(name), crate::draw::icon("close")); }
    }
    o += r#"<p class="q">Press the part in the picture.</p>"#;
    if mode != "union" { o += &check("combine-delete", "x:combine:delete_input", t(l, "delete_input"), b(i, "delete_input"), true); }
    o += &main_button("combine-go", "x:combine:apply", t(l, mode), !t(i, "src").is_empty() && !t(i, "tool").is_empty());
    o
}

#[cfg(target_arch = "wasm32")]
pub mod run {
    use crate::{page::*, words::{Notice, Tone}};
    use serde_json::{Value, json};
    fn set(q: Value) {
        job("", async move { let r = call("boolean.set", q).await?; with(|a| a.s.info = r); look(json!({"do": "redraw"})); Ok(()) });
    }
    pub fn act(verb: &str, rest: &str, value: &str) {
        match verb {
            "mode" => set(json!({"mode": rest})),
            "selecting" => set(json!({"selecting": rest})),
            "reset_src" | "reset_tool" => { let mut q = json!({}); q[verb] = json!(true); set(q) }
            "delete_input" => set(json!({"delete_input": value == "true"})),
            "apply" => job("Working out the new shape", async {
                let r = call("boolean.apply", json!({})).await?;
                if let Some(w) = r["warning"].as_str().filter(|w| !w.is_empty()) { with(|a| a.s.notices.push(Notice::new(Tone::Warn, w, "", &[]))); }
                with(|a| a.files.clear());
                refresh().await
            }),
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
    fn two_parts_and_a_button() {
        let mut s = sample();
        s.info = json!({"active": true, "mode": "difference", "selecting": "tool", "src": "a", "tool": "", "labels": {"union": "Union", "difference": "Difference", "intersection": "Intersection", "cap1": "Subtract from", "cap2": "Subtract with", "select": "Select", "selected": "Selected", "delete_input": "Delete input"}});
        let h = view(&s);
        sound(&h);
        assert!(h.contains("Subtract with") && h.contains("disabled") && h.contains("Delete input"), "{h}");
        s.info["tool"] = json!("b");
        assert!(!view(&s).contains(r#"data-do="x:combine:apply" disabled"#));
    }
}
