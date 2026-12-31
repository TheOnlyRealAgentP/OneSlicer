//! What has to be true of the finished wiki.
use oneslicer_wiki::{Places, page::Source, program, site};
use std::sync::LazyLock;

static AT: LazyLock<Places> = LazyLock::new(|| Places::find().unwrap());
static SITE: LazyLock<site::Site> = LazyLock::new(|| site::build(&AT, true).unwrap_or_else(|e| panic!("{e}")));

/// Links, anchors and pictures are looked at while it is built (check.rs), so this is the test for them.
#[test]
fn it_can_be_built() {
    assert!(SITE.pages.len() > 40, "{}", SITE.pages.len());
    for (n, d) in &SITE.files {
        assert!(!d.is_empty(), "{n} is empty");
        assert!(d.len() < 600_000, "{n} is too large for a phone: {} KB", d.len() / 1000);
    }
}

/// Words in bold are those of the program, as they stand there.
#[test]
fn the_program_is_quoted_as_it_speaks() {
    let words = program::words(&AT);
    assert!(words.len() > 5000, "{}", words.len());
    let of_settings: std::collections::HashSet<String> = SITE.settings.opts.values().flat_map(|o| o.choices.iter().cloned().chain([o.label.clone()])).map(|s| program::same(&s)).collect();
    let mut wrong = vec![];
    for (p, b) in SITE.pages.iter().zip(&SITE.bodies).filter(|(p, _)| matches!(p.source, Source::Text(_))) {
        for q in &b.quoted {
            // a lead-in that ends with a sign is no word of the program
            if q.ends_with([':', '.']) {
                continue;
            }
            let s = program::same(q);
            // "Plate 1", "1A": the number belongs to this example
            let plain = s.trim_end_matches(|c: char| c.is_ascii_digit()).trim().to_string();
            if !words.contains(&s) && !of_settings.contains(&s) && !words.contains(&plain) && !begins(&words, &s) && !NOT_OURS.contains(&s.as_str()) {
                wrong.push(format!("{}: {q}", p.name));
            }
        }
    }
    assert!(wrong.is_empty(), "not found in the program:\n{}", wrong.join("\n"));
}
/// "Always do this" for "Always do this. You can change it at the top of the Models page."
fn begins(words: &std::collections::HashSet<String>, s: &str) -> bool {
    words.iter().any(|w| w.strip_prefix(s).is_some_and(|r| r.starts_with(['.', ':'])))
}
/// a word on the screen of the printer, one of the browser, and "About %s" with the name in it
const NOT_OURS: &[&str] = &["Print Files", "Local network", "About OneSlicer"];

/// What stands in the calls that open a page of the wiki: `wiki_page("...")`, `wikiPage("...")`, `fix("wiki:...")`, and the places for the tips.
fn opened() -> Vec<(String, String)> {
    let mut all = vec![];
    for d in ["core/src", "app/app/src/main/java", "app/ui/src/commonMain", "app/desk/src/main", "web/pagekit/src", "web/page", "lookkit/src"] {
        look(&AT.app.join(d), &mut all);
    }
    all
}
fn look(dir: &std::path::Path, all: &mut Vec<(String, String)>) {
    for f in std::fs::read_dir(dir).unwrap().flatten() {
        let p = f.path();
        if p.is_dir() {
            look(&p, all);
            continue;
        }
        let Ok(t) = std::fs::read_to_string(&p) else { continue };
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        assert!(!t.contains("orcaslicer.com/wiki") || name == "Wiki.cpp", "{name} still opens OrcaSlicer's wiki");
        for call in ["wiki_page(\"", "wikiPage(\"", "fix(\"wiki:", "wiki_page(&format!(\"", "\", \"settings#", "\", \"calibration"] {
            for x in t.split(call).skip(1) {
                let page = x.split('"').next().unwrap();
                let page = if call.starts_with("\", ") { format!("{}{page}", &call[4..]) } else { page.to_string() };
                all.push((name.clone(), page));
            }
        }
    }
}

