//! Lessons are data: what to say, what to point at, and what has to be true before it goes on. The program that is taught
//! describes itself as JSON; a lesson waits for a state ("there is a hole in the part"), never for a certain button. So
//! every way that leads there is right, and detours do no harm.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lesson {
    pub id: String,
    pub title: String,
    pub about: String,
    pub minutes: u32,
    /// commands of the program that set the stage
    #[serde(default)]
    pub start: Vec<Value>,
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub title: String,
    pub text: String,
    /// the control or place to point at
    #[serde(default)]
    pub target: Option<String>,
    /// without it the step waits for "Next"
    #[serde(default)]
    pub until: Option<Test>,
    /// how the automatic test does this step; also shows that it can be done
    #[serde(default)]
    pub show: Vec<Value>,
}

/// A place in the state: names and list positions with dots, `values.0.value`. `[key=diameter]` finds the first entry of a
/// list whose `key` is `diameter`: `values.[key=diameter].value`. Texts that are numbers count as numbers.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Test {
    All(Vec<Test>),
    Any(Vec<Test>),
    Not(Box<Test>),
    Is(String, Value),
    AtLeast(String, f64),
    AtMost(String, f64),
    /// a number within the given distance of another
    Near(String, f64, f64),
    /// different from what it was when the step began
    Changed(String),
    /// larger than it was when the step began
    Grown(String),
}

pub fn look<'a>(state: &'a Value, path: &str) -> &'a Value {
    path.split('.').fold(state, |v, part| match part.strip_prefix('[').and_then(|p| p.strip_suffix(']')) {
        Some(find) => {
            let (key, want) = find.split_once('=').unwrap_or((find, ""));
            v.as_array().and_then(|a| a.iter().find(|e| e[key].as_str() == Some(want))).unwrap_or(&Value::Null)
        }
        None => match part.parse::<usize>() {
            Ok(i) => &v[i],
            Err(_) => &v[part],
        },
    })
}
fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str()?.parse().ok()).or_else(|| Some(v.as_array()?.len() as f64))
}

impl Test {
    pub fn holds(&self, now: &Value, before: &Value) -> bool {
        let n = |p: &str| number(look(now, p));
        match self {
            Test::All(t) => t.iter().all(|t| t.holds(now, before)),
            Test::Any(t) => t.iter().any(|t| t.holds(now, before)),
            Test::Not(t) => !t.holds(now, before),
            Test::Is(p, v) => look(now, p) == v,
            Test::AtLeast(p, v) => n(p).is_some_and(|n| n >= *v),
            Test::AtMost(p, v) => n(p).is_some_and(|n| n <= *v),
            Test::Near(p, v, by) => n(p).is_some_and(|n| (n - v).abs() <= *by),
            Test::Changed(p) => look(now, p) != look(before, p),
            Test::Grown(p) => n(p).zip(number(look(before, p))).is_some_and(|(n, b)| n > b),
        }
    }
}

/// A lesson that is running. It can be left and continued: `at` is all there is to remember.
#[derive(Clone, Debug)]
pub struct Player {
    pub lesson: Lesson,
    at: usize,
    before: Value,
}

impl Player {
    pub fn new(lesson: Lesson, at: usize, state: &Value) -> Self {
        let at = at.min(lesson.steps.len());
        Player { lesson, at, before: state.clone() }
    }
    pub fn at(&self) -> usize {
        self.at
    }
    pub fn step(&self) -> Option<&Step> {
        self.lesson.steps.get(self.at)
    }
    pub fn is_done(&self) -> bool {
        self.at >= self.lesson.steps.len()
    }
    /// The program changed. True when the lesson went on; then the new step begins with this state.
    pub fn see(&mut self, state: &Value) -> bool {
        let done = self.step().is_some_and(|s| s.until.as_ref().is_some_and(|t| t.holds(state, &self.before)));
        if done {
            self.next(state);
        }
        done
    }
    /// "Next" or "Skip"
    pub fn next(&mut self, state: &Value) {
        self.at = (self.at + 1).min(self.lesson.steps.len());
        self.before = state.clone();
    }
}

