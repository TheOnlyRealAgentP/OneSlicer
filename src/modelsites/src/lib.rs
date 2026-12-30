//! The model sites: which links and files the slicer takes from their pages, and what to say before a print that was
//! prepared by itself. Pages are strangers, so a link is only taken apart here, never followed or passed on as it came.

pub mod address;
mod ffi;
pub mod notes;
pub mod take;

use serde_json::{Value, json};

/// Answers one command of the app.
pub fn call(command: &str, args: &Value) -> Result<Value, String> {
    let text = |key: &str| args.get(key).and_then(Value::as_str).unwrap_or_default();
    Ok(match command {
        "sites.list" => take::SITES.iter().map(|s| json!({"name": s.name, "home": s.home, "domains": s.domains, "search": s.search})).collect(),
        // answers with the address as it was understood, so that nobody reads it differently afterwards
        "sites.trusted" => json!(address::Address::read(text("url")).filter(take::trusted).map(|a| a.to_string())),
        "sites.take" => take::take(text("link")).to_json(),
        "sites.name" => json!(take::safe_name(text("name"))),
        "sites.notes" => notes::notes(args),
        _ => return Err(format!("no such command: {}", command.escape_default())),
    })
}
