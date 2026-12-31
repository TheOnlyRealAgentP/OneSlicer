//! The Models page: the ways to the model sites and back, and what happens with a model that comes in. The sites themselves open beside this
//! page: they let nobody show them inside of another one, and a page of ours could not sign anybody in there either.
//! Which links count, where a search leads and what is said about a print comes from `modelsites`, the same as in the app.
use crate::{
    draw::icon,
    notes,
    state::{Dialog, State, Tab},
    take::{SITES, Take, take, trusted},
    address::Address,
    project::About,
    view::note,
    words::{ago, clock, escape as esc, number},
};
use serde_json::{Value, json};

/// What came in and waits for the answer what it is for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Arrival {
    pub names: Vec<String>,
    /// where it is from, when that is known
    pub site: String,
    pub about: About,
}

/// A model that was opened before. The file itself lies in the browser's storage under its number.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Recent {
    pub id: u64,
    pub name: String,
    pub site: String,
    /// milliseconds since 1970, and bytes
    pub when: f64,
    pub size: f64,
    pub about: About,
}
/// So many are remembered, and so many bytes of them are kept.
pub const RECENT: (usize, f64) = (20, 300e6);
/// A larger file is not kept.
pub const RECENT_FILE: f64 = 100e6;
/// Puts one at the top of the list; tells the numbers of those that have to go. The same file again is one.
pub fn remember(list: &mut Vec<Recent>, new: Recent) -> Vec<u64> {
    let mut gone: Vec<u64> = list.iter().filter(|r| r.name == new.name && r.size == new.size).map(|r| r.id).collect();
    list.retain(|r| !gone.contains(&r.id));
    list.insert(0, new);
    let mut bytes = 0.;
    let keep = list.iter().take(RECENT.0).take_while(|r| { bytes += r.size; bytes <= RECENT.1 }).count().max(1);
    gone.extend(list.drain(keep..).map(|r| r.id));
    gone
}
/// "by Ann, license BY 4.0"
fn made(a: &About) -> String {
    let l: Vec<String> = [("by ", &a.by), ("license ", &a.license)].iter().filter(|x| !x.1.is_empty()).map(|x| format!("{}{}", x.0, x.1)).collect();
    l.join(", ")
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Step {
    #[default]
    Opening,
    Slicing,
    Ready,
    Stopped,
}

/// "Get ready to print": how far it is.
#[derive(Clone, Debug, Default)]
pub struct Quick {
    pub name: String,
    pub step: Step,
    /// what `modelsites` says about it
    pub notes: Vec<Value>,
    /// the printer the file was made for, when it is another one
    pub made_for: String,
    /// plates of a project that was opened whole
    pub plates: usize,
}

/// The browser, as far as the way back depends on it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Browser {
    #[default]
    Chrome,
    Edge,
    Firefox,
    Safari,
    Android,
    Apple,
}
impl Browser {
    /// `touch`: an iPad says it is a Mac, only that it has a touch screen gives it away.
    pub fn of(agent: &str, touch: bool) -> Browser {
        let has = |w: &str| agent.contains(w);
        if has("Android") { Browser::Android }
        else if has("iPhone") || has("iPad") || has("Macintosh") && touch && has("Safari") && !has("Chrome") { Browser::Apple }
        else if has("Edg/") { Browser::Edge }
        else if has("Firefox/") { Browser::Firefox }
        else if has("Safari/") && !has("Chrome/") { Browser::Safari }
        else { Browser::Chrome }
    }
    /// The shortest way for a downloaded file to come here.
    pub fn way(self) -> &'static str {
        match self {
            Browser::Chrome => "Chrome lists the download at its top right. Drag it from there onto this page.",
            Browser::Edge => "Edge lists the download at its top right. Drag it from there onto this page.",
            Browser::Firefox => "Drag the file from your folder of downloads onto this page.",
            Browser::Safari => "Safari lists the download at its top right. Drag it from there onto this page.",
            Browser::Android => "When the download is done, press the button and choose it among your downloads.",
            Browser::Apple => "The download lies in the Files app. Press the button and choose it there.",
        }
    }
    /// where a saved file is
    pub fn kept(self) -> &'static str {
        match self {
            Browser::Android => ", in your downloads",
            Browser::Apple => ". It lies in the Files app, under Downloads",
            _ => ", in the folder for downloads",
        }
    }
    pub fn drags(self) -> bool {
        !matches!(self, Browser::Android | Browser::Apple)
    }
}