/// Reads lessons and says what is wrong with them: also the texts have rules.
pub fn read(json: &str) -> Result<Vec<Lesson>, String> {
    let list: Vec<Lesson> = serde_json::from_str(json).map_err(|e| e.to_string())?;
    for l in &list {
        let texts = [&l.title, &l.about].into_iter().chain(l.steps.iter().flat_map(|s| [&s.title, &s.text]));
        for t in texts {
            let odd = |c: char| c == '!' || (c as u32) > 0x2fff || matches!(c, '\u{2600}'..='\u{27bf}');
            if t.is_empty() || t.contains(odd) {
                return Err(format!("{}: empty, an exclamation mark or a picture in {t:?}", l.id));
            }
        }
        if l.steps.is_empty() || l.steps.len() > 12 {
            return Err(format!("{}: a lesson has 1 to 12 steps", l.id));
        }
        if let Some(s) = l.steps.iter().find(|s| s.title.chars().count() > 40 || s.text.chars().count() > 170) {
            return Err(format!("{}: too long: {:?}", l.id, s.title));
        }
    }
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_state_is_looked_up_by_path() {
        let s = json!({ "values": [{ "key": "height", "value": "10" }, { "key": "diameter", "value": "4.5" }], "parts": 1 });
        assert_eq!(look(&s, "values.[key=diameter].value"), "4.5");
        assert_eq!(look(&s, "values.0.value"), "10");
        assert_eq!(look(&s, "values.9.nothing.[a=b]"), &Value::Null);
        let t = |j: Value| serde_json::from_value::<Test>(j).unwrap().holds(&s, &json!({ "parts": 0 }));
        assert!(t(json!({ "near": ["values.[key=diameter].value", 4.4, 0.2] })));
        assert!(t(json!({ "all": [{ "at_least": ["values", 2] }, { "is": ["parts", 1] }, { "grown": "parts" }] })));
        assert!(!t(json!({ "any": [{ "at_most": ["parts", 0] }, { "not": { "changed": "parts" } }, { "at_least": ["nowhere", 0] }] })));
    }

    #[test]
    fn a_lesson_waits_and_forgives() {
        let l = json!([{ "id": "a", "title": "A", "about": "B", "minutes": 1, "steps": [
            { "title": "One", "text": "Make a part.", "until": { "at_least": ["parts", 1] } },
            { "title": "Two", "text": "Make another.", "until": { "grown": "parts" } },
            { "title": "Read", "text": "That is all." }] }]);
        let mut p = Player::new(read(&l.to_string()).unwrap().remove(0), 0, &json!({ "parts": 0 }));
        assert!(!p.see(&json!({ "parts": 0, "other": 5 })), "something else happened");
        assert!(p.see(&json!({ "parts": 1 })));
        assert!(!p.see(&json!({ "parts": 1 })) && !p.see(&json!({ "parts": 0 })), "a step back is no harm");
        assert!(p.see(&json!({ "parts": 2 })));
        assert!(!p.see(&json!({ "parts": 9 })), "waits for Next");
        p.next(&json!({}));
        assert!(p.is_done() && p.step().is_none() && !p.see(&json!({})));
        p.next(&json!({}));
        assert_eq!(p.at(), 3);
    }

    #[test]
    fn texts_have_rules() {
        let with = |text: &str| read(&json!([{ "id": "a", "title": "A", "about": "B", "minutes": 1, "steps": [{ "title": "T", "text": text }] }]).to_string());
        assert!(with("Drag the top face up to 20 mm. Ø 4 × 2 → 8°").is_ok());
        for bad in ["Great job!", "", "Nice 😀", "Done ✅", &"long ".repeat(40)] {
            assert!(with(bad).is_err(), "{bad}");
        }
        assert!(read("[{]").is_err());
    }
}
