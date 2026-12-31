//! The Markdown files and the menu.
use crate::{Places, Res, read};

#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    /// a Markdown file
    Text(String),
    /// one page of the settings: (print, filament, printer or rest; the title of the page there)
    Settings(String, String),
}

#[derive(Clone, Debug)]
pub struct Page {
    /// the file's name without ending
    pub name: String,
    pub title: String,
    /// what the menu shows, when the title is too long for it
    pub short: String,
    /// one sentence for search engines and for the lists of pages
    pub about: String,
    pub section: String,
    pub source: Source,
}

/// `menu.txt`: a line with "# " begins a section, every other line is a page. "name = print/Quality" is a page made from the settings.
pub fn load(at: &Places) -> Res<Vec<Page>> {
    let dir = at.wiki();
    let (mut pages, mut section) = (Vec::<Page>::new(), String::new());
    for line in read(&dir.join("menu.txt"))?.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(s) = line.strip_prefix("# ") {
            section = s.to_string();
            continue;
        }
        if let Some((name, what)) = line.split_once('=') {
            let (kind, title) = what.trim().split_once('/').ok_or(format!("menu.txt: {line}"))?;
            pages.push(crate::reference::page(name.trim(), kind, title, &section)?);
            continue;
        }
        let p = parse(line, &section, &read(&dir.join(format!("{line}.md")))?)?;
        if pages.iter().any(|q| q.name == p.name) {
            return Err(format!("menu.txt has {line} twice"));
        }
        pages.push(p);
    }
    for f in std::fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten() {
        let n = f.file_name().to_string_lossy().to_string();
        if let Some(n) = n.strip_suffix(".md")
            && n != "README"
            && !pages.iter().any(|p| p.name == n)
        {
            return Err(format!("{n}.md is not in menu.txt"));
        }
    }
    Ok(pages)
}

fn parse(name: &str, section: &str, text: &str) -> Res<Page> {
    let rest = text.strip_prefix("---\n").ok_or(format!("{name}.md does not begin with ---"))?;
    let (head, body) = rest.split_once("\n---\n").ok_or(format!("{name}.md: its head does not end"))?;
    let field = |k: &str| head.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix(": ")).map(|v| v.trim().to_string());
    let title = field("title").ok_or(format!("{name}.md has no title"))?;
    let about = field("about").ok_or(format!("{name}.md has no about"))?;
    if !(50..=165).contains(&about.chars().count()) {
        return Err(format!("{name}.md: about has {} letters, 50 to 165 are good for a list of search results", about.chars().count()));
    }
    Ok(Page { name: name.into(), short: field("short").unwrap_or_else(|| title.clone()), title, about, section: section.into(), source: Source::Text(body.to_string()) })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_page_has_a_head() {
        let about = "A sentence that is long enough to stand in the results of a search.";
        let p = parse("x", "Start", &format!("---\ntitle: The first print\nshort: First\nabout: {about}\n---\nText\n")).unwrap();
        assert_eq!((p.title.as_str(), p.short.as_str(), p.about.as_str()), ("The first print", "First", about));
        assert_eq!(p.source, Source::Text("Text\n".into()));
        assert!(parse("x", "", "Text").is_err());
        assert!(parse("x", "", "---\ntitle: A\nabout: short\n---\n").is_err());
    }
}
