//! What the program itself says: its address of this wiki, the links it opens, and the words on its screens.
use crate::{Places, Res};
use std::collections::HashSet;
use std::path::Path;

/// `APP_WIKI` in core/src/AppName.h: the one place that has the address
pub fn address(h: &str) -> Res<String> {
    let l = h.lines().find(|l| l.starts_with("#define APP_WIKI ")).ok_or("core/src/AppName.h has no APP_WIKI")?;
    let a = l.split('"').nth(1).ok_or("APP_WIKI is not a text")?;
    if a.starts_with("https://") && a.ends_with('/') { Ok(a.to_string()) } else { Err(format!("APP_WIKI: {a} has to begin with https:// and end with /")) }
}

/// Where the words on the screens are written: the app, the page and those parts of the engine that speak.
const SPEAKERS: &[&str] = &["app/app/src/main/java", "app/ui/src/commonMain/kotlin", "app/desk/src/main", "core/src", "lookkit/src", "web/pagekit/src", "web/page"];
const ENGINE: &[&str] = &["src/slic3r/GUI", "src/slic3r/Utils", "src/libslic3r", "src/cadkit/src", "src/cadkit/lessons", "src/examples/src", "src/makers/src", "src/lessons/src", "src/printers/src", "src/station/src", "src/pluginkit/src", "src/platekit/src", "src/modelsites/src", "resources/makers"];

/// Every text the program can show, as far as it stands between quotes in the source; also the pieces between the tags of HTML.
pub fn words(at: &Places) -> HashSet<String> {
    let mut all = HashSet::new();
    for (root, list) in [(&at.app, SPEAKERS), (&at.engine, ENGINE)] {
        for d in list {
            walk(&root.join(d), &mut all);
        }
    }
    // a name that is put together: "OneSlicer" is in AppName.h, and the page adds " Lite" to it (web/pagekit/src/lib.rs)
    let read = |f: &str| std::fs::read_to_string(at.app.join(f)).unwrap_or_default();
    let (name, page) = (read("core/src/AppName.h"), read("web/pagekit/src/lib.rs"));
    if let Some(name) = name.split("#define APP_NAME \"").nth(1).and_then(|t| t.split('"').next()) {
        for more in page.split("concat!(env!(\"APP_NAME\"), \"").skip(1).filter_map(|t| t.split('"').next()) {
            add(&format!("{name}{more}"), &mut all);
        }
    }
    all
}

fn walk(dir: &Path, all: &mut HashSet<String>) {
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = f.path();
        if p.is_dir() {
            walk(&p, all);
        } else if p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["kt", "rs", "cpp", "hpp", "h", "inc", "fn", "js", "html", "json"].contains(&e))
            && let Ok(t) = std::fs::read_to_string(&p)
        {
            literals(&t, all);
        }
    }
}

fn literals(t: &str, all: &mut HashSet<String>) {
    let b: Vec<char> = t.chars().collect();
    let mut i = 0;
    while i < b.len() {
        if b[i] != '"' {
            i += 1;
            continue;
        }
        let (mut s, mut k) = (String::new(), i + 1);
        while k < b.len() && b[k] != '"' && b[k] != '\n' {
            if b[k] == '\\' && k + 1 < b.len() {
                k += 1;
                s.push(if b[k] == 'n' { '\n' } else { b[k] });
            } else {
                s.push(b[k]);
            }
            k += 1;
        }
        // what is between two tags is a text of its own, on both sides of a quote: >Try again<
        for x in s.split(['<', '>', '\n', '|']) {
            add(x, all);
        }
        add(&s, all);
        // a text without an end on its line was no text: look on right behind its first sign
        i = if k < b.len() && b[k] == '"' { k + 1 } else { i + 1 };
    }
    for x in t.split('>').skip(1) {
        if let Some((x, _)) = x.split_once('<')
            && x.len() < 200
        {
            add(x, all);
        }
    }
}

fn add(s: &str, all: &mut HashSet<String>) {
    let s = same(s);
    if s.chars().any(char::is_alphabetic) {
        all.insert(s);
    }
}

/// the same words with and without the sign behind them
pub fn same(s: &str) -> String {
    s.trim().trim_end_matches([':', '.', '…', ' ']).replace("&amp;", "&").to_string()
}
