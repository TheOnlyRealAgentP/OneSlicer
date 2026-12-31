//! A long piece of the engine's work: what it is, how far it is, and "Cancel". The engine says it with the event `progress`
//! (`{"text", "percent", "cancel"}`, as in the app); `cancel` is the name of a command that only sets a flag (one of `PureCommands`).
//! With threads that command is run at once, beside the line of the others. Without threads the engine hears nothing while it works; there it looks,
//! each time it reports, whether an address of this page still exists, and "Cancel" takes the address away (`wantsOut` in worker.js, `Host_web.cpp`).
use crate::words::escape as esc;
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct Work {
    pub text: String,
    pub percent: i64,
    /// the command that ends it; empty: it cannot be left
    pub cancel: String,
    /// "Cancel" was pressed
    pub leaving: bool,
}
impl Work {
    /// Nothing: it is finished.
    pub fn from(v: &Value, before: Option<&Work>) -> Option<Work> {
        let (text, percent) = (v["text"].as_str().unwrap_or(""), v["percent"].as_i64().unwrap_or(-1));
        if text.is_empty() || percent >= 100 { return None }
        let cancel = v["cancel"].as_str().unwrap_or("").to_string();
        Some(Work { text: text.into(), percent, leaving: before.is_some_and(|b| b.leaving && b.cancel == cancel), cancel })
    }
    pub fn line(&self) -> String {
        let far = if self.percent < 0 { String::new() } else { format!(r#" <span class="far">{} %</span>"#, self.percent) };
        let button = if self.cancel.is_empty() { String::new() } else { format!(r#"<button id="work-cancel" data-do="work-cancel"{}>Cancel</button>"#, if self.leaving { " disabled" } else { "" }) };
        format!(r#"<p class="busy" id="work">{}{far}{button}</p>"#, esc(&self.text))
    }
}

#[cfg(target_arch = "wasm32")]
pub mod on_page {
    use super::Work;
    use crate::page::*;
    use serde_json::Value;
    use wasm_bindgen::JsValue;

    pub fn event(v: &Value) {
        with(|a| a.s.work = Work::from(v, a.s.work.as_ref()));
    }
    pub fn cancel() {
        let Some(cmd) = with(|a| a.s.work.as_mut().filter(|w| !w.leaving && !w.cancel.is_empty()).map(|w| { w.leaving = true; w.cancel.clone() })) else { return };
        if with(|a| a.kind == "mt") { tell("cancel", &[("cmd", JsValue::from_str(&cmd))]); } else { address(); }
        render();
    }
    /// Without threads: a new address for the engine to look for, and the old one is gone. The engine hears of the new one before its next command.
    pub fn address() {
        if with(|a| a.kind == "mt") { return }
        let Ok(url) = web_sys::Blob::new().and_then(|b| web_sys::Url::create_object_url_with_blob(&b)) else { return };
        if let Some(old) = with(|a| a.stays.replace(url.clone())) { let _ = web_sys::Url::revoke_object_url(&old); }
        tell("stays", &[("url", JsValue::from_str(&url))]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_engine_says_what_it_does_and_when_it_is_done() {
        let w = Work::from(&json!({"text": "Reading a <drawing>", "percent": 12, "cancel": "svg.cancel"}), None).unwrap();
        assert!(w.line().contains("Reading a &lt;drawing&gt; <span class=\"far\">12 %</span><button") && !w.line().contains("disabled"));
        let left = Work { leaving: true, ..w.clone() };
        assert!(Work::from(&json!({"text": "Reading", "percent": 13, "cancel": "svg.cancel"}), Some(&left)).unwrap().line().contains("disabled>Cancel"), "it is still being left");
        assert!(!Work::from(&json!({"text": "Another", "percent": 1, "cancel": "texdisp.cancel"}), Some(&left)).unwrap().leaving, "this is something else");
        assert_eq!(Work::from(&json!({"text": "", "percent": 100, "cancel": "svg.cancel"}), Some(&w)), None);
        assert_eq!(Work::from(&json!({"text": "Reading", "percent": 100}), Some(&w)), None);
        let quiet = Work::from(&json!({"text": "Reading"}), None).unwrap().line();
        assert!(!quiet.contains("button") && !quiet.contains('%'), "without a command it cannot be left, and nobody knows how far it is");
    }
}
