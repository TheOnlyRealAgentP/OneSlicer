//! What Easy means: three qualities out of the presets a printer has, three strengths, and which of them is on now.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Debug, Deserialize)]
pub struct Preset {
    pub name: String,
    pub layer: f64,
    #[serde(default)]
    pub system: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Quality {
    pub id: String,
    pub name: &'static str,
    pub layer: f64,
    pub preset: String,
}

/// Fine, Standard and Fast: the presets nearest to 0.3, 0.5 and 0.7 of the nozzle. Fewer when the printer has fewer; the
/// maker's presets go before one's own, and among equals the one without an extra word in its name.
pub fn qualities(presets: &[Preset], nozzle: f64) -> Vec<Quality> {
    let nozzle = if nozzle.is_finite() && nozzle > 0. { nozzle } else { 0.4 };
    let mut left: Vec<&Preset> = presets.iter().filter(|p| p.layer.is_finite() && p.layer > 0.).collect();
    if left.iter().any(|p| p.system) {
        left.retain(|p| p.system);
    }
    let mut out: Vec<Quality> = vec![];
    // Standard chooses first: it is the one most people want
    for (id, name, part) in [("standard", "Standard", 0.5), ("fine", "Fine", 0.3), ("fast", "Fast", 0.7)] {
        let std = out.iter().find(|q| q.id == "standard").map(|q| q.layer);
        let fits = |p: &&&Preset| match (id, std) {
            ("fine", Some(s)) => p.layer < s - 1e-6,
            ("fast", Some(s)) => p.layer > s + 1e-6,
            _ => true,
        };
        let far = |p: &Preset| ((p.layer - part * nozzle).abs() * 1e4).round() as i64;
        if let Some(p) = left.iter().filter(fits).min_by_key(|p| (far(p), p.name.len(), p.name.clone())) {
            out.push(Quality { id: id.into(), name, layer: p.layer, preset: p.name.clone() });
        }
    }
    out.sort_by(|a, b| a.layer.total_cmp(&b.layer));
    out
}

/// The strengths as (id, name, walls, infill); Standard is what the preset says.
pub fn strengths(walls: i64, infill: i64) -> [(&'static str, &'static str, i64, i64); 3] {
    [("light", "Light", walls.clamp(1, 2), infill.min(10)), ("standard", "Standard", walls, infill), ("strong", "Strong", (walls + 2).max(4), (infill * 2).clamp(30, 60).max(infill))]
}

/// One question, one answer, both JSON. A question that makes no sense gets {"error": ...}.
pub fn ask(what: &str, q: &Value) -> Value {
    match what {
        "qualities" => {
            let Ok(presets) = serde_json::from_value::<Vec<Preset>>(q["presets"].clone()) else { return json!({"error": "no presets"}) };
            json!(qualities(&presets, q["nozzle"].as_f64().unwrap_or(0.4)))
        }
        "strengths" => {
            let n = |k: &str| q[k].as_i64().unwrap_or(0);
            let list = strengths(n("walls"), n("infill"));
            let now = list.iter().find(|s| s.2 == n("walls_now") && s.3 == n("infill_now")).map(|s| s.0);
            json!({"list": list.map(|(id, name, walls, infill)| json!({"id": id, "name": name, "walls": walls, "infill": infill})), "now": now})
        }
        "cost" => crate::cost::ask(q),
        "compare" => crate::compare::ask(q),
        "find" => crate::find::ask(q),
        "units" => crate::units::ask(q),
        "order" => crate::order::ask(q),
        "purge" => crate::purge::ask(q),
        "doctor" => crate::doctor::ask(q),
        "presets" => crate::preset_files::ask(q),
        _ => json!({"error": format!("unknown question {what}")}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(name: &str, layer: f64, system: bool) -> Preset {
        Preset { name: name.into(), layer, system }
    }
    fn names(q: &[Quality]) -> Vec<(&str, &str)> {
        q.iter().map(|q| (q.id.as_str(), q.preset.as_str())).collect()
    }

    #[test]
    fn a_printer_with_the_usual_presets() {
        let l = [p("0.08", 0.08, true), p("0.12", 0.12, true), p("0.16", 0.16, true), p("0.20", 0.20, true), p("0.20 Strong", 0.20, true), p("0.24", 0.24, true), p("0.28", 0.28, true), p("mine", 0.2, false)];
        assert_eq!(names(&qualities(&l, 0.4)), [("fine", "0.12"), ("standard", "0.20"), ("fast", "0.28")]);
        // a 0.6 nozzle wants thicker layers
        assert_eq!(names(&qualities(&l, 0.6)), [("fine", "0.16"), ("standard", "0.28")]);
    }

    #[test]
    fn few_presets_give_few_choices() {
        assert_eq!(names(&qualities(&[p("one", 0.2, true)], 0.4)), [("standard", "one")]);
        assert_eq!(names(&qualities(&[p("a", 0.2, false), p("b", 0.3, false)], 0.4)), [("standard", "a"), ("fast", "b")]);
        assert!(qualities(&[], 0.4).is_empty());
        assert!(qualities(&[p("bad", f64::NAN, true), p("zero", 0., true)], 0.4).is_empty());
        assert_eq!(qualities(&[p("one", 0.2, true)], f64::NAN).len(), 1);
    }

    #[test]
    fn strong_is_never_weaker_than_the_preset() {
        for w in 0..12 {
            for i in (0..=100).step_by(5) {
                let [l, s, t] = strengths(w, i);
                assert!(l.2 <= s.2.max(1) && l.3 <= s.3 && t.2 >= s.2 && t.3 >= s.3, "{w} {i}: {l:?} {s:?} {t:?}");
            }
        }
        assert_eq!(strengths(2, 15)[2], ("strong", "Strong", 4, 30));
        assert_eq!(ask("strengths", &json!({"walls": 2, "infill": 15, "walls_now": 4, "infill_now": 30}))["now"], "strong");
        assert_eq!(ask("strengths", &json!({"walls": 2, "infill": 15, "walls_now": 3, "infill_now": 30}))["now"], Value::Null);
    }

    #[test]
    fn nonsense_gets_an_answer_too() {
        assert!(ask("qualities", &json!({"presets": 7}))["error"].is_string());
        assert!(ask("cheese", &json!({}))["error"].is_string());
    }
}
