//! What lies on a printer: its files, the prints it remembers, and the films of them. **Only read.** Nothing here starts, deletes or renames anything.
//!
//! Creality's lists were seen on a real K2 Plus on 2027-01-01 (`reqGcodeFile`, `reqHistory`, `reqElapseVideoList`). Klipper's are those of Moonraker's
//! documentation (`server.files.list`, `server.history.list`); its films come from the plug-in moonraker-timelapse, which keeps them in `timelapse`.

use crate::json::{self, Look};
use serde_json::{Value, json};

/// Of each kind; a printer may have thousands, and nobody looks at them all.
const MOST: usize = 300;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Record {
    /// Without folders.
    pub name: String,
    /// As the printer calls it.
    pub path: String,
    /// Seconds since 1970: when it came, or began.
    pub when: Option<i64>,
    pub bytes: Option<u64>,
    /// How long it takes, took, or plays.
    pub seconds: Option<u64>,
    /// Of filament.
    pub millimeters: Option<f64>,
    pub grams: Option<f64>,
    /// A print: it was finished. `None`: no print, or it still runs, or nobody knows.
    pub finished: Option<bool>,
}

impl Record {
    /// Of which nothing else is known.
    pub fn named(path: &str) -> Self {
        Self { name: last(path), path: json::clean_to(path, 400), ..Self::default() }
    }

    fn json(&self) -> Value {
        let tenth = |v: Option<f64>| v.map(|v| (v * 10.0).round() / 10.0);
        json!({"name": self.name, "path": self.path, "when": self.when, "bytes": self.bytes, "seconds": self.seconds,
            "millimeters": tenth(self.millimeters), "grams": tenth(self.grams), "finished": self.finished})
    }
}

/// `None`: this printer doesn't keep such a list, or doesn't tell it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Records {
    pub files: Option<Vec<Record>>,
    pub prints: Option<Vec<Record>>,
    pub films: Option<Vec<Record>>,
}

impl Records {
    /// The newest first, and not more than anybody looks at; `more`: so many are left out.
    pub fn json(mut self) -> Value {
        let list = |list: &mut Option<Vec<Record>>| {
            let Some(list) = list else { return (Value::Null, 0) };
            list.sort_by_key(|one| std::cmp::Reverse(one.when));
            (list.iter().take(MOST).map(Record::json).collect(), list.len().saturating_sub(MOST))
        };
        let (files, prints, films) = (list(&mut self.files), list(&mut self.prints), list(&mut self.films));
        json!({"files": files.0, "prints": prints.0, "films": films.0, "more": {"files": files.1, "prints": prints.1, "films": films.1}})
    }
}

fn last(path: &str) -> String {
    json::clean(path.rsplit('/').next().unwrap_or(path))
}

/// A time that can be one: after 2001, in seconds.
fn time(value: Option<f64>) -> Option<i64> {
    value.filter(|t| (1e9..1e11).contains(t)).map(|t| t as i64)
}

fn whole(value: Option<f64>) -> Option<u64> {
    value.filter(|v| (0.0..1e15).contains(v)).map(|v| v as u64)
}

fn some(value: Option<f64>) -> Option<f64> {
    value.filter(|v| *v > 0.0 && *v < 1e9)
}

/// `retGcodeFileInfo2`, `historyList` or `elapseVideoList` out of an answer.
pub fn creality(key: &str, list: &Value) -> Vec<Record> {
    let one = |v: &Value| {
        let path = match key {
            "historyList" => v.raw("filename").or_else(|| v.raw("name")),
            "elapseVideoList" => v.raw("video").or_else(|| v.raw("name")),
            _ => v.raw("path"),
        }?;
        let name = if key == "elapseVideoList" { v.raw("name").unwrap_or(path) } else { path };
        // the weight of each filament, one after the other
        let grams: f64 = v.raw("filamentWeight").into_iter().flat_map(|w| w.split(',')).filter_map(|w| w.trim().parse::<f64>().ok()).sum();
        Some(Record {
            name: last(name),
            path: json::clean_to(path, 400),
            when: time(v.num("starttime").or_else(|| v.num("create_time"))),
            bytes: whole(v.num("file_size").or_else(|| v.num("size"))).filter(|b| *b > 0),
            seconds: whole(v.num("usagetime").or_else(|| v.num("duration")).or_else(|| v.num("timeCost"))).filter(|s| *s > 0),
            millimeters: some(v.num("usagematerial").or_else(|| v.num("consumables"))),
            grams: some(Some(grams)),
            finished: v.flag("printfinish"),
        })
    };
    list.as_array().into_iter().flatten().take(20_000).filter_map(one).filter(|r| !r.name.is_empty()).collect()
}

/// The result of `server.files.list`. `ends`: only files that end like this.
pub fn klipper_files(list: &Value, ends: &[&str]) -> Vec<Record> {
    let one = |v: &Value| {
        let path = v.raw("path").or_else(|| v.raw("filename"))?;
        let low = path.to_lowercase();
        (ends.iter().any(|end| low.ends_with(end)) && !low.starts_with('.')).then(|| Record {
            name: last(path),
            path: json::clean_to(path, 400),
            when: time(v.num("modified")),
            bytes: whole(v.num("size")),
            ..Record::default()
        })
    };
    list.as_array().into_iter().flatten().take(20_000).filter_map(one).collect()
}

