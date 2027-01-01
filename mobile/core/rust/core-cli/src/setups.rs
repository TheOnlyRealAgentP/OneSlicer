//! What the setup makes of every printer: one line for each, with a sum of all that the presets then say. Two engines set all printers up in the same
//! way when their files are the same. For the web page `web/test/all_printers.mjs` does this.
use crate::run::Failure;
use core_api::Engine;
use serde_json::{Value, json};
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    io::Write,
};

/// A printer that is chosen in between, so that each one comes after the same.
const BETWEEN: (&str, &str) = ("Geeetech", "Geeetech A10 M");

fn set_up(engine: &Engine, model: &str) -> Result<(), Failure> {
    engine.call("guide.open", &json!({"page": "printers"}))?;
    for m in [json!({"command": "save_userguide_models", "data": [{"model": model}]}), json!({"command": "user_guide_finish"})] {
        engine.call("guide.message", &json!({"message": m.to_string()}))?;
    }
    Ok(())
}

/// All that can be asked about the presets: what is chosen, the lists with what is not switched on, and every value.
fn all(engine: &Engine) -> Result<String, Failure> {
    let mut out = engine.call("presets.state", &json!({}))?.to_string();
    for kind in ["printer", "filament", "print"] {
        for hidden in [false, true] {
            out += &engine.call("presets.list", &json!({"type": kind, "hidden": hidden}))?.to_string();
        }
        out += &engine.call("config.get", &json!({"type": kind}))?["values"].to_string();
    }
    Ok(out)
}

/// `part`: "0/4" is the first quarter of the makers. Gives how many there were.
pub fn run(engine: &Engine, part: &str, maker: Option<&str>, out: &mut dyn Write) -> Result<Value, Failure> {
    let (n, of) = part.split_once('/').and_then(|(n, of)| Some((n.parse::<usize>().ok()?, of.parse::<usize>().ok()?))).filter(|(n, of)| n < of).ok_or("\"part\" is like \"0/4\"")?;
    let models = engine.call("printer.models", &json!({}))?;
    let models = models.as_array().ok_or("no list of printers came")?;
    let mut makers: Vec<&str> = models.iter().filter_map(|m| m[0].as_str()).collect();
    makers.dedup();
    let mine: Vec<&str> = makers.iter().enumerate().filter(|(i, m)| maker.map_or(i % of == n, |x| x == **m)).map(|(_, m)| *m).collect();
    let (mut printers, mut setups) = (0, 0);
    for m in models.iter().filter(|m| m[0].as_str().is_some_and(|m| mine.contains(&m))) {
        let (Some(maker), Some(model)) = (m[0].as_str(), m[1].as_str()) else { continue };
        if (maker, model) == BETWEEN { continue }
        set_up(engine, BETWEEN.1)?;
        set_up(engine, model)?;
        printers += 1;
        let state = engine.call("presets.state", &json!({}))?;
        for v in state["printer"]["variants"].as_array().into_iter().flatten() {
            engine.call("presets.select", &json!({"type": "printer", "name": v["name"], "force": true}))?;
            let mut h = DefaultHasher::new();
            all(engine)?.hash(&mut h);
            writeln!(out, "{maker}|{model}|{} {:016x}", v["variant"].as_str().unwrap_or("?"), h.finish())?;
            setups += 1;
        }
    }
    out.flush()?;
    Ok(json!({"printers": printers, "setups": setups}))
}
