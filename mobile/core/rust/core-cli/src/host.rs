//! What the core tells: events wait here for the main thread; questions are answered by the script's rules at once.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

use core_api::Host;
use serde_json::{Map, Value, json};

#[derive(Debug, Clone)]
pub struct Event {
    pub kind: String,
    pub data: Value,
}

/// An `answer` step: how to answer the questions that contain `needle`.
#[derive(Debug, Clone)]
pub struct Rule {
    pub needle: String,
    /// the button to press, by its label or number
    pub button: Option<Value>,
    pub reply: Map<String, Value>,
    /// how often it still counts
    pub times: Option<u64>,
}

/// Something the core said or asked in a dialog.
#[derive(Debug, Clone)]
pub struct Talk {
    pub request: Value,
    pub reply: Value,
    pub kind: TalkKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TalkKind {
    /// only an OK button, nothing wrong
    Note,
    /// a message box with an error
    Error,
    /// answered by a rule
    Answered,
    /// nobody knew the answer: closed, like a dialog that is dismissed
    Open,
}

#[derive(Default)]
struct State {
    events: VecDeque<Event>,
    rules: Vec<Rule>,
    talks: Vec<Talk>,
    /// the command behind the Cancel button that is shown now
    offered: Option<String>,
}

#[derive(Default)]
pub struct Shared {
    state: Mutex<State>,
    wake: Condvar,
    pub verbose: bool,
}

impl Shared {
    pub fn new(verbose: bool) -> Shared {
        Shared { verbose, ..Shared::default() }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn push(&self, kind: &str, data: Value) {
        let mut s = self.lock();
        if kind == "progress" {
            s.offered = data["cancel"].as_str().filter(|_| data["percent"].as_f64().is_none_or(|p| p < 100.)).map(str::to_owned);
        }
        s.events.push_back(Event { kind: kind.to_owned(), data });
        drop(s);
        self.wake.notify_all();
    }

    /// The events that came, oldest first; waits up to `limit` for the first one.
    pub fn take_events(&self, limit: Duration) -> Vec<Event> {
        let s = self.lock();
        let (mut s, _) = self.wake.wait_timeout_while(s, limit, |s| s.events.is_empty()).unwrap_or_else(|e| e.into_inner());
        s.events.drain(..).collect()
    }

    pub fn offered(&self) -> Option<String> {
        self.lock().offered.clone()
    }

    /// The texts of the dialogs since the last step.
    pub fn peek_messages(&self) -> Vec<String> {
        self.lock().talks.iter().map(|t| t.request["message"].as_str().or(t.request["kind"].as_str()).unwrap_or_default().to_owned()).collect()
    }

    pub fn take_talks(&self) -> Vec<Talk> {
        std::mem::take(&mut self.lock().talks)
    }

    pub fn add_rule(&self, rule: Rule) {
        self.lock().rules.insert(0, rule); // the newest counts first
    }

    pub fn clear_rules(&self) {
        self.lock().rules.clear();
    }
}

/// How a question is answered: by the first rule that fits; a message with one button gets that button.
fn reply_to(request: &Value, rules: &mut Vec<Rule>) -> (Value, TalkKind) {
    let words = request.to_string();
    let buttons = request["buttons"].as_array().map(Vec::as_slice).unwrap_or_default();
    if let Some(i) = rules.iter().position(|r| contains_text(request, &r.needle) || words.contains(&r.needle)) {
        let rule = &mut rules[i];
        let mut reply = rule.reply.clone();
        if let Some(b) = &rule.button {
            let same = |x: &&Value| x["id"] == *b || (b.is_string() && x["label"].as_str().map(plain) == b.as_str().map(plain));
            match buttons.iter().find(same) {
                Some(x) => _ = reply.insert("id".into(), x["id"].clone()),
                None => return (json!({}), TalkKind::Open),
            }
        }
        if let Some(n) = &mut rule.times {
            *n -= 1;
            if *n == 0 {
                rules.remove(i);
            }
        }
        return (Value::Object(reply), TalkKind::Answered);
    }
    match (request["kind"].as_str(), buttons) {
        (Some("message"), [only]) => {
            (json!({"id": only["id"]}), if request["icon"] == "error" { TalkKind::Error } else { TalkKind::Note })
        }
        _ => (json!({}), TalkKind::Open),
    }
}

/// a button's label without the mark for its key
fn plain(s: &str) -> String {
    s.replace('&', "").trim().to_lowercase()
}

fn contains_text(v: &Value, needle: &str) -> bool {
    match v {
        Value::String(s) => s.contains(needle),
        Value::Array(a) => a.iter().any(|x| contains_text(x, needle)),
        Value::Object(o) => o.values().any(|x| contains_text(x, needle)),
        _ => false,
    }
}

pub struct CliHost(pub Arc<Shared>);

impl Host for CliHost {
    fn event(&self, kind: &str, data: &str) {
        let data = serde_json::from_str(data).unwrap_or(Value::Null);
        if self.0.verbose && kind != "call_after" {
            eprintln!("  event {kind} {}", short(&data, 300));
        }
        self.0.push(kind, data);
    }

