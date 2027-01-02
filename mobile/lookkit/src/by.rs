//! "Ready by": which of the tried qualities is done at the time somebody named, the finest of them; and when none is, which comes closest.
//!
//! Question: {"now", "by": minutes of the day, "h12", "rows": [{"id", "name", "state", "percent", "minutes"}]} with the finest first.
//! Answer: {"say", "note", "take": id or "", "name", "busy": still trying, "rows": [{"name", "at": "17:20", "fits", "state"}]}.
use serde_json::{Value, json};

const DAY: f64 = 1440.;
/// "17:20" or "5:20 pm", with "tomorrow" and so on when it is another day
pub fn at(minutes: f64, h12: bool) -> String {
    let m = if minutes.is_finite() { minutes.clamp(0., DAY * 60.).round() as u64 } else { 0 };
    let (day, h, min) = (m / 1440, m % 1440 / 60, m % 60);
    let t = if h12 { format!("{}:{min:02} {}", if h % 12 == 0 { 12 } else { h % 12 }, if h < 12 { "am" } else { "pm" }) } else { format!("{h}:{min:02}") };
    match day { 0 => t, 1 => format!("{t} tomorrow"), n => format!("{t} in {n} days") }
}

pub fn ask(q: &Value) -> Value {
    let (now, by, h12) = (q["now"].as_f64().unwrap_or(0.), q["by"].as_f64().unwrap_or(0.), q["h12"] == true);
    let by = if by <= now { by + DAY } else { by };   // that time is over today
    let rows: Vec<&Value> = q["rows"].as_array().into_iter().flatten().collect();
    let done = |r: &Value| r["minutes"].as_f64().filter(|m| r["state"] == "done" && *m > 0.).map(|m| now + m);
    let busy = rows.iter().any(|r| ["waiting", "slicing"].contains(&r["state"].as_str().unwrap_or("")));
    let table: Vec<Value> = rows.iter().map(|r| json!({"name": r["name"], "state": r["state"], "percent": r["percent"], "at": done(r).map_or(String::new(), |t| at(t, h12)), "fits": done(r).is_some_and(|t| t <= by)})).collect();
    let name = |r: &Value| r["name"].as_str().unwrap_or("").to_string();
    // the finest that fits can be told as soon as it is known: everything finer was tried before it
    let first = rows.iter().take_while(|r| done(r).is_some() || r["state"] == "error").find(|r| done(r).is_some_and(|t| t <= by));
    let (say, take) = if let Some(r) = first {
        (format!("{} is the finest that is done by {}: at {}.", name(r), at(by, h12), at(done(r).unwrap_or(0.), h12)), Some(*r))
    } else if busy || rows.is_empty() { (String::new(), None) } else {
        match rows.iter().filter_map(|r| Some((done(r)?, r))).min_by(|a, b| a.0.total_cmp(&b.0)) {
            Some((t, r)) => (format!("Nothing is done by {}. {} comes closest, at {}.", at(by, h12), name(r), at(t, h12)), Some(*r)),
            None => ("It could not be sliced.".into(), None),
        }
    };
    json!({"say": say, "note": if take.is_some() { "If you start now." } else { "" }, "take": take.map_or("", |r| r["id"].as_str().unwrap_or("")), "name": take.map_or(String::new(), name), "busy": busy && first.is_none(), "rows": table})
}

#[cfg(test)]
mod tests {
    use super::*;
    fn q(now: f64, by: f64, l: &[(&str, &str, f64)]) -> Value { json!({"now": now, "by": by, "rows": l.iter().map(|(n, s, m)| json!({"id": format!("quality:{n}"), "name": n, "state": s, "minutes": m})).collect::<Vec<_>>()}) }

    #[test]
    fn the_finest_that_fits() {
        let l = [("Fine", "done", 400.), ("Standard", "done", 200.), ("Fast", "done", 120.)];
        let a = ask(&q(840., 1080., &l)); assert_eq!((a["say"].as_str(), a["take"].as_str()), (Some("Standard is the finest that is done by 18:00: at 17:20."), Some("quality:Standard")));
        // nothing fits: what comes closest
        let a = ask(&q(840., 900., &l)); assert_eq!((a["say"].as_str(), a["take"].as_str()), (Some("Nothing is done by 15:00. Fast comes closest, at 16:00."), Some("quality:Fast")));
        // over today, so it is meant for tomorrow
        let a = ask(&q(1300., 420., &l)); assert_eq!(a["say"], "Fine is the finest that is done by 7:00 tomorrow: at 4:20 tomorrow.");
    }
    #[test]
    fn while_it_is_tried() {
        let a = ask(&q(0., 300., &[("Fine", "done", 400.), ("Standard", "slicing", 0.), ("Fast", "waiting", 0.)])); assert_eq!((a["busy"].as_bool(), a["say"].as_str()), (Some(true), Some("")));
        let a = ask(&q(0., 300., &[("Fine", "done", 200.), ("Standard", "waiting", 0.)])); assert_eq!((a["busy"].as_bool(), a["take"].as_str()), (Some(false), Some("quality:Fine")));
        // one that fails does not end it
        let a = ask(&q(0., 300., &[("Fine", "error", 0.), ("Standard", "done", 100.)])); assert_eq!(a["take"], "quality:Standard");
        let a = ask(&q(0., 300., &[("Fine", "error", 0.)])); assert_eq!((a["say"].as_str(), a["take"].as_str()), (Some("It could not be sliced."), Some("")));
        assert_eq!(ask(&json!({}))["say"], "");
    }
    #[test]
    fn the_clock() {
        assert_eq!([at(0., false), at(0., true), at(720., true), at(1040., true), at(1440. + 65., false), at(4000., false), at(f64::NAN, false)], ["0:00", "12:00 am", "12:00 pm", "5:20 pm", "1:05 tomorrow", "18:40 in 2 days", "0:00"]);
    }
}