/// The result of `server.history.list`.
pub fn klipper_prints(answer: &Value) -> Vec<Record> {
    let one = |v: &Value| {
        let path = v.raw("filename")?;
        Some(Record {
            name: last(path),
            path: json::clean_to(path, 400),
            when: time(v.num("start_time")),
            bytes: whole(v.num("metadata.size")),
            seconds: whole(v.num("print_duration")),
            millimeters: some(v.num("filament_used")),
            grams: None,
            finished: match v.raw("status") {
                Some("completed") => Some(true),
                Some("in_progress") | None => None,
                _ => Some(false),
            },
        })
    };
    answer.list("jobs").iter().take(20_000).filter_map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// The keys are those of a real K2 Plus, the values are made up.
    #[test]
    fn a_k2_tells_three_lists() {
        let files = json!([{"bed_temp_from_file": 50.0, "consumables": 9414, "create_time": 1_798_700_000, "filamentWeight": "28.08, 0.00, 1.20, 0.00", "file_size": 500_000,
            "material": "PLA;PLA", "name": "part.gcode", "path": "/mnt/UDISK/printer_data/gcodes/part.gcode", "timeCost": 5586, "type": 8}, {"name": "no path"}, 7]);
        let one = &creality("retGcodeFileInfo2", &files)[..];
        assert_eq!(one.len(), 1);
        assert_eq!((one[0].name.as_str(), one[0].bytes, one[0].seconds, one[0].millimeters, one[0].finished), ("part.gcode", Some(500_000), Some(5586), Some(9414.0), None));
        assert!((one[0].grams.unwrap() - 29.28).abs() < 1e-9);
        let prints = json!([{"ctime": 1_798_700_000, "dateTime": "2027-01-01 01:00:00", "filename": "/mnt/UDISK/printer_data/gcodes/part.gcode", "id": 3, "printfinish": 1, "size": 5,
            "starttime": 1_798_700_100, "startway": 5, "usagematerial": 9429.468_969_992_093, "usagetime": 5771}, {"filename": "b.gcode", "printfinish": 0, "starttime": 1_798_700_200, "usagetime": 0}]);
        let all = creality("historyList", &prints);
        assert_eq!(all.iter().map(|p| (p.name.as_str(), p.finished, p.seconds)).collect::<Vec<_>>(), [("part.gcode", Some(true), Some(5771)), ("b.gcode", Some(false), None)]);
        let films = json!([{"cover": "/mnt/UDISK/creality/userdata/delay_image/cover/1.jpg", "duration": 11, "name": "/mnt/UDISK/printer_data/gcodes/part.gcode", "printtime": 5771, "size": 14_260_868,
            "starttime": 1_798_700_100, "video": "/mnt/UDISK/creality/userdata/delay_image/video/1.mp4"}]);
        let film = creality("elapseVideoList", &films).remove(0);
        assert_eq!((film.name.as_str(), film.path.ends_with("video/1.mp4"), film.seconds, film.bytes), ("part.gcode", true, Some(11), Some(14_260_868)));
        // the newest first
        let out = Records { prints: Some(all), ..Records::default() }.json();
        assert_eq!((&out["prints"][0]["name"], &out["prints"][1]["millimeters"], &out["films"]), (&json!("b.gcode"), &json!(9429.5), &Value::Null));
    }

    #[test]
    fn moonraker_tells_them() {
        let files = json!([{"path": "sub/a b.gcode", "modified": 1_798_700_000.5, "size": 123, "permissions": "rw"}, {"path": "notes.txt", "modified": 1.0, "size": 1}, {"path": ".hidden.gcode"}]);
        assert_eq!(klipper_files(&files, &[".gcode"]), [Record { name: "a b.gcode".into(), path: "sub/a b.gcode".into(), when: Some(1_798_700_000), bytes: Some(123), ..Record::default() }]);
        let jobs = json!({"count": 3, "jobs": [
            {"filename": "a.gcode", "status": "completed", "start_time": 1_798_700_000.1, "print_duration": 3600.7, "filament_used": 1234.5, "metadata": {"size": 9}},
            {"filename": "b.gcode", "status": "klippy_shutdown", "start_time": 1_798_700_001.0, "print_duration": 1.0}, {"filename": "c.gcode", "status": "in_progress"}]});
        assert_eq!(klipper_prints(&jobs).iter().map(|p| (p.finished, p.seconds)).collect::<Vec<_>>(), [(Some(true), Some(3600)), (Some(false), Some(1)), (None, None)]);
    }

    #[test]
    fn not_more_than_anybody_looks_at() {
        let many = (0..1000).map(|i| Record { name: format!("{i}"), when: Some(i), ..Record::default() }).collect();
        let out = Records { files: Some(many), ..Records::default() }.json();
        assert_eq!((out["files"].as_array().unwrap().len(), &out["files"][0]["name"], &out["more"]["files"]), (MOST, &json!("999"), &json!(1000 - MOST)));
    }

    proptest! {
        #[test]
        fn any_list_is_handled(key in proptest::sample::select(vec!["retGcodeFileInfo2", "historyList", "elapseVideoList"]), number: f64, text in ".{0,30}") {
            let v = json!([{"path": text, "filename": text, "video": number, "name": text, "starttime": number, "size": number, "usagetime": text, "filamentWeight": text, "printfinish": number}, number, text]);
            let files = creality(key, &v);
            let _ = Records { files: Some(files), prints: Some(klipper_prints(&json!({"jobs": v}))), films: Some(klipper_files(&v, &[""])) }.json();
        }
    }
}