/// What a link means here. The app follows a link in its own window; a page can only fetch a file that the site gives to everybody, or open the
/// site beside itself.
#[derive(Debug, PartialEq)]
pub enum Way {
    /// a file on a server of the sites: address and name
    Fetch(String, String),
    /// a page of a site
    Open(String),
    /// neither; say why
    Say(String),
}
pub fn way(link: &str) -> Way {
    let link = link.trim();
    // copied without its beginning; a colon may also stand further back: thingiverse.com/thing:1
    let link = if link.is_empty() || link.split_once(':').is_some_and(|(front, _)| !front.contains('/')) { link.to_string() } else { format!("https://{link}") };
    const NOT: &str = "This link doesn't lead to a model on one of the sites.";
    let of = |url: &str| -> Way {
        let Some(a) = Address::read(url).filter(trusted) else { return Way::Say(NOT.into()) };
        match crate::take::safe_name(&a.file_name()) { Some(n) => Way::Fetch(a.to_string(), n), None => Way::Open(a.to_string()) }
    };
    match take(&link) {
        Take::File(url) => match Address::read(&url) { Some(a) => Way::Fetch(a.to_string(), crate::take::safe_name(&a.file_name()).unwrap_or_else(|| "model.3mf".into())), None => Way::Say(NOT.into()) },
        Take::Go(url) => of(&url),
        Take::Stay => of(&link),
        // the site's own slicer: what is said about it in the app names buttons that only work there
        Take::Hint(_) => Way::Say("This is the site's own slicer. Open the page of the model instead and press its download button.".into()),
        Take::Tell(t) if t == NOT => Way::Say(NOT.into()),
        Take::Tell(_) => Way::Say("This link starts an app of the site. Open the page of the model instead and press its download button.".into()),
        Take::Ignore => Way::Say(NOT.into()),
    }
}
/// the site an address belongs to
pub fn site_of(url: &str) -> &'static str {
    Address::read(url).and_then(|a| SITES.iter().find(|s| s.domains.iter().any(|d| a.within(d)))).map_or("", |s| s.name)
}

/// What stands on the card of a site below its name.
pub fn card_says(site: usize, words: &str) -> String {
    let words = words.trim();
    if words.is_empty() { SITES[site].domains[0].into() } else if SITES[site].search.is_some() { format!("Search for \u{201c}{words}\u{201d}") } else { "Opens its start page, your words are copied".into() }
}

