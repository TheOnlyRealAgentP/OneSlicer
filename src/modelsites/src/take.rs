//! What a link in a page of a model site means for the slicer.

use crate::address::{Address, decode, strip};
use serde_json::{Value, json};

pub struct Site {
    pub name: &'static str,
    pub home: &'static str,
    /// the site itself and its own file servers (the later ones are named in Bambu Studio's and Creality Print's source)
    pub domains: &'static [&'static str],
    /// the site's own public search page, `{}` stands for the words. Only where somebody has seen that it works.
    pub search: Option<&'static str>,
}

impl Site {
    /// Where to go to look for `words`: the search page of the site, or its start page when there are no words or no address of its search is known.
    pub fn find(&self, words: &str) -> String {
        let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
        match self.search {
            Some(address) if !words.is_empty() => address.replace("{}", &encode(&words)),
            _ => self.home.into(),
        }
    }
}

/// Everything but letters, digits and a few harmless signs as %XX.
fn encode(text: &str) -> String {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"-_.~".contains(&b);
    text.bytes().map(|b| if plain(b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

pub const SITES: [Site; 5] = [
    Site { name: "Printables", home: "https://www.printables.com/model", domains: &["printables.com"], search: Some("https://www.printables.com/search/models?q={}") },
    Site {
        name: "MakerWorld",
        home: "https://makerworld.com/",
        domains: &["makerworld.com", "makerworld.bblmw.com", "public-cdn.bblmw.com"],
        search: Some("https://makerworld.com/en/search/models?keyword={}"),
    },
    Site { name: "Thingiverse", home: "https://www.thingiverse.com/", domains: &["thingiverse.com"], search: None },
    Site { name: "Thangs", home: "https://thangs.com/", domains: &["thangs.com"], search: Some("https://thangs.com/search/{}?scope=all") },
    Site { name: "Creality Cloud", home: "https://www.crealitycloud.com/", domains: &["crealitycloud.com", "file-cdn.creality.com"], search: Some("https://www.crealitycloud.com/search/models?q={}") },
];

/// The "open in slicer" schemes of the sites.
const SLICERS: [&str; 7] = ["orcaslicer", "prusaslicer", "bambustudio", "bambustudioopen", "cura", "crealityprintlink", "crealityprint"];
const TYPES: [&str; 9] = [".stl", ".3mf", ".step", ".stp", ".obj", ".amf", ".zip", ".svg", ".gcode"];

const NOT_ON_A_SITE: &str = "This link doesn't lead to a model on one of the sites.";
const OWN_APP: &str = "This button starts the site's own app. Use the normal download: the file is then sliced here.";

const PRINTABLES_SLICER: &str = "This is Printables' own slicer. To slice the model here, go back and tap EasyPrint beside a file.";
const CREALITY_SLICER: &str = "This is Creality's own cloud slicer. To slice the model here, go back and tap Download 3MF.";
const BAMBU_HANDY: &str =
    "This button needs the Bambu Handy app. Tap the arrow beside it and choose Download 3MF, then the model opens here.";

#[derive(Debug, PartialEq, Eq)]
pub enum Take {
    /// an ordinary page: the web view goes there
    Stay,
    /// the web view may go there, but it is worth a word
    Hint(&'static str),
    /// go to this address instead
    Go(String),
    /// the button hands a file to a slicer: that is us
    File(String),
    /// nothing to take; say why
    Tell(&'static str),
    /// nothing to take, and nothing worth saying
    Ignore,
}

impl Take {
    pub fn to_json(&self) -> Value {
        match self {
            Self::Stay => json!({"do": "stay"}),
            Self::Hint(text) => json!({"do": "stay", "text": text}),
            Self::Go(url) => json!({"do": "go", "url": url}),
            Self::File(url) => json!({"do": "file", "url": url}),
            Self::Tell(text) => json!({"do": "tell", "text": text}),
            Self::Ignore => json!({"do": "ignore"}),
        }
    }
}

pub fn trusted(address: &Address) -> bool {
    SITES.iter().any(|s| s.domains.iter().any(|d| address.within(d)))
}

/// `link` was tapped, or opened by a script, in a page of a site.
pub fn take(link: &str) -> Take {
    let link = link.trim_matches(' ');
    let Some((scheme, rest)) = link.split_once(':') else { return Take::Ignore };
    let scheme = scheme.to_ascii_lowercase();
    match scheme.as_str() {
        "https" => page_of(link),
        "http" => Address::read(&format!("https:{rest}")).map_or(Take::Ignore, |a| Take::Go(a.to_string())),
        // Android's way to name an app: intent://open?file=...#Intent;scheme=bambustudio;package=...;end
        "intent" => match inner(rest) {
            Some(link) => take_app(&link),
            None => Take::Tell(OWN_APP),
        },
        _ => take_app(link),
    }
}

/// Pages of the sites where their own slicer or app takes over. They do not say which file they are for, so the way back to
/// its download is told instead.
fn page_of(link: &str) -> Take {
    let Some(address) = Address::read(link) else { return Take::Stay };
    // the first part may be the language
    let mut parts = address.path().split('/').filter(|p| !p.is_empty()).peekable();
    parts.next_if(|p| p.len() == 2 || p.len() == 5 && p.as_bytes()[2] == b'-');
    match parts.next().unwrap_or_default() {
        "slice" if address.within("printables.com") => Take::Hint(PRINTABLES_SLICER),
        "flowslicer" if address.within("crealitycloud.com") => Take::Hint(CREALITY_SLICER),
        "open-app" if address.within("makerworld.com") => Take::Tell(BAMBU_HANDY),
        _ => Take::Stay,
    }
}

/// The link inside an intent, if it is one for a slicer. Everything else an intent can say is left out.
fn inner(rest: &str) -> Option<String> {
    let (data, extras) = rest.split_once("#Intent;")?;
    let scheme = extras.split(';').find_map(|e| e.strip_prefix("scheme="))?.to_ascii_lowercase();
    SLICERS.contains(&scheme.as_str()).then(|| format!("{scheme}:{data}"))
}

fn take_app(link: &str) -> Take {
    let Some((scheme, rest)) = link.split_once(':') else { return Take::Ignore };
    let scheme = scheme.to_ascii_lowercase();
    if SLICERS.contains(&scheme.as_str()) {
        return file(&scheme, rest).map_or(Take::Tell(NOT_ON_A_SITE), |a| Take::File(a.to_string()));
    }
    // links that belong to the web view or to other programs of the device: left alone without a word
    if matches!(scheme.as_str(), "about" | "blob" | "data" | "javascript" | "file" | "content" | "mailto" | "tel" | "sms")
        || !scheme.bytes().all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b))
    {
        return Take::Ignore;
    }
    Take::Tell(OWN_APP)
}

/// The file a slicer link names: `scheme://open?file=ADDRESS`, or `bambustudioopen://ADDRESS`. The address is encoded or
/// not; one that is not may have parameters of its own, so it goes on to the end (as Orca's Downloader reads it).
fn file(scheme: &str, rest: &str) -> Option<Address> {
    let value = match rest.split_once("file=") {
        Some((_, value)) => value,
        None if scheme == "bambustudioopen" => rest.strip_prefix("//")?,
        None => return None,
    };
    let text = if strip(value, "https://").is_some() { value.to_owned() } else { decode(value.split('&').next()?)? };
    // some buttons encode it twice
    let text = if strip(&text, "https%3A").is_some() { decode(&text)? } else { text };
    Address::read(&text).filter(trusted)
}

/// A name for a downloaded file that cannot leave its folder, or `None` if it is no kind of file the slicer opens.
pub fn safe_name(name: &str) -> Option<String> {
    let name = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let clean: String = name.chars().filter(|c| !c.is_control() && !"<>:\"|?*".contains(*c) && !hidden(*c)).collect();
    let clean = clean.trim().trim_start_matches('.');
    let kind = TYPES
        .iter()
        .find(|t| clean.len() >= t.len() && clean.get(clean.len() - t.len()..).is_some_and(|end| end.eq_ignore_ascii_case(t)))?;
    let stem: String = clean[..clean.len() - kind.len()].trim().chars().take(100).collect();
    // file names end at 255 bytes on Android
    let mut stem = stem;
    while stem.len() > 200 {
        stem.pop();
    }
    Some(if stem.is_empty() { "model".into() } else { stem } + kind)
}

/// Marks that turn text around or cannot be seen: they can make "x.gcode" look like another kind of file.
fn hidden(c: char) -> bool {
    matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn where_to_look() {
        let at = |name: &str, words: &str| SITES.iter().find(|s| s.name == name).unwrap().find(words);
        assert_eq!(at("Thangs", " cable   clip "), "https://thangs.com/search/cable%20clip?scope=all");
        assert_eq!(at("Creality Cloud", "a&b=c#d/\u{fc}"), "https://www.crealitycloud.com/search/models?q=a%26b%3Dc%23d%2F%C3%BC");
        assert_eq!(at("MakerWorld", "cable clip"), "https://makerworld.com/en/search/models?keyword=cable%20clip");
        assert_eq!((at("Thangs", " "), at("Thingiverse", "clip")), ("https://thangs.com/".into(), "https://www.thingiverse.com/".into()));
        for s in SITES { assert!(trusted(&Address::read(&s.find("x y")).unwrap()), "{}", s.name); }
    }
}
