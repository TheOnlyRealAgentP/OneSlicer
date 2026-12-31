//! Reports of printers: several lines of JSON, each put into what is known before, as on a real connection.
#![no_main]
use libfuzzer_sys::fuzz_target;
use printers::family::{bambu, creality, moonraker};
use printers::json;
use serde_json::json;

fuzz_target!(|data: &[u8]| {
    let Some((pick, data)) = data.split_first() else { return };
    let mut raw = json!({});
    for line in data.split(|b| *b == b'\n').take(20) {
        let Ok(value) = json::parse(line) else { continue };
        let status = match pick % 3 {
            0 => {
                json::merge(&mut raw, value);
                creality::status(&raw)
            }
            1 => {
                bambu::absorb(&mut raw, &value);
                bambu::status(&raw, &bambu::Model::find("N2S").unwrap(), false)
            }
            _ => {
                json::merge(&mut raw, value);
                moonraker::look(&raw)
            }
        };
        let _ = status.json().to_string();
    }
});