pub fn page(s: &State) -> String {
    if s.tab != Tab::Models { return String::new() }
    let words = &s.words;
    let cards: String = SITES.iter().enumerate().map(|(i, x)| format!(
        r#"<a class="site{}" id="site-{i}" data-do="site:{i}" href="{}" target="_blank" rel="noopener noreferrer"><b>{}</b><small id="site-says-{i}">{}</small>{}</a>"#,
        if s.choice.site == x.name { " last" } else { "" }, esc(&x.find(words)), esc(x.name), esc(&card_says(i, words)), icon("out"))).collect();
    let mut o = String::from(r#"<div class="page"><h1 class="hide">Models</h1>"#);
    if !s.notices.is_empty() { o += &format!(r#"<div class="notes">{}</div>"#, s.notices.iter().enumerate().map(|(i, x)| note(i, x, true)).collect::<String>()); }
    o += &crate::learn::section(s);
    o += &format!(r#"<section aria-labelledby="h-find"><h2 class="first" id="h-find">Find a model</h2>
<label class="find">{}<input type="search" id="words" data-do="words" value="{}" placeholder="What are you looking for?" aria-label="What are you looking for?" autocomplete="off" enterkeyhint="search"></label>
<div class="sites">{cards}</div><p class="q">The sites open beside this page. Signing in there stays between you and the site.</p></section>"#, icon("search"), esc(words));
    let ways = if s.browser.drags() { r#"<b>Drop the file here</b>"# } else { "" };
    // beside each other where there is room: the way in, and what came in before
    if !s.recent.is_empty() { o += r#"<div class="both">"#; }
    o += &format!(r#"<section class="bring" aria-labelledby="h-bring"><h2 id="h-bring">Bring it here</h2><div class="dropzone">{}{ways}<p>{}</p><button class="main" id="open-download" data-do="open-download">{}<span>Open the file you downloaded</span></button><small>STL, 3MF, STEP, OBJ, AMF or ZIP</small></div>
<div class="link"><input id="link" data-do="link-text" value="{}" inputmode="url" placeholder="Or paste a link to a model" aria-label="Link to a model" autocomplete="off" spellcheck="false"><button class="wide" id="link-go" data-do="link">Open</button></div></section>"#,
        if s.browser.drags() { icon("download") } else { String::new() }, s.browser.way(), icon("folder"), esc(&s.link));
    if !s.recent.is_empty() {
        o += r#"<section aria-labelledby="h-recent"><header class="row-head"><h2 id="h-recent">Recent models</h2><button class="quiet" id="recent-clear" data-do="recent-clear">Clear all</button></header><ul class="recent">"#;
        for r in &s.recent {
            let more: Vec<String> = [r.site.clone(), ago(s.now, r.when), made(&r.about)].into_iter().filter(|t| !t.is_empty()).collect();
            o += &format!(r#"<li><button class="name" id="recent-{0}" data-do="recent:{0}"><b>{1}</b><small>{2}</small></button><button class="quiet square" id="recent-del-{0}" data-do="recent-del:{0}" aria-label="Forget {1}">{3}</button></li>"#, r.id, esc(&r.name), esc(&more.join(" \u{b7} ")), icon("trash"));
        }
        o += r#"</ul><p class="q">Kept on this device only.</p></section></div>"#;
    }
    if s.can_install && s.choice.install.is_empty() {
        o += &format!(r#"<section class="offer" aria-label="Install"><div><b>{}</b><p class="q">{} It stays this page, nothing else is loaded.</p></div><button class="wide" id="install" data-do="install">{}<span>Install</span></button><button class="quiet" id="install-no" data-do="install-no">Not now</button></section>"#,
            if s.browser == Browser::Android { "OneSlicer Lite on your home screen" } else { "Open downloads with a double click" },
            if s.browser == Browser::Android { "It starts from there like an app, also without a network. The button above opens your downloads." } else { "Installed as an app, OneSlicer Lite opens model files from your computer directly." }, icon("download"));
    }
    let now = s.choice.arrive.as_str();
    let one = |id: &str, name: &str| format!(r#"<label><input type="radio" name="arrive" id="arrive-{}" data-do="arrive:{id}"{}><span>{name}</span></label>"#, if id.is_empty() { "ask" } else { id }, if now == id { " checked" } else { "" });
    o += &format!(r#"<section aria-labelledby="h-arrive"><h2 id="h-arrive">When a model comes in</h2><div class="seg" role="radiogroup" aria-labelledby="h-arrive">{}{}{}</div></section>"#, one("", "Ask me"), one("print", "Get ready to print"), one("plate", "Put on the plate"));
    if let Some(b) = s.busy.as_ref().filter(|b| !b.is_empty()) { o += &format!(r#"<p class="busy">{}</p>"#, esc(b)); }
    o + "</div>"
}

/// "Your model is here": what is it for?
pub fn arrived(a: &Arrival) -> String {
    let name = match a.names.len() { 0 => String::new(), 1 => esc(&a.names[0]), n => format!("{} and {} more", esc(&a.names[0]), n - 1) };
    format!(r#"<p class="ask"><b>{name}</b>{}{}</p><div class="for"><button class="main" id="for-print" data-do="for:print">Get ready to print</button><p class="q">Arranges and slices it, then shows what is left to do.</p>
<button class="wide" id="for-plate" data-do="for:plate">Put on the plate</button><p class="q">Adds it to what is there, and you do the rest.</p>
<label class="check"><span>Always do this. You can change it on the Models page.</span><span class="tick"><input type="checkbox" id="always"></span></label></div>"#, if a.site.is_empty() { String::new() } else { format!("<br>From {}", esc(&a.site)) }, if made(&a.about).is_empty() { String::new() } else { format!("<br>Made {}", esc(&made(&a.about))) })
}

pub fn title(q: &Quick) -> &'static str {
    match q.step { Step::Ready => "Ready to print", Step::Stopped => "Not ready to print", _ => "Getting it ready" }
}

/// How far it is, what to know, and what is left to do.
pub fn quick(s: &State, q: &Quick) -> String {
    let mut o = format!(r#"<div class="for" role="status"><p class="q">{}</p>"#, esc(&q.name));
    let busy = |what: &str, percent: Option<f64>| format!(r#"<p>{what}</p><progress max="100"{} aria-label="{what}"></progress>"#, percent.map_or(String::new(), |p| format!(r#" value="{p:.0}""#)));
    match q.step {
        Step::Opening => o += &busy("Putting it on the plate", None),
        Step::Slicing => o += &busy("Slicing", s.slicing),
        _ => {}
    }
    if q.step == Step::Ready {
        let f = |k: &str| s.result[k].as_f64().unwrap_or(0.);
        o += &format!(r#"<p class="big">{}</p><p>{} {}, {} layers</p>"#, clock(f("time")), number(f("weight"), 1), crate::view::beside("g", s, || crate::units::ounces(f("weight"))), number(f("layers"), 0));
    }
    for n in &q.notes {
        let t = |k: &str| esc(&crate::words::measured(n[k].as_str().unwrap_or(""), s.unit()));
        o += &format!(r#"<div class="say {}"><b>{}</b>{}{}</div>"#, match n["tone"].as_str() { Some("stop") => "bad", Some("warn") => "warn", _ => "info" }, t("text"), if t("hint").is_empty() { String::new() } else { format!("<p>{}</p>", t("hint")) },
            if n["fix"] == "supports" && q.step == Step::Ready { r#"<button class="wide" id="quick-supports" data-do="quick-supports">Add supports and slice again</button>"# } else { "" });
    }
    match q.step {
        Step::Ready => {
            let left: &[&str] = if s.bambu() { &["Save the print file to the microSD card of the printer.", "Put the card into the printer and choose the file there, under Print Files."] }
                else { &["Save the print file to the card or stick your printer reads, or upload it on the printer's own page.", "Choose it on the printer."] };
            o += &format!(r#"<h3>What is left to do</h3><ol>{}</ol><button class="{}" id="quick-save" data-do="quick-save">{}<span>Save print file</span></button><button class="{}" id="quick-print" data-do="quick-print">{}<span>Print over the network</span></button>{}<div class="two"><button class="wide" id="quick-look" data-do="close">Look at the preview</button><button class="wide" id="quick-plate" data-do="quick-plate">Change something</button></div>"#, left.iter().map(|l| format!("<li>{l}</li>")).collect::<String>(), if s.net.known.is_some() { "wide" } else { "main" }, icon("save"), if s.net.known.is_some() { "main" } else { "wide" }, icon("printer"), if s.phone && s.can_share { format!(r#"<button class="wide" id="quick-share" data-do="share">{}<span>Share</span></button>"#, icon("share")) } else { String::new() });
        }
        Step::Stopped => o += r#"<button class="main" id="quick-plate" data-do="quick-plate">Show it on the plate</button>"#,
        Step::Slicing => o += r#"<button class="wide" id="quick-stop" data-do="quick-stop">Cancel</button>"#,
        Step::Opening => {}
    }
    o + "</div>"
}

/// The facts for `modelsites::notes`. `check` is the engine's look at the plate, `new` the parts that came in: one that is too tall or too wide
/// belongs to no plate at all, so it is not among those of the check.
pub fn facts(s: &State, q: &Quick, new: &[Value], state: &str, error: &str) -> Value {
    let mut parts = s.check["parts"].as_array().cloned().unwrap_or_default();
    for p in new {
        let on = p["instances"].as_array().is_some_and(|l| l.iter().any(|i| i["plate"].as_i64().unwrap_or(-1) >= 0 && i["outside"] != true));
        if !on && !parts.iter().any(|x| x["name"] == p["name"]) { parts.push(json!({"name": p["name"], "height": p["size"][2], "outside": true})); }
    }
    json!({"parts": parts, "height": s.check["height"], "printer": s.choice.model, "supports": s.supports(), "state": state, "error": error,
        "warnings": s.result["warnings"], "made_for": q.made_for, "own_file": q.made_for.is_empty(), "plates": q.plates, "plate": s.plate()})
}
pub fn say(facts: &Value) -> Vec<Value> {
    notes::notes(facts).as_array().cloned().unwrap_or_default()
}

/// The models in a ZIP file: which of them?
pub fn zip(name: &str, list: &[(String, bool)], others: usize) -> String {
    let n = list.iter().filter(|x| x.1).count();
    let mut o = format!(r#"<p class="q">{}</p><label class="check all"><span>All of them ({})</span><span class="tick"><input type="checkbox" id="zip-all" data-do="zip-all"{}></span></label><div id="hits"><ul>"#, esc(name), list.len(), if n == list.len() { " checked" } else { "" });
    for (i, (path, on)) in list.iter().enumerate() {
        let (folder, file) = path.rsplit_once('/').unwrap_or(("", path));
        o += &format!(r#"<li><label class="check"><span>{}{}</span><span class="tick"><input type="checkbox" id="zip-{i}" data-do="zip:{i}"{}></span></label></li>"#, esc(file), if folder.is_empty() { String::new() } else { format!("<small>{}</small>", esc(folder)) }, if *on { " checked" } else { "" });
    }
    o += "</ul></div>";
    if others > 0 { o += &format!(r#"<p class="q">{others} more {} of a kind that this page cannot open, like SVG.</p>"#, if others == 1 { "is" } else { "are" }); }
    o + &format!(r#"<p class="answers"><button id="zip-go" data-do="zip-go"{}>{}</button><button id="zip-no" data-do="close">Cancel</button></p>"#, if n == 0 { " disabled" } else { "" }, match n { 0 | 1 => "Open it".to_string(), n => format!("Open {n} models") })
}

pub fn dialog(s: &State) -> Option<(&'static str, String)> {
    match &s.dialog {
        Some(Dialog::Arrived(a)) => Some(("Your model is here", arrived(a))),
        Some(Dialog::Zip(name, list, others)) => Some(("Models in this file", zip(name, list, *others))),
        Some(Dialog::Quick) => s.quick.as_ref().map(|q| (title(q), quick(s, q))),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::sample;
    use crate::view::tests::sound;

    #[test]
    fn links() {
        assert_eq!(way("https://www.printables.com/model/12-box"), Way::Open("https://www.printables.com/model/12-box".into()));
        assert_eq!(way(" thangs.com/m/5 "), Way::Open("https://thangs.com/m/5".into()));
        assert_eq!(way("www.thingiverse.com/thing:763622"), Way::Open("https://www.thingiverse.com/thing:763622".into()));
        assert_eq!(way("http://www.thingiverse.com/thing:763622"), Way::Open("https://www.thingiverse.com/thing:763622".into()));
        assert_eq!(way("https://files.printables.com/media/a%20box.stl?x=1"), Way::Fetch("https://files.printables.com/media/a%20box.stl?x=1".into(), "a box.stl".into()));
        assert_eq!(way("prusaslicer://open?file=https%3A%2F%2Ffiles.printables.com%2Fb.3mf"), Way::Fetch("https://files.printables.com/b.3mf".into(), "b.3mf".into()));
        for bad in ["", "x", "https://evil.example/a.stl", "https://printables.com.evil.example/a.stl", "javascript:alert(1)", "orcaslicer://open?file=https://evil.example/a.stl", "data:text/html,x", "file:///etc/passwd"] {
            assert!(matches!(way(bad), Way::Say(_)), "{bad}: {:?}", way(bad));
        }
        assert!(matches!(way("https://www.printables.com/slice/1"), Way::Say(t) if t.contains("own slicer")));
        assert_eq!((site_of("https://files.printables.com/x"), site_of("https://a.example/")), ("Printables", ""));
    }

    #[test]
    fn browsers() {
        let of = |a: &str, t: bool| Browser::of(a, t);
        assert_eq!(of("Mozilla/5.0 (X11; CrOS x86_64 14541.0.0) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/139.0.0.0 Safari/537.36", true), Browser::Chrome);
        assert_eq!(of("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/139.0.0.0 Safari/537.36 Edg/139.0.0.0", false), Browser::Edge);
        assert_eq!(of("Mozilla/5.0 (X11; Linux x86_64; rv:142.0) Gecko/20100101 Firefox/142.0", false), Browser::Firefox);
        assert_eq!(of("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.5 Safari/605.1.15", false), Browser::Safari);
        assert_eq!(of("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.5 Safari/605.1.15", true), Browser::Apple);
        assert_eq!(of("Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/139.0.0.0 Mobile Safari/537.36", true), Browser::Android);
    }

    #[test]
    fn the_page_is_sound() {
        let mut s = sample();
        s.tab = Tab::Models;
        for (words, install) in [("", false), ("vase \"<b>\"", true)] {
            s.words = words.into();
            s.can_install = install;
            for b in [Browser::Chrome, Browser::Android, Browser::Apple] { s.browser = b; let h = page(&s); sound(&h); assert_eq!(h.contains("Install"), install); assert_eq!(h.matches("data-do=\"site:").count(), 5); }
        }
        let h = page(&s);
        assert!(h.contains("https://thangs.com/search/vase%20%22%3Cb%3E%22?scope=all") && h.contains("your words are copied") && !h.contains("<b>\""), "{h}");
        s.choice.install = "no".into();
        assert!(!page(&s).contains("Install"));
        s.tab = Tab::Prepare;
        assert_eq!(page(&s), "");
    }

    #[test]
    fn what_is_said_about_a_print() {
        let mut s = sample();
        s.choice.model = "Bambu Lab A1".into();
        s.check = json!({"parts": [], "height": 256.0});
        let tall = json!({"name": "Mast", "size": [20.0, 20.0, 300.0], "instances": [{"plate": -1}]});
        let mut q = Quick { name: "mast.stl".into(), step: Step::Stopped, made_for: "Creality K1C".into(), ..Default::default() };
        q.notes = say(&facts(&s, &q, &[tall], "", ""));
        let h = quick(&s, &q);
        sound(&h);
        assert!(h.contains("It does not fit: too tall for Bambu Lab A1.") && h.contains("Show it on the plate"), "{h}");
        s.check["parts"] = json!([{"name": "Arm", "foot": 400.0, "hangs": 220.0, "from": 12.4, "height": 20.0, "outside": false}]);
        q.step = Step::Ready;
        q.notes = say(&facts(&s, &q, &[], "done", ""));
        let h = quick(&s, &q);
        sound(&h);
        assert!(h.contains("Add supports and slice again") && h.contains("The file was made for Creality K1C.") && h.contains("What is left to do"), "{h}");
        for step in [Step::Opening, Step::Slicing] { q.step = step; sound(&quick(&s, &q)); }
        let l = [("a/b/<x>.stl".to_string(), true), ("y.3mf".into(), false)];
        let h = zip("pack.zip", &l, 2);
        sound(&h);
        assert!(h.contains("Open it") && h.contains("2 more are of a kind") && h.contains("<small>a/b</small>"), "{h}");
        sound(&arrived(&Arrival { names: vec!["<b>.stl".into(), "b".into()], site: "Thangs".into(), about: About { by: "<i>".into(), ..Default::default() } }));
    }

    #[test]
    fn recent_ones() {
        let r = |id, name: &str, size| Recent { id, name: name.into(), size, ..Default::default() };
        let mut l = vec![];
        for i in 0..25 { let gone = remember(&mut l, r(i, &format!("{i}.stl"), 1e6)); assert_eq!(gone, if i < 20 { vec![] } else { vec![i - 20] }); }
        assert_eq!((l.len(), l[0].id), (20, 24));
        assert_eq!(remember(&mut l, r(99, "10.stl", 1e6)), [10]);
        assert_eq!((l.len(), l[0].id), (20, 99));
        let gone = remember(&mut l, r(100, "large.stl", 295e6));
        assert_eq!((l.len(), gone.len()), (6, 15));
        remember(&mut l, r(101, "too large.stl", 900e6));
        assert_eq!(l.len(), 1);
        let mut s = sample();
        s.tab = Tab::Models;
        s.now = 1e12;
        s.recent = vec![Recent { when: 1e12 - 3e5, site: "Thangs".into(), about: About { by: "Ann".into(), license: "BY <4>".into() }, ..r(7, "<b>.stl", 5.) }];
        let h = page(&s);
        sound(&h);
        assert!(h.contains("Thangs \u{b7} 5 min ago \u{b7} by Ann, license BY &lt;4&gt;"), "{h}");
    }
}
