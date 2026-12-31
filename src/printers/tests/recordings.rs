//! Frames of a real K1C (firmware 1.3.5.22), shortened to what matters, from the public tests of `ha_creality_ws`
//! (AGPL-3.0, github.com/3dg1luk43/ha_creality_ws): the states a real print goes through.

use printers::family::creality::status;
use printers::json;
use serde_json::{Value, json};

fn story(frames: &[Value]) -> Vec<&'static str> {
    let mut raw = json!({});
    let mut out = Vec::new();
    for frame in frames {
        json::merge(&mut raw, frame.clone());
        let state = status(&raw).state.name();
        if out.last() != Some(&state) {
            out.push(state);
        }
    }
    out
}

const FILE: &str = "/usr/data/printer_data/gcodes/fitting_guide_ABS_34m3s.gcode";

#[test]
fn start_end_stop_and_runout() {
    let start = [
        json!({"state": 4, "deviceState": 0, "withSelfTest": 100, "TotalLayer": 0, "layer": 0, "materialStatus": 1, "printProgress": 0, "printFileName": FILE, "nozzleTemp": "112.830000"}),
        json!({"state": 9}),
        json!({"deviceState": 1, "withSelfTest": 0}),
        json!({"state": 1}),
        json!({"withSelfTest": 1}),
        json!({"withSelfTest": 100, "TotalLayer": 33, "layer": 1, "printLeftTime": 1900}),
    ];
    assert_eq!(story(&start), ["stopped", "preparing", "printing"]);
    let end = [
        json!({"state": 1, "deviceState": 1, "withSelfTest": 100, "TotalLayer": 33, "layer": 31, "printProgress": 99, "printLeftTime": 103, "printFileName": FILE, "materialStatus": 1}),
        json!({"printProgress": 100, "printLeftTime": 82}),
        json!({"TotalLayer": 0, "layer": 0, "printProgress": 99}),
        json!({"state": 2, "deviceState": 0, "printProgress": 100, "printLeftTime": 0}),
        json!({"state": 0}),
    ];
    assert_eq!(story(&end), ["printing", "finished"]);
    let runout = [
        json!({"state": 1, "deviceState": 1, "withSelfTest": 100, "TotalLayer": 35, "layer": 3, "printProgress": 9, "printFileName": FILE, "materialStatus": 0}),
        json!({"state": 5}),
        json!({"materialStatus": 1, "materialDetector1": 1}),
        json!({"state": 7}),
        json!({"state": 4, "deviceState": 0, "TotalLayer": 0}),
    ];
    assert_eq!(story(&runout), ["printing", "paused", "stopping", "stopped"]);
    let mut raw = runout[0].clone();
    runout[1..3].iter().for_each(|f| json::merge(&mut raw, f.clone()));
    assert_eq!(status(&raw).problems[0].code, "filament");
}