    fn ask(&self, request: &str) -> Option<String> {
        let request: Value = serde_json::from_str(request).unwrap_or(Value::Null);
        let mut s = self.0.lock();
        let (reply, kind) = reply_to(&request, &mut s.rules);
        if self.0.verbose {
            eprintln!("  asked {} -> {reply} ({kind:?})", short(&request, 600));
        }
        let answer = reply.to_string();
        s.talks.push(Talk { request, reply, kind });
        Some(answer)
    }

    fn log(&self, level: i32, tag: &str, text: &str) {
        if self.0.verbose || level >= 6 {
            eprintln!("  [{tag}] {text}");
        }
    }
}

/// JSON cut to a length fit for the screen.
pub fn short(v: &Value, most: usize) -> String {
    let s = v.to_string();
    match s.char_indices().nth(most) {
        Some((i, _)) => format!("{} … ({} bytes)", &s[..i], s.len()),
        None => s,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(icon: &str, labels: &[&str]) -> Value {
        let buttons: Vec<_> = labels.iter().enumerate().map(|(i, l)| json!({"id": 5100 + i, "label": l})).collect();
        json!({"kind": "message", "message": "The object is too small.", "icon": icon, "buttons": buttons})
    }

    #[test]
    fn without_rules() {
        assert_eq!(reply_to(&message("info", &["OK"]), &mut vec![]), (json!({"id": 5100}), TalkKind::Note));
        assert_eq!(reply_to(&message("error", &["OK"]), &mut vec![]).1, TalkKind::Error);
        assert_eq!(reply_to(&message("question", &["Yes", "No"]), &mut vec![]), (json!({}), TalkKind::Open));
        assert_eq!(reply_to(&json!({"kind": "unsaved_changes"}), &mut vec![]).1, TalkKind::Open);
    }

    #[test]
    fn with_rules() {
        let rule = |button: Option<Value>, times| Rule { needle: "too small".into(), button, reply: Map::new(), times };
        let mut rules = vec![rule(Some(json!("no")), Some(1))];
        assert_eq!(reply_to(&message("question", &["&Yes", "&No"]), &mut rules), (json!({"id": 5101}), TalkKind::Answered));
        assert!(rules.is_empty());
        let mut rules = vec![rule(Some(json!("Maybe")), None)];
        assert_eq!(reply_to(&message("question", &["Yes", "No"]), &mut rules).1, TalkKind::Open);
        let mut rules = vec![Rule { needle: "unsaved_changes".into(), button: None, reply: json!({"action": "discard"}).as_object().unwrap().clone(), times: None }];
        assert_eq!(reply_to(&json!({"kind": "unsaved_changes"}), &mut rules), (json!({"action": "discard"}), TalkKind::Answered));
        assert_eq!(rules.len(), 1);
    }
}
