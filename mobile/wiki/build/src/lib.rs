//! Makes the wiki: one page for each Markdown file in `wiki/`, and the reference of the settings from the engine's own descriptions. Every link
//! is relative, so the result works at any address and from a folder.
pub mod check;
pub mod expand;
pub mod page;
pub mod program;
pub mod reference;
pub mod render;
pub mod site;

use std::path::{Path, PathBuf};

pub type Res<T> = Result<T, String>;

/// The folders everything is read from.
#[derive(Clone, Debug)]
pub struct Places {
    /// the app's repository: `app/` in the working folders, `mobile/` in the public source
    pub app: PathBuf,
    /// the engine's repository
    pub engine: PathBuf,
}

impl Places {
    pub fn find() -> Res<Places> {
        let app = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().map_err(|e| e.to_string())?;
        for p in ["../work/orca", ".."] {
            let engine = app.join(p);
            if engine.join("version.inc").is_file() {
                return Ok(Places { engine: engine.canonicalize().map_err(|e| e.to_string())?, app });
            }
        }
        Err(format!("no engine source beside {}", app.display()))
    }
    pub fn wiki(&self) -> PathBuf {
        self.app.join("wiki")
    }
    /// the version of the program this wiki belongs to
    pub fn version(&self) -> Res<String> {
        Ok(read(&self.app.join("VERSION"))?.split_whitespace().next().unwrap_or("").to_string())
    }
    /// where the wiki lies on the web, as the program knows it
    pub fn address(&self) -> Res<String> {
        program::address(&read(&self.app.join("core/src/AppName.h"))?)
    }
}

pub fn read(p: &Path) -> Res<String> {
    std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))
}

pub fn escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            _ => o.push(c),
        }
    }
    o
}

/// "What it costs" -> "what-it-costs"
pub fn slug(s: &str) -> String {
    let mut o = String::new();
    for c in s.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            o.push(c)
        } else if (c == ' ' || c == '-' || c == '/' || c == '_') && !o.ends_with('-') && !o.is_empty() {
            o.push('-')
        }
    }
    o.trim_end_matches('-').to_string()
}
