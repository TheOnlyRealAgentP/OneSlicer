//! Puts the pages together: menu, "on this page", previous and next, the data of the search, the sitemap.
use crate::expand::Lists;
use crate::page::{Page, Source};
use crate::reference::Settings;
use crate::render::{Body, World, render, size_of};
use crate::{Places, Res, check, escape};
use std::collections::BTreeMap;
use std::path::Path;

const STYLE: &str = include_str!("../look/wiki.css");
const SCRIPT: &str = include_str!("../look/wiki.js");
const FILES: &[(&str, &[u8])] = &[("sans.woff2", include_bytes!("../look/sans.woff2")), ("mono.woff2", include_bytes!("../look/mono.woff2")), ("plex-license.txt", include_bytes!("../look/plex-license.txt"))];

pub const NAME: &str = "OneSlicer";
const SOURCE: &str = "https://github.com/TheOnlyRealAgentP/OneSlicer";

/// Everything that goes into the folder, by name.
pub struct Site {
    pub files: BTreeMap<String, Vec<u8>>,
    pub pages: Vec<Page>,
    pub bodies: Vec<Body>,
    pub settings: Settings,
}

struct Around<'a> {
    at: &'a Places,
    pages: &'a [Page],
    settings: &'a Settings,
}

impl World for Around<'_> {
    fn link(&self, to: &str) -> Res<String> {
        if to.starts_with("https://") || to.starts_with('#') || to.starts_with("mailto:") {
            return Ok(to.to_string());
        }
        // the other parts of the project's site
        if to == "../" || to == "../app/" || to == "../privacy.html" {
            return Ok(to.to_string());
        }
        let (file, anchor) = to.split_once('#').map(|(f, a)| (f, Some(a))).unwrap_or((to, None));
        let name = file.strip_suffix(".md").ok_or(format!("the link {to} leads to no page"))?;
        // settings.md#layer_height is the entry of that setting, whatever page it is on
        if name == "settings"
            && let Some(a) = anchor
            && let Some(p) = self.settings.home(a, self.pages)
        {
            return Ok(format!("{}.html#{a}", p.name));
        }
        if !self.pages.iter().any(|p| p.name == name) {
            return Err(format!("the link {to} leads to no page"));
        }
        Ok(format!("{name}.html{}", anchor.map(|a| format!("#{a}")).unwrap_or_default()))
    }
    fn picture(&self, name: &str) -> Res<(u32, u32)> {
        let d = std::fs::read(self.at.wiki().join(name)).map_err(|e| format!("{name}: {e}"))?;
        size_of(&d).ok_or(format!("{name} is no picture"))
    }
    fn whole(&self, name: &str) -> Option<String> {
        let whole = name.replace(".webp", "-whole.webp");
        (whole != name && self.at.wiki().join(&whole).is_file()).then_some(whole)
    }
}

/// `any`: also with settings of another version, for work in between; the pages then say so
pub fn build(at: &Places, any: bool) -> Res<Site> {
    let settings = Settings::load(at)?;
    if !any {
        settings.fits(&at.version()?)?;
    }
    let pages = crate::page::load(at)?;
    let around = Around { at, pages: &pages, settings: &settings };
    let link = |k: &str| settings.home(k, &pages).map(|p| format!("{}.html#{k}", p.name)).unwrap_or_else(|| "settings.html".into());
    // in Markdown the links are those of Markdown; `Around::link` makes both the same
    let link_md = |k: &str| format!("settings.md#{k}");
    let lists = Lists { at, settings: &settings, pages: &pages, link: &link_md };
    let html = Lists { at, settings: &settings, pages: &pages, link: &link };
    let mut bodies = vec![];
    for p in &pages {
        bodies.push(match &p.source {
            Source::Text(t) => {
                // the index of the settings is HTML already, all other lists are Markdown
                let t = if t.contains("{{settings}}") { html.expand(&p.name, t)? } else { lists.expand(&p.name, t)? };
                render(&p.name, &t, &around)?
            }
            Source::Settings(kind, title) => settings.body(kind, title, &link),
        });
    }
    let (version, address) = (at.version()?, at.address()?);
    let mut files = BTreeMap::new();
    for (i, p) in pages.iter().enumerate() {
        files.insert(format!("{}.html", p.name), frame(&pages, i, &bodies[i], &version, &address, &settings).into_bytes());
    }
    files.insert("wiki.css".into(), STYLE.into());
    files.insert("wiki.js".into(), SCRIPT.into());
    files.insert("search-data.js".into(), search(&pages, &bodies)?.into_bytes());
    files.insert("sitemap.xml".into(), sitemap(&pages, &address).into_bytes());
    for (n, d) in FILES {
        files.insert(n.to_string(), d.to_vec());
    }
    files.insert("icon.svg".into(), std::fs::read(at.app.join("logo/icon.svg")).map_err(|e| format!("logo/icon.svg: {e}"))?);
    for f in std::fs::read_dir(at.wiki().join("pictures")).map_err(|e| e.to_string())?.flatten() {
        let n = format!("pictures/{}", f.file_name().to_string_lossy());
        files.insert(n, std::fs::read(f.path()).map_err(|e| e.to_string())?);
    }
    let site = Site { files, pages, bodies, settings };
    let bad = check::links(&site.files);
    if bad.is_empty() { Ok(site) } else { Err(bad.join("\n")) }
}