/// Every link the program can open leads to a page and a place that are there.
#[test]
fn every_link_of_the_program_is_answered() {
    let links = opened();
    assert!(links.len() > 20, "only {} links were found in the source: are they written in another way now?", links.len());
    let anchors = |file: &str| -> Option<std::collections::HashSet<String>> {
        let h = std::str::from_utf8(SITE.files.get(file)?).ok()?;
        Some(oneslicer_wiki::check::values(h, "id").into_iter().map(str::to_string).collect())
    };
    for (from, link) in &links {
        let (page, place) = link.split_once('#').map(|(p, a)| (p, Some(a))).unwrap_or((link, None));
        let file = if page.is_empty() { "index.html".to_string() } else { format!("{page}.html") };
        let there = anchors(&file).unwrap_or_else(|| panic!("{from} opens {link}: there is no page {file}"));
        match place {
            // the key of a setting is filled in while the program runs: then all of them have to be there
            Some(a) if a.is_empty() || a.starts_with(['$', '{']) => {
                assert_eq!(page, "settings", "{from}: {link}");
                for k in SITE.settings.opts.keys() {
                    assert!(there.contains(k), "{from} can open settings#{k}, which is not there");
                }
            }
            Some(a) => assert!(there.contains(a), "{from} opens {link}: there is no such place"),
            None => {}
        }
    }
    // all settings the screens show are among them
    for k in SITE.settings.places.keys().chain(SITE.settings.middle.keys()) {
        assert!(SITE.settings.opts.contains_key(k), "{k}");
    }
}

/// OrcaSlicer's tips of the day link into its own wiki: each of them has a place in ours (core/src/Wiki.cpp).
#[test]
fn the_tips_have_their_places() {
    let tips = std::fs::read_to_string(AT.engine.join("resources/data/hints.ini")).unwrap();
    let ours = std::fs::read_to_string(AT.app.join("core/src/Wiki.cpp")).unwrap();
    let mut n = 0;
    for l in tips.lines().filter_map(|l| l.split_once("documentation_link")?.1.trim_start_matches([' ', '=']).trim().strip_prefix("https://www.orcaslicer.com/wiki/")) {
        assert!(ours.contains(&format!("{{\"{l}\", ")), "no place for {l}");
        n += 1;
    }
    assert!(n >= 5, "{n}");
}

/// The list of shortcuts was taken from the running program: every name is still in its source.
#[test]
fn the_shortcuts_are_those_of_the_program() {
    let words = program::words(&AT);
    let d: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(AT.wiki().join("data/shortcuts.json")).unwrap()).unwrap();
    for p in d["pages"].as_array().unwrap() {
        for r in p["rows"].as_array().unwrap() {
            let s = r["description"].as_str().unwrap();
            assert!(words.contains(&program::same(s)), "{s}");
        }
    }
}

/// The search finds what people type first.
#[test]
fn the_search_has_everything() {
    let t = std::str::from_utf8(&SITE.files["search-data.js"]).unwrap();
    for w in ["Layer height", "layer_height", "Nozzle temperature", "Bag clip", "A first part", "Ctrl", "LAN Only Mode", "AppImage"] {
        assert!(t.contains(w), "{w}");
    }
}

/// No page says a thing the house rules forbid, and nothing in the folder tells who built it.
#[test]
fn words_that_do_not_belong_here() {
    for (n, d) in SITE.files.iter().filter(|f| f.0.ends_with(".html")) {
        let t = oneslicer_wiki::check::strip(std::str::from_utf8(d).unwrap());
        // (put together here, so that this file does not have them either)
        for w in ["utiliz", "utilis", "agents/", concat!("tablet-", "ports"), concat!("PLAN", ".md"), "TODO"] {
            assert!(!t.to_lowercase().contains(&w.to_lowercase()), "{n} has \"{w}\"");
        }
    }
    // PYTHON: one that has fonttools and brotli, to look into the fonts too
    let python = std::env::var("PYTHON").unwrap_or("python3".into());
    let o = std::process::Command::new(python).arg("-B").arg(AT.app.join("web/private.py")).arg(AT.wiki()).output().expect("Python");
    let said = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    if said.contains("brotli") && !o.status.success() {
        eprintln!("private.py could not look: set PYTHON to one that has brotli");
    } else {
        assert!(o.status.success(), "{said}");
    }
}
