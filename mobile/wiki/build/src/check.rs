//! What has to be true before the wiki goes anywhere.
use std::collections::{BTreeMap, HashMap, HashSet};

/// the text of a piece of HTML
pub fn strip(h: &str) -> String {
    let (mut o, mut inside) = (String::new(), false);
    for c in h.chars() {
        match c {
            '<' => inside = true,
            '>' => inside = false,
            _ if !inside => o.push(c),
            _ => {}
        }
    }
    o.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&amp;", "&")
}

/// every value of an attribute in a page
pub fn values<'a>(h: &'a str, name: &str) -> Vec<&'a str> {
    let key = format!(" {name}=\"");
    let mut v = vec![];
    let mut rest = h;
    while let Some(i) = rest.find(&key) {
        rest = &rest[i + key.len()..];
        if let Some(e) = rest.find('"') {
            v.push(&rest[..e]);
            rest = &rest[e..];
        }
    }
    v
}

/// Dead links, links to anchors that are not there, anchors that are there twice, pictures without a text, pictures nobody shows.
pub fn links(files: &BTreeMap<String, Vec<u8>>) -> Vec<String> {
    let mut bad = vec![];
    let mut anchors: HashMap<&str, HashSet<&str>> = HashMap::new();
    let pages: Vec<(&str, &str)> = files.iter().filter(|f| f.0.ends_with(".html")).map(|(n, d)| (n.as_str(), std::str::from_utf8(d).unwrap_or(""))).collect();
    for (n, h) in &pages {
        let mut set = HashSet::new();
        for id in values(h, "id") {
            if !set.insert(id) {
                bad.push(format!("{n}: the anchor {id} is there twice"));
            }
        }
        anchors.insert(n, set);
    }
    let mut shown = HashSet::new();
    for (n, h) in &pages {
        for to in values(h, "href").into_iter().chain(values(h, "src")) {
            if to.starts_with("https://") || to.starts_with("mailto:") || to == "#" || matches!(to, "../" | "../app/" | "../privacy.html") {
                continue;
            }
            if to.starts_with("http:") || to.starts_with('/') || to.starts_with("..") {
                bad.push(format!("{n}: {to} is no relative link into the wiki and not https"));
                continue;
            }
            let (file, anchor) = to.split_once('#').map(|(f, a)| (f, Some(a))).unwrap_or((to, None));
            let file = if file.is_empty() { n } else { file };
            shown.insert(file);
            if !files.contains_key(file) {
                bad.push(format!("{n}: dead link {to}"));
            } else if let Some(a) = anchor
                && !anchors.get(file).is_some_and(|s| s.contains(a))
            {
                bad.push(format!("{n}: {to}: there is no such place on the page"));
            }
        }
        for img in h.split("<img ").skip(1) {
            let tag = img.split('>').next().unwrap_or("");
            let tag = format!(" {tag}");
            let alt = values(&tag, "alt");
            if alt.is_empty() || alt[0].is_empty() && !tag.contains("icon.svg") {
                bad.push(format!("{n}: a picture without a text: {tag}"));
            }
            if !tag.contains("width=") {
                bad.push(format!("{n}: a picture without its size: {tag}"));
            }
        }
    }
    for f in files.keys().filter(|f| f.starts_with("pictures/")) {
        if !shown.contains(f.as_str()) {
            bad.push(format!("{f} is shown nowhere"));
        }
    }
    bad
}

#[cfg(test)]
mod tests {
    use super::*;
    fn site(f: &[(&str, &str)]) -> BTreeMap<String, Vec<u8>> {
        f.iter().map(|(n, t)| (n.to_string(), t.as_bytes().to_vec())).collect()
    }
    #[test]
    fn what_is_wrong_is_found() {
        assert!(links(&site(&[("a.html", "<p id=\"x\"></p><a href=\"b.html#y\">b</a>"), ("b.html", "<p id=\"y\">")])).is_empty());
        for (page, word) in [
            ("<a href=\"c.html\">", "dead"),
            ("<a href=\"#none\">", "no such place"),
            ("<p id=\"x\"></p><p id=\"x\"></p>", "twice"),
            ("<a href=\"/x\">", "no relative"),
            ("<a href=\"http://x.org\">", "not https"),
            ("<img src=\"pictures/p.webp\" width=\"1\" alt=\"\">", "without a text"),
            ("", "shown nowhere"),
        ] {
            let b = links(&site(&[("a.html", page), ("pictures/p.webp", "")]));
            assert!(b.iter().any(|b| b.contains(word)), "{page}: {b:?}");
        }
    }
}