/// Writes the folder anew. Only a folder that is not there, is empty or was made by this program is written to.
pub fn write(site: &Site, out: &Path) -> Res<()> {
    let ours = out.join("search-data.js").is_file();
    if out.exists() {
        let empty = std::fs::read_dir(out).map_err(|e| e.to_string())?.next().is_none();
        if !ours && !empty {
            return Err(format!("{} is there already and is not a wiki", out.display()));
        }
        std::fs::remove_dir_all(out).map_err(|e| e.to_string())?;
    }
    for (n, d) in &site.files {
        let p = out.join(n);
        std::fs::create_dir_all(p.parent().unwrap()).and_then(|_| std::fs::write(&p, d)).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    Ok(())
}

fn menu(pages: &[Page], here: usize) -> String {
    let mut h = String::new();
    let mut section = "";
    for (i, p) in pages.iter().enumerate() {
        if p.section != section {
            if !section.is_empty() {
                h += "</ul></details>\n";
            }
            section = &p.section;
            let open = if section == pages[here].section { " open" } else { "" };
            h += &format!("<details{open}><summary>{}</summary><ul>\n", escape(section));
        }
        let current = if i == here { " aria-current=\"page\"" } else { "" };
        h += &format!("<li><a href=\"{}.html\"{current}>{}</a></li>\n", p.name, escape(&p.short));
    }
    h + "</ul></details>\n"
}

fn toc(b: &Body) -> String {
    let mut h = String::from("<ul>");
    for (n, id, t) in b.toc.iter().filter(|t| t.0 <= 3) {
        h += &format!("<li class=\"h{n}\"><a href=\"#{id}\">{}</a></li>", escape(t));
    }
    h + "</ul>"
}

fn frame(pages: &[Page], i: usize, b: &Body, version: &str, address: &str, settings: &Settings) -> String {
    let p = &pages[i];
    let home = p.name == "index";
    let url = if home { address.to_string() } else { format!("{address}{}.html", p.name) };
    let title = if home { format!("{NAME} wiki: help for the 3D printing slicer") } else { format!("{} | {NAME} wiki", p.title) };
    let edges = |j: Option<usize>, rel: &str, word: &str| match j.and_then(|j| pages.get(j)) {
        Some(q) => format!("<a rel=\"{rel}\" href=\"{}.html\"><small>{word}</small>{}</a>", q.name, escape(&q.title)),
        None => "<span></span>".into(),
    };
    let (small, wide) = if b.toc.len() > 1 {
        let t = toc(b);
        (format!("<details class=\"toc\"><summary>On this page</summary>{t}</details>\n"), format!("<nav class=\"beside\" aria-label=\"On this page\"><p>On this page</p>{t}</nav>\n"))
    } else {
        Default::default()
    };
    let source = match &p.source {
        Source::Text(_) => format!("<a href=\"{SOURCE}/blob/v{version}/mobile/wiki/{}.md\">Source of this page</a>", p.name),
        _ => format!("Made from the engine's own descriptions of its settings, {}. <a href=\"{SOURCE}/tree/v{version}/mobile/wiki\">Source</a>", match &settings.version { Some(v) if v == version => format!("version {v}"), Some(v) => format!("<b>still those of version {v}</b>"), None => "<b>of an older version</b>".into() }),
    };
    format!(
        r##"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<meta name="description" content="{about}">
<link rel="canonical" href="{url}">
<meta name="robots" content="index, follow, max-image-preview:large">
<meta name="theme-color" content="#1E2023">
<meta property="og:type" content="{kind}">
<meta property="og:site_name" content="{NAME} wiki">
<meta property="og:title" content="{title}">
<meta property="og:description" content="{about}">
<meta property="og:url" content="{url}">
<meta name="twitter:card" content="summary">
<link rel="icon" href="icon.svg" type="image/svg+xml">
<link rel="preload" href="sans.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="wiki.css">
<script>try{{document.documentElement.dataset.theme=localStorage.getItem("wiki-theme")||""}}catch(e){{}}</script>
<script src="wiki.js" defer></script>
</head>
<body>
<a class="skip" href="#w-text">Go to the text</a>
<header class="top">
<a class="mark" href="index.html"><img src="icon.svg" alt="" width="32" height="32"><b>{NAME}</b> wiki</a>
<div class="find" role="search"><input id="w-find" type="search" placeholder="Search the wiki" aria-label="Search the wiki" autocomplete="off" spellcheck="false" role="combobox" aria-expanded="false" aria-controls="w-found" aria-autocomplete="list" hidden><div id="w-found" role="listbox" aria-label="Results" hidden></div><p id="w-count" class="quiet" aria-live="polite"></p></div>
<button id="w-theme" type="button" hidden>Light</button>
<a class="open" href="#w-menu" id="w-menu-button">Menu</a>
</header>
<div class="page">
<nav id="w-menu" aria-label="All pages">
<a class="close" href="#">Close the menu</a>
{menu}<p class="out"><a href="../">Project page</a><a href="../app/">Open OneSlicer in the browser</a></p>
</nav>
<main id="w-text" tabindex="-1">
<p class="where">{section}</p>
<h1>{h1}</h1>
{small}<article>
{html}</article>
<nav class="next" aria-label="Previous and next page">{prev}{next}</nav>
<footer><p>{source}. For version {version}. {NAME} is free software under the <a href="https://www.gnu.org/licenses/agpl-3.0.html">GNU AGPL, version 3</a>, without any warranty, and so is this wiki.</p></footer>
</main>
{wide}</div>
</body>
</html>
"##,
        title = escape(&title),
        about = escape(&p.about),
        kind = if home { "website" } else { "article" },
        menu = menu(pages, i),
        section = escape(&p.section),
        h1 = escape(&p.title),
        html = b.html,
        prev = edges(i.checked_sub(1), "prev", "Previous"),
        next = edges(Some(i + 1), "next", "Next"),
    )
}

/// A script and not a JSON file: a page that is opened from a folder may not fetch anything.
fn search(pages: &[Page], bodies: &[Body]) -> Res<String> {
    let mut all = vec![];
    for (p, b) in pages.iter().zip(bodies) {
        let setting = matches!(p.source, Source::Settings(..));
        let parts: Vec<_> = b.parts.iter().map(|x| {
            // of a setting its first words are enough
            let t = if setting && x.text.len() > 260 { x.text.char_indices().take_while(|(i, _)| *i < 260).map(|(_, c)| c).collect() } else { x.text.clone() };
            serde_json::json!([x.anchor, x.title, t])
        }).collect();
        all.push(serde_json::json!([p.name, p.title, p.section, setting as u8, parts]));
    }
    // "</script" cannot end anything here (the file is loaded by itself), but line ends of JavaScript are not those of JSON
    let t = serde_json::to_string(&all).map_err(|e| e.to_string())?.replace('\u{2028}', " ").replace('\u{2029}', " ");
    Ok(format!("wikiSearch({t});\n"))
}

fn sitemap(pages: &[Page], address: &str) -> String {
    let mut s = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n");
    for p in pages {
        s += &format!("<url><loc>{address}{}</loc></url>\n", if p.name == "index" { String::new() } else { format!("{}.html", p.name) });
    }
    s + "</urlset>\n"
}
