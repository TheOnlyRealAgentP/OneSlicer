//! The G-code around the move that is shown, in Pro's preview (the app's "Code").
use crate::{extra::*, state::State, words::escape as esc};
use std::fmt::Write;

/// `s.preview["code"]`: the engine's lines while the box is open.
pub fn section(s: &State) -> String {
    let lines = &s.preview["code"];
    let mut o = r#"<section aria-label="Print code">"#.to_string() + &button("code-show", "x:code:toggle", if lines.is_array() { "Close the print code" } else { "Show the print code" }, true);
    if lines.is_array() {
        o += r#"<ol class="code">"#;
        for l in lines.as_array().into_iter().flatten() {
            let _ = write!(o, r#"<li{}><small>{}</small> <b>{}</b>{} <i>{}</i></li>"#, if b(l, "current") { r#" aria-current="true""# } else { "" }, f(l, "id"), esc(t(l, "command")), esc(t(l, "parameters")), esc(t(l, "comment")));
        }
        o += "</ol>";
    }
    o + &button("export-obj", "x:export:obj", "Save the toolpaths as OBJ", true) + "</section>"
}

#[cfg(target_arch = "wasm32")]
pub mod run {
    use crate::page::*;
    use serde_json::{Value, json};
    use std::cell::Cell;
    thread_local! { static OPEN: Cell<bool> = const { Cell::new(false) }; static LOOKING: Cell<bool> = const { Cell::new(false) }; }

    async fn fetch() {
        let l = call("preview.gcode_lines", json!({"count": 12})).await.unwrap_or(Value::Null);
        with(|a| if a.s.preview.is_object() { a.s.preview["code"] = if l.is_array() { l } else { json!([]) } });
        render();
    }
    /// The picture moved: the lines follow, one look at a time.
    pub fn moved() {
        if !OPEN.get() || LOOKING.replace(true) { return }
        wasm_bindgen_futures::spawn_local(async { sleep(150).await; fetch().await; LOOKING.set(false); });
    }
    pub fn act(_: &str) {
        let open = with(|a| !a.s.preview["code"].is_array());
        OPEN.set(open);
        if open { job("", async { fetch().await; Ok(()) }) } else { with(|a| if let Some(o) = a.s.preview.as_object_mut() { o.remove("code"); }); render() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::sample;
    use crate::view::tests::sound;
    use serde_json::json;
    #[test]
    fn lines() {
        let mut s = sample();
        assert!(section(&s).contains("Show the print code"));
        s.preview = json!({"code": [{"id": 3, "command": "G1", "parameters": " X1", "comment": "; <a>", "current": true}]});
        let h = section(&s);
        sound(&h);
        assert!(h.contains("aria-current") && h.contains("&lt;a&gt;"), "{h}");
    }
}
