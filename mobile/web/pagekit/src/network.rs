//! "Print": over the network, through a print station (`station`, the engine's src/station): OneSlicer on a tablet, phone or computer in the
//! same network takes the file from this page and gives it to the printer. A page cannot talk to most printers itself; Klipper and OctoPrint
//! let it in when their owner allows it. Here is what is shown; `page` has the connection. Nothing is contacted before the person presses
//! something that says so.
use crate::{
    APP,
    draw::icon,
    models::Browser,
    place::Place,
    state::State,
    words::{clock, escape as esc, megabytes, number, short_preset},
};
use station::wire::{BROWSERS, Filament, Job, Printer, Slot, Stage, Trouble, fits, propose};
use std::fmt::Write;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Link {
    /// nothing was contacted
    #[default]
    Off,
    Pairing,
    Opening,
    Open,
}
/// Who takes the file: a print station, or the printer itself (Klipper, OctoPrint).
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Way {
    #[default]
    Station,
    Direct,
    /// a USB cable at this computer
    Cable,
}

/// The print file that was made for this print, and what it needs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Made {
    pub name: String,
    pub bytes: f64,
    pub project: bool,
    /// the slice and the plate it is of
    pub mark: String,
    pub plate: usize,
    /// every filament of the project, and whether this plate has it
    pub filaments: Vec<Filament>,
    pub used: Vec<bool>,
}

#[derive(Clone, Debug, Default)]
pub struct Net {
    pub way: Way,
    /// the name of the station or printer this browser knows
    pub known: Option<String>,
    pub link: Link,
    /// the browser said no: only the person can change that
    pub denied: bool,
    /// this browser can do it, as far as that is known; and it is tried although it is not
    pub able: bool,
    pub anyway: bool,
    pub address: String,
    pub code: String,
    /// OctoPrint's key
    pub key: String,
    /// the address of a known station is being changed
    pub moving: bool,
    pub trouble: Option<Trouble>,
    /// which of the page's addresses this is
    pub place: Place,
    pub printers: Vec<Printer>,
    /// temperatures of a printer on the cable; and whether the browser can use one
    pub heats: Option<Vec<(String, f64, f64)>>,
    pub wired: bool,
    pub largest: u64,
    /// the chosen printer, and for each filament its slot
    pub printer: String,
    pub slots: Vec<Option<String>>,
    /// the person wants no leveling before the print; without a word it is done, as the printers do it themselves
    pub unlevel: bool,
    pub timelapse: bool,
    /// it was sliced for another model, and that is fine
    pub other: bool,
    pub made: Option<Made>,
    /// "Is the plate empty?" is asked, "Stop the print?", "Forget this station?"
    pub asking: bool,
    pub stopping: bool,
    pub forgetting: bool,
    pub job: Option<Job>,
    /// bytes the station has
    pub taken: f64,
    /// what waits on the station, when it keeps a queue; one of them is about to start; the time here
    pub queue: Option<station::wire::Queue>,
    pub starting: Option<crate::queueing::Starting>,
    pub here: crate::queueing::Here,
    /// "Bed level" is open
    pub bed: Option<crate::mesh_box::Bed>,
    /// "Skip a part" is open
    pub skip: Option<crate::skipping::Skipping>,
}

/// Chrome and Edge from this version on let a page use devices in the network, after asking the person.
const CHROME: u32 = 147;
pub fn able(browser: Browser, agent: &str) -> bool {
    let version = agent.split("Chrome/").nth(1).and_then(|v| v.split('.').next()?.parse::<u32>().ok());
    matches!(browser, Browser::Chrome | Browser::Edge | Browser::Android) && version.is_some_and(|v| v >= CHROME)
}
/// What the station calls this browser: "Chrome on Windows".
pub fn label(browser: Browser, agent: &str) -> String {
    let what = match browser { Browser::Edge => "Edge", Browser::Firefox => "Firefox", Browser::Safari | Browser::Apple => "Safari", _ => "Chrome" };
    let on = [("CrOS", "a Chromebook"), ("Android", "Android"), ("Windows", "Windows"), ("iPhone", "an iPhone"), ("iPad", "an iPad"), ("Mac", "a Mac"), ("Linux", "Linux")].iter().find(|x| agent.contains(x.0)).map_or("a computer", |x| x.1);
    format!("{what} on {on}")
}

/// The numbers (from 0) of the filaments a print file needs: out of the head of a G-code file ("; filament: 1,3"), or out of the
/// Metadata/slice_info.config of a project (<filament id="1" …).
pub fn filaments_in(text: &str) -> Vec<usize> {
    let from = |t: &str| t.trim().parse::<usize>().ok().filter(|n| *n > 0).map(|n| n - 1);
    let mut l: Vec<usize> = if let Some(line) = text.lines().find_map(|l| l.strip_prefix("; filament: ")) { line.split([',', ';']).filter_map(from).collect() }
        else { text.split("<filament ").skip(1).filter_map(|t| from(t.split('>').next()?.split("id=\"").nth(1)?.split('"').next()?)).collect() };
    l.sort();
    l.dedup();
    l
}

impl Net {
    pub fn chosen(&self) -> Option<&Printer> {
        self.printers.iter().find(|p| p.id == self.printer)
    }
    /// The printer that is offered first: the one of last time, else the only one, else the first that is of the sliced model.
    pub fn choose(&mut self, last: &str, model: &str) {
        if self.chosen().is_some() { return }
        let l = &self.printers;
        let first = l.iter().find(|p| p.id == last).or(if l.len() == 1 { l.first() } else { None }).or_else(|| l.iter().find(|p| !p.model.is_empty() && fits(model, &p.model)));
        self.printer = first.map(|p| p.id.clone()).unwrap_or_default();
    }
    /// Slots for the filaments of the file: what was chosen and is still there stays, the rest is proposed.
    pub fn suggest(&mut self) {
        let (Some(p), Some(m)) = (self.chosen(), &self.made) else { return self.slots.clear() };
        if !can(p, "slots") { return self.slots = vec![None; m.filaments.len()] }
        let new = propose(&m.filaments, &m.used, &p.slots);
        let there = |s: &Option<String>| s.as_ref().is_some_and(|id| offered(p, &m.used).any(|x| x.id == *id));
        let old: Vec<Option<String>> = if self.slots.len() == new.len() { self.slots.clone() } else { vec![None; new.len()] };
        self.slots = old.into_iter().zip(new).map(|(o, n)| if there(&o) { o } else { n }).collect();
    }
    /// Every filament the plate needs has a slot, or the printer has none to choose from.
    pub fn complete(&self) -> bool {
        let (Some(p), Some(m)) = (self.chosen(), &self.made) else { return false };
        !can(p, "slots") || m.used.iter().enumerate().all(|(i, used)| !used || self.slots.get(i).is_some_and(Option::is_some))
    }
    /// the job is on its way
    pub fn running(&self) -> bool {
        self.job.as_ref().is_some_and(|j| !j.stage.is_end())
    }
    fn name(&self) -> String {
        esc(self.known.as_deref().unwrap_or("the station"))
    }
}
pub fn can(p: &Printer, what: &str) -> bool {
    p.can.iter().any(|c| c == what)
}
pub fn called(p: &Printer) -> String {
    esc(if p.name.is_empty() { &p.model } else { &p.name })
}
/// the model in front of the state, where the printer's name doesn't tell it
fn model(p: &Printer) -> String {
    if p.model.is_empty() || p.name.is_empty() || p.name.to_lowercase().contains(&p.model.to_lowercase()) { String::new() } else { format!("{}, ", esc(&p.model)) }
}
/// the slots a filament may come from: those with something in them; the spool holder feeds only a print with one filament
fn offered<'a>(p: &'a Printer, used: &[bool]) -> impl Iterator<Item = &'a Slot> {
    let one = used.iter().filter(|u| **u).count() == 1;
    p.slots.iter().filter(move |s| s.filled != Some(false) && (!s.external || one))
}

fn state_words(p: &Printer) -> String {
    if !p.online { return "Not reachable".into() }
    let t = match p.state.as_str() {
        "idle" | "unknown" => "Ready",
        "finished" => "Finished the last print",
        "stopped" => "Stopped the last print",
        "failed" => "The last print failed",
        "preparing" => "Gets ready",
        "printing" => "Printing",
        "pausing" => "Pausing",
        "paused" => "Paused",
        "resuming" => "Goes on",
        "stopping" => "Stops",
        "attention" => "Needs you",
        _ => "Busy",
    };
    if p.stage.is_empty() { t.into() } else { format!("{t}: {}", p.stage) }
}

fn button(kind: &str, id: &str, does: &str, name: &str) -> String {
    format!(r#"<button class="{kind}" id="net-{id}" data-do="net:{does}">{name}</button>"#)
}
fn trouble(t: Option<&Trouble>) -> String {
    t.map_or(String::new(), |t| format!(r#"<div class="say bad" role="alert"><b>{}</b>{}</div>"#, esc(&t.text), match t.hint.lines().count() { 0 => String::new(), 1 => format!("<p>{}</p>", esc(&t.hint)), _ => format!("<ul>{}</ul>", t.hint.lines().map(|l| format!("<li>{}</li>", esc(l))).collect::<String>()) }))
}
/// No answer from a printer that was asked for the first time. The browser doesn't tell a page why: a page with threads may not even see that there
/// is something which only refuses foreign pages. So everything it can be is said, with what to do.
pub fn silent(t: Trouble, page: &str) -> Trouble {
    use station::direct::Sort;
    if !["unreachable", "not_allowed"].contains(&t.kind.as_str()) { return t }
    let ways = Sort::ALL.map(|s| format!("{}: {}", if s == Sort::Klipper { "Klipper" } else { "OctoPrint" }, s.how_to_allow(page)));
    Trouble::new(&t.kind, "The printer gave this page no answer.", ["The address may be wrong, or the printer is off or in another network.", "Or it does not let this page in yet. Its owner allows it once:", &ways[0], &ways[1]].join("\n"))
}
/// No station answered at the page's main address. One from before 0.15 only lets in the first address, and a browser doesn't tell a page whether nobody
/// is there or somebody refuses. So both are said.
pub fn older(t: Trouble, place: Place) -> Trouble {
    if place != Place::New || t.kind != "unreachable" { return t }
    Trouble::new(&t.kind, t.text, [t.hint.as_str(), &format!("Or the {APP} there is older than 0.15 and doesn't know this address of the page yet. Update it, or use the page at its old address.")].join("\n"))
}
/// The way there, with what is typed already.
fn elsewhere(n: &Net) -> String {
    if n.place != Place::New || n.trouble.as_ref().is_none_or(|t| t.kind != "unreachable") { return String::new() }
    let link = station::wire::invitation(crate::place::OLD, n.address.trim(), &n.code.chars().filter(char::is_ascii_digit).collect::<String>());
    format!(r#"<p><a class="wide" id="net-older" href="{}" target="_blank" rel="noopener">Open the page at its old address</a></p><p class="q">It opens empty. Save your project here first, and open it there.</p>"#, esc(&link))
}
fn card() -> String {
    button("wide", "save", "save", "Save the print file instead")
}
fn field(id: &str, name: &str, value: &str, more: &str) -> String {
    format!(r#"<label class="line">{name}<input id="net-{id}" data-do="net-{id}" value="{}" autocomplete="off" autocapitalize="off" spellcheck="false" {more}></label>"#, esc(value))
}
fn tick(what: &str, name: &str, on: bool) -> String {
    format!(r#"<label class="check"><span>{name}</span><span class="tick"><input type="checkbox" id="net-{what}" data-do="net-{what}"{}></span></label>"#, if on { " checked" } else { "" })
}

/// The box "Print".
pub fn dialog(s: &State) -> (&'static str, String) {
    let n = &s.net;
    if n.job.is_some() { return ("Print", job(s)) }
    match n.link {
        Link::Pairing | Link::Opening => ("Print", format!(r#"<div class="for" role="status"><p>{}</p><progress aria-label="Connecting"></progress><p class="q">If the browser asks whether this page may use devices in your network, allow it. It is needed for this.</p>{}</div>"#, if n.link == Link::Pairing { "Connecting".to_string() } else { format!("Connecting to {}", n.name()) }, button("wide", "cancel", "cancel", "Cancel"))),
        Link::Open if n.bed.is_some() => ("Bed level", crate::mesh_box::shown(n.bed.as_ref().unwrap())),
        Link::Open if n.skip.is_some() => ("Skip a part", crate::skipping::shown(n)),
        Link::Open if n.starting.is_some() => ("Out of the queue", crate::queueing::start(n)),
        Link::Open if n.asking => ("Is the plate empty?", empty(s)),
        Link::Open => ("Print", choose(s)),
        Link::Off if n.denied => ("Print", denied()),
        Link::Off if n.known.is_some() => ("Print", again(n)),
        Link::Off if !n.able && !n.anyway => ("Print over the network", format!(r#"<div class="for"><p>This browser does not let a web page use devices in your network.</p><p class="q">{BROWSERS}</p><p class="q">Saving the print file and carrying it to the printer works everywhere.</p>{}{}</div>"#, button("main", "save", "save", "Save the print file"), button("wide", "anyway", "anyway", "Try it all the same"))),
        Link::Off => (if n.way == Way::Cable { "Print over a USB cable" } else { "Print over the network" }, first(n)),
    }
}

/// Nothing is known yet: through a station, or straight to a printer that lets a page in.
fn first(n: &Net) -> String {
    let way = |id: &str, w: Way, name: &str| format!(r#"<label><input type="radio" name="net-way" id="net-way-{id}" data-do="net-way:{id}"{}><span>{name}</span></label>"#, if n.way == w { " checked" } else { "" });
    let mut o = format!(r#"<div class="for"><div class="seg" role="radiogroup" aria-label="How">{}{}{}</div>{}"#, way("station", Way::Station, "Through a print station"), way("direct", Way::Direct, "Directly"), way("cable", Way::Cable, "USB cable"), trouble(n.trouble.as_ref()));
    if n.way == Way::Cable { return o + &crate::cable::first(n.wired) + &if n.wired { button("main", "pair", "pair", "Connect") } else { String::new() } + &card() + "</div>" }
    o += &if n.way == Way::Station {
        format!(r#"<p>For Bambu Lab, Creality and Klipper. OneSlicer on another device in your network takes the print file from this page and prints it, because Bambu Lab and Creality printers do not talk to web pages.</p>
<ol><li>On the tablet, phone or computer beside the printer open OneSlicer, and in its menu <b>Print from the web page</b>.</li><li>Switch on <b>Print station</b> and tap <b>Connect the web page</b>.</li><li>Type here what it shows.</li></ol>{}{}"#,
            field("address", "Address", &n.address, r#"inputmode="url" placeholder="192.168.1.20""#), field("code", "Code", &n.code, r#"inputmode="numeric" placeholder="6 digits" maxlength="9""#)) + &elsewhere(n)
    } else {
        format!(r#"<p>For Klipper and OctoPrint. Their owner has to allow this page once; if that is missing, the exact steps are shown.</p>{}{}"#,
            field("address", "Address of the printer", &n.address, r#"inputmode="url" placeholder="192.168.1.30""#), field("key", "API key, for OctoPrint", &n.key, r#"placeholder="Settings, Application Keys""#))
    };
    o + &format!(r#"<p class="q">The browser asks once whether this page may use devices in your network. The print file goes only to {}. {BROWSERS}</p>{}{}</div>"#, if n.way == Way::Station { "that station and from there to the printer you choose" } else { "that printer" }, button("main", "pair", "pair", "Connect"), card())
}
/// The browser said no. That is no fault, and there is another way.
fn denied() -> String {
    format!(r#"<div class="for"><p>This page may not use devices in your network. The browser was told so, by you or by whoever manages this device.</p><ol><li>Press the sign before the page's address.</li><li>Allow <b>Local network</b>, then try again.</li></ol><p class="q">If it cannot be changed there, an administrator has switched it off. Then the card or stick stays the way.</p>{}{}</div>"#, button("main", "retry", "retry", "Try again"), card())
}
/// Known, but not connected now.
fn again(n: &Net) -> String {
    let unknown = n.trouble.as_ref().is_some_and(|t| t.kind == "unknown");
    let mut o = format!(r#"<div class="for">{}"#, trouble(n.trouble.as_ref()));
    if n.moving { return o + &field("address", "New address", &n.address, r#"inputmode="url" placeholder="192.168.1.20""#) + r#"<p class="q">Routers give out new addresses now and then. The connection stays good.</p>"# + &button("main", "moved", "moved", "Connect") + &button("wide", "stay", "stay", "Cancel") + "</div>" }
    if !unknown { o += &button("main", "open", "open", &format!("Connect to {}", n.name())); o += &button("wide", "move", "move", "Change address"); }
    o + &button("wide", "new", "new", if unknown { "Connect it again" } else { "Use another one" }) + &card() + "</div>"
}

fn choose(s: &State) -> String {
    let n = &s.net;
    let mut o = format!(r#"<div class="for">{}{}"#, trouble(n.trouble.as_ref()), crate::stock_box::note(s));
    if n.printers.is_empty() { o += r#"<p>The station has no printer yet. Add one there, under Device.</p>"#; }
    else if n.way == Way::Station || n.printers.len() > 1 {
        o += r#"<div class="printers" role="radiogroup" aria-label="Printer">"#;
        for (i, p) in n.printers.iter().enumerate() {
            let more = match &p.job { Some(j) if !p.is_free() => format!("{}{}", j.percent.map_or(String::new(), |v| format!(", {v:.0} %")), left(j.left)), _ => String::new() };
            let _ = write!(o, r#"<label class="card"><input type="radio" name="net-printer" id="net-printer-{i}" data-do="net-printer:{i}"{}>{}<span><b>{}</b><small>{}{}{}</small></span></label>"#, if p.id == n.printer { " checked" } else { "" }, icon("printer"), called(p), model(p), esc(&state_words(p)), more);
        }
        o += "</div>";
    } else { let p = &n.printers[0]; let _ = write!(o, r#"<p><b>{}</b><br><small>{}{}</small></p>"#, called(p), model(p), esc(&state_words(p))); }
    for t in n.chosen().into_iter().flat_map(|p| &p.trouble) { let _ = write!(o, r#"<div class="say warn"><p>{}</p></div>"#, esc(t)); }
    match n.chosen() {
        Some(p) if p.mine && p.online && !p.is_free() => {
            o += &own(p, n.stopping);
            if n.way == Way::Cable { let _ = write!(o, r#"<p class="q">{}</p>"#, crate::cable::STAY); }
        }
        Some(p) if s.sliced() => o += &order(s, p),
        None if s.sliced() => {}
        _ => o += r#"<p class="q">Slice a plate, then print it from here.</p>"#,
    }
    if n.chosen().is_some_and(|p| p.online && can(p, "mesh")) { o += &button("wide", "bed", "bed", "Bed level"); }
    o += &crate::queueing::shown(n);
    if n.way == Way::Cable {
        let end = if n.chosen().is_some_and(|p| p.mine) { String::new() } else { button("quiet", "new", "new", "Disconnect") };
        return o + &crate::cable::by_hand(n) + &format!(r#"<p class="via"><small>On the USB cable</small>{end}</p></div>"#)
    }
    let name = n.name();
    o + &if n.forgetting { format!(r#"<p>Forget {name}? This browser cannot print there until it is connected again.</p><div class="two">{}{}</div></div>"#, button("wide", "forget-yes", "forget-yes", "Forget it"), button("wide", "forget-no", "forget-no", "Keep it")) }
        else { format!(r#"<p class="via"><small>{} {name}</small>{}</p></div>"#, if n.way == Way::Station { "Through" } else { "Connected to" }, button("quiet", "forget", "forget", "Forget")) }
}
fn left(s: Option<u64>) -> String {
    s.filter(|l| *l > 0).map_or(String::new(), |l| format!(", {} left", clock(l as f64)))
}

/// Which filament comes from which slot; `name`: whose fields these are.
pub fn feeds(p: &Printer, filaments: &[Filament], used: &[bool], slots: &[Option<String>], name: &str) -> String {
    let mut o = String::from(r#"<ul class="feeds">"#);
    for (i, f) in filaments.iter().enumerate().filter(|(i, _)| used.get(*i) == Some(&true)) {
        let now = slots.get(i).cloned().flatten();
        let slot = now.as_ref().and_then(|id| p.slots.iter().find(|x| x.id == *id));
        let held = slot.map(|x| x.material.to_uppercase()).unwrap_or_default();
        let warn = if slot.is_none() { "Choose a slot" } else if !held.is_empty() && !held.contains(&f.material.to_uppercase()) { "Another material than it was sliced for" } else { "" };
        let _ = write!(o, r#"<li><i style="background:{}"></i><label for="{name}-{i}"><b>{}</b>{}</label><i style="background:{}"></i><select id="{name}-{i}" data-do="{name}:{i}"><option value="">Choose</option>"#, color(&f.color), esc(&f.material), if warn.is_empty() { format!("<small>Filament {}</small>", i + 1) } else { format!(r#"<small class="warns">{warn}</small>"#) }, slot.map_or("transparent".into(), |x| color(&x.color)));
        for x in offered(p, used) {
            let what = if x.name.is_empty() { x.material.clone() } else { short_preset(&x.name).to_string() };
            let _ = write!(o, r#"<option value="{}"{}>{}{}</option>"#, esc(&x.id), if now.as_deref() == Some(&x.id) { " selected" } else { "" }, esc(if x.external { "Spool holder" } else { &x.label }), if what.is_empty() { String::new() } else { format!(": {}", esc(&what)) });
        }
        o += "</select></li>";
    }
    o + "</ul>"
}
/// Which filament comes from which slot, and off it goes.
fn order(s: &State, p: &Printer) -> String {
    let n = &s.net;
    let mut o = String::new();
    let Some(m) = &n.made else { return r#"<p class="q" aria-busy="true">Making the print file</p>"#.into() };
    if n.largest > 0 && m.bytes > n.largest as f64 { return format!(r#"<div class="say bad"><b>The print file is too large for the station</b><p>It has {}, the station takes {}.</p></div>{}"#, megabytes(m.bytes), megabytes(n.largest as f64), card()) }
    let other = !fits(&s.choice.model, &p.model);
    if other {
        let _ = write!(o, r#"<div class="say warn"><b>Sliced for another printer</b><p>This plate is for {}, the printer is a {}. The size of the plate and the way it starts can be wrong.</p></div>{}"#, esc(&s.choice.model), esc(&p.model), tick("other", "Print it all the same", n.other));
    } else if p.model.is_empty() { let _ = write!(o, r#"<p class="q">This printer does not say what it is. The plate was sliced for {}.</p>"#, esc(&s.choice.model)); }
    if can(p, "slots") { o += &feeds(p, &m.filaments, &m.used, &n.slots, "net-slot"); }
    if can(p, "level_bed") { o += &tick("level", "Level the plate first", !n.unlevel); }
    if can(p, "timelapse") { o += &tick("timelapse", "Record a time-lapse video", n.timelapse); }
    let f = |k: &str| s.result[k].as_f64().unwrap_or(0.);
    let fine = !other || n.other;
    let ready = p.is_free() && n.complete() && fine && can(p, "start");
    if p.online && !p.is_free() { o += r#"<p class="q">The printer is busy with another print. This file can go there now and be started later.</p>"#; }
    let off = |yes: bool| if yes { "" } else { " disabled" };
    o + &format!(r#"<p class="q">{}, {}, {} g</p><button class="main" id="net-print" data-do="net:ask"{}>{}<span>Print</span></button>"#, esc(&m.name), clock(f("time")), number(f("weight"), 1), off(ready), icon("printer")) + &if n.way == Way::Cable { String::new() } else { format!(r#"<button class="wide" id="net-send" data-do="net:send"{}>Only send the file</button>"#, off(p.online && fine)) } + &if n.queue.is_some() { format!(r#"<button class="wide" id="net-wait" data-do="net:wait"{}>Add to queue</button>"#, off(fine)) } else { String::new() }
}
fn color(c: &str) -> String {
    if c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit()) { c.into() } else { "transparent".into() }
}

fn empty(s: &State) -> String {
    let n = &s.net;
    let spool = n.chosen().zip(n.made.as_ref()).map_or(String::new(), |(p, m)| crate::spoolman_box::says(s, p, s.presets["printer"]["model"].as_str().unwrap_or(""), &m.used));
    format!(r#"<div class="for"><p>Look at {}: the last print has to be off the plate, and the plate has to be in its place.</p>{spool}{}{}</div>"#, n.chosen().map_or("the printer".into(), called), button("main", "yes", "print", "Yes, print"), button("wide", "no", "not-yet", "Not yet"))
}

/// The running print of this browser: how far it is, pause and stop.
fn own(p: &Printer, stopping: bool) -> String {
    let j = p.job.clone().unwrap_or_default();
    let mut o = format!(r#"<div role="status"><p><b>{}</b></p><progress max="100"{} aria-label="Print"></progress><p class="q">{}{}{}</p></div>"#, esc(&j.name), j.percent.map_or(String::new(), |v| format!(r#" value="{v:.0}""#)), esc(&state_words(p)),
        match (j.layer, j.layers) { (Some(a), Some(b)) => format!(", layer {a} of {b}"), _ => String::new() }, left(j.left));
    if stopping { return o + &format!(r#"<p>Stop the print? It cannot go on after that.</p><div class="two">{}{}</div>"#, button("wide", "stop-yes", "stop-yes", "Stop it"), button("wide", "stop-no", "stop-no", "Let it go on")) }
    o += r#"<div class="two">"#;
    if can(p, "pause") { o += &if p.state == "paused" { button("wide", "resume", "resume", "Go on") } else { button("wide", "pause", "pause", "Pause") }; }
    if can(p, "stop") { o += &button("wide", "stop", "stop", "Stop"); }
    o + "</div>" + &crate::skipping::button(p)
}

fn job(s: &State) -> String {
    let n = &s.net;
    let Some(j) = &n.job else { return String::new() };
    let mut o = format!(r#"<div class="for" role="status"><p class="q">{}</p>"#, esc(&j.name));
    let sent = n.made.as_ref().map_or(0., |m| if m.bytes > 0. { (n.taken / m.bytes * 100.).min(100.) } else { 0. });
    let direct = n.way == Way::Direct;
    let (what, percent) = match j.stage {
        Stage::Taking => (if direct { "Sending it to the printer" } else { "Sending it to the station" }, Some(j.percent.unwrap_or(sent))),
        Stage::Checking => ("The station looks at the file", None),
        Stage::Asking => ("Tap Print on the station", None),
        Stage::Sending => ("Sending it to the printer", j.percent),
        Stage::Starting => ("Starting the print", None),
        Stage::Started => ("It prints", None),
        Stage::Stored => ("The file is on the printer", None),
        Stage::Queued => ("It waits in the queue", None),
        Stage::Canceled => ("Canceled", None),
        Stage::Failed => ("That did not work", None),
    };
    let _ = write!(o, r#"<p class="{}">{what}</p>"#, if j.stage.is_end() { "big" } else { "" });
    if !j.stage.is_end() { let _ = write!(o, r#"<progress max="100"{} aria-label="{what}"></progress>"#, percent.map_or(String::new(), |p| format!(r#" value="{p:.0}""#))); }
    if j.stage == Stage::Asking { o += r#"<p class="q">The first print of each browser is confirmed there, so that nobody else starts your printer.</p>"#; }
    o += &trouble(j.trouble.as_ref());
    o += &match j.stage {
        Stage::Started if n.way == Way::Cable => format!(r#"<p class="q">Stay with the printer for the first layers. {}</p>"#, crate::cable::STAY) + &button("main", "done", "done", "Show the print"),
        Stage::Started => r#"<p class="q">Stay with the printer for the first layers. This page is not needed any more.</p>"#.to_string() + &button("main", "done", "done", "Done"),
        Stage::Stored => r#"<p class="q">Choose it on the printer to start it.</p>"#.to_string() + &button("main", "done", "done", "Done"),
        Stage::Queued => r#"<p class="q">It stays there until somebody starts it, also when this page is closed.</p>"#.to_string() + &button("main", "done", "done", "Done"),
        Stage::Canceled => button("main", "back", "back", "Back"),
        Stage::Failed => button("main", "back", "back", "Back") + &card(),
        Stage::Starting => String::new(),
        _ => button("wide", "cancel-job", "cancel-job", "Cancel"),
    };
    o + "</div>"
}

/// What stands under "To the printer" in the preview.
pub fn section(s: &State) -> String {
    let how = match &s.net.known { Some(n) if s.net.way == Way::Station => format!("Through {}, in your own network.", esc(n)), Some(n) => format!("To {}, in your own network.", esc(n)), None => "Through OneSlicer on a tablet, phone or computer beside the printer, or straight to Klipper and OctoPrint.".into() };
    format!(r#"<button class="wide" id="net" data-do="net:start"{}>{}<span>Print over the network</span></button><p class="q">{how}</p>"#, if s.sliced() { "" } else { " disabled" }, icon("wifi"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::sample;
    use crate::view::tests::sound;
    use serde_json::json;

    fn printer(v: serde_json::Value) -> Printer {
        let mut p = json!({"id": "p1", "name": "Shed <b>", "model": "A1", "family": "bambu", "takes": "gcode.3mf", "online": true, "state": "idle", "can": ["start", "pause", "stop", "slots", "level_bed"],
            "slots": [{"id": "0", "label": "A1", "unit": "AMS lite", "material": "PLA", "color": "#112233", "filled": true}, {"id": "1", "label": "A2", "material": "PETG", "color": "#D32F2F", "filled": true}, {"id": "2", "label": "A3", "material": "PLA", "color": "#D32F2F", "filled": true}, {"id": "3", "label": "A4", "filled": false}, {"id": "ext", "label": "", "material": "PLA", "color": "#D32F2F", "external": true, "filled": true}]});
        for (k, x) in v.as_object().unwrap() { p[k] = x.clone(); }
        serde_json::from_value(p).unwrap()
    }
    fn open(p: Vec<Printer>) -> State {
        let mut s = sample();
        s.choice.model = "Bambu Lab A1".into();
        let f = |m: &str, c: &str| Filament { material: m.into(), color: c.into(), slot: None };
        s.net = Net { known: Some("Workshop <i>".into()), link: Link::Open, able: true, printers: p, largest: 1 << 30, made: Some(Made { name: "part.gcode.3mf".into(), bytes: 1e6, project: true, filaments: vec![f("PLA", "#D32F2F"), f("PLA", "#112233")], used: vec![true, false], ..Default::default() }), ..Default::default() };
        s.net.choose("", "Bambu Lab A1");
        s.net.suggest();
        s
    }

    #[test]
    fn no_answer_says_all_it_can_be() {
        let t = silent(Trouble::new("unreachable", "Nobody", "x"), "https://page.example");
        assert!(t.hint.contains("Add https://page.example to cors_domains") && t.hint.contains("OctoPrint: Switch on") && t.hint.lines().count() == 4);
        assert!(trouble(Some(&t)).contains("<li>Klipper: Add"));
        assert_eq!(silent(Trouble::new("key", "Key", "x"), "").text, "Key");
    }

    #[test]
    fn a_station_that_only_knows_the_old_address() {
        let nobody = || Trouble::new("unreachable", "No print station answered.", "Is it switched on?");
        let t = older(nobody(), Place::New);
        assert!(t.hint.starts_with("Is it switched on?\nOr the ") && t.hint.contains("older than 0.15"), "{}", t.hint);
        for p in [Place::Old, Place::Other] { assert_eq!(older(nobody(), p), nobody()); }
        assert_eq!(older(Trouble::new("code", "This is not the code.", "x"), Place::New).hint, "x");
        // the way there takes along what was typed
        let mut n = Net { place: Place::New, address: " 192.168.1.20:47801 ".into(), code: "012 345".into(), ..Net::default() };
        assert!(!first(&n).contains("net-older"), "nothing went wrong yet");
        n.trouble = Some(t);
        let h = first(&n);
        crate::view::tests::sound(&h);
        assert!(h.contains("<li>Or the ") && h.contains(&format!(r#"href="{}#station=192.168.1.20:47801&amp;code=012345" target="_blank" rel="noopener""#, crate::place::OLD)), "{h}");
        n.address = "\"><script>".into();
        crate::view::tests::sound(&first(&n));
        assert!(!first(&n).contains("<script>"));
        for (way, place) in [(Way::Direct, Place::New), (Way::Station, Place::Old), (Way::Station, Place::Other)] { (n.way, n.place) = (way, place); assert!(!first(&n).contains("net-older")); }
    }

    #[test]
    fn a_printer_says_what_it_is() {
        assert_eq!(model(&printer(json!({}))), "A1, ");
        for v in [json!({"name": "My a1 mini", "model": "A1 mini"}), json!({"name": "", "model": "A1"}), json!({"model": ""})] { assert_eq!(model(&printer(v)), ""); }
    }

    #[test]
    fn which_browsers() {
        let of = |v: u32| format!("Mozilla/5.0 (Windows NT 10.0) Chrome/{v}.0.0.0 Safari/537.36");
        assert!(able(Browser::Chrome, &of(147)) && able(Browser::Android, &of(159)) && !able(Browser::Chrome, &of(146)));
        assert!(!able(Browser::Firefox, "Firefox/150.0") && !able(Browser::Apple, "iPhone CriOS/159.0") && !able(Browser::Chrome, "Chrome/"));
        assert_eq!((label(Browser::Chrome, &of(150)).as_str(), label(Browser::Apple, "iPhone OS 26").as_str()), ("Chrome on Windows", "Safari on an iPhone"));
    }

    #[test]
    fn filaments_of_both_sorts_of_files() {
        assert_eq!(filaments_in("; HEADER_BLOCK_START\n; filament: 1,3\n"), [0, 2]);
        assert_eq!(filaments_in(r##"<plate><filament id="2" type="PLA"/><filament id="1" color="#fff"/><filament_maps/></plate>"##), [0, 1]);
        assert!(filaments_in("").is_empty() && filaments_in("; filament: x,0").is_empty());
    }

    #[test]
    fn every_box_is_sound_and_honest() {
        let mut s = sample();
        for (able, known, denied, moving) in [(false, false, false, false), (true, false, false, false), (true, true, false, false), (true, true, true, false), (true, true, false, true)] {
            for way in [Way::Station, Way::Direct] {
                s.net = Net { able, denied, moving, way, known: known.then(|| "Shed".into()), trouble: Some(Trouble::new("unreachable", "No <b>", "hint")), ..Default::default() };
                let (_, h) = dialog(&s);
                sound(&h);
                assert!(h.contains("net:save") || moving, "the card is always a way: {h}");
                if !known && !denied { assert!(h.contains(BROWSERS)); }
            }
        }
        for link in [Link::Pairing, Link::Opening] { s.net.link = link; sound(&dialog(&s).1); }
    }

    #[test]
    fn slots_are_proposed_and_can_be_changed() {
        let mut s = open(vec![printer(json!({}))]);
        assert_eq!(s.net.slots, [Some("2".into()), None], "the same material, the nearest color");
        let h = dialog(&s).1;
        sound(&h);
        assert!(h.contains("Spool holder: PLA") && !h.contains("A4") && h.contains("Shed &lt;b&gt;") && !h.contains("disabled") && h.matches("net-slot:").count() == 1, "{h}");
        // another choice stays when the printer tells its state again
        s.net.slots[0] = Some("1".into());
        s.net.suggest();
        assert_eq!(s.net.slots[0].as_deref(), Some("1"));
        assert!(dialog(&s).1.contains("Another material"));
        s.net.slots[0] = None;
        assert!(!s.net.complete() && dialog(&s).1.contains("Choose a slot") && dialog(&s).1.contains(r#"id="net-print" data-do="net:ask" disabled"#));
    }

    #[test]
    fn only_a_free_and_fitting_printer_prints() {
        let off = |s: &State| dialog(s).1.contains(r#"data-do="net:ask" disabled"#);
        let mut s = open(vec![printer(json!({"state": "printing"}))]);
        assert!(off(&s) && dialog(&s).1.contains("busy with another print"));
        s = open(vec![printer(json!({"online": false}))]);
        assert!(off(&s) && dialog(&s).1.contains("Not reachable"));
        s = open(vec![printer(json!({"model": "K2 Plus"}))]);
        assert!(off(&s) && dialog(&s).1.contains("Sliced for another printer"));
        s.net.other = true;
        assert!(!off(&s));
        s = open(vec![printer(json!({})), printer(json!({"id": "p2", "name": "Two"}))]);
        assert_eq!(s.net.printer, "p1", "the first of the sliced model");
        s.net.printer.clear();
        s.net.choose("p2", "");
        assert_eq!(s.net.printer, "p2", "the one of last time");
        // the print of this browser can be paused and stopped, another one cannot
        s = open(vec![printer(json!({"state": "printing", "mine": true, "job": {"name": "a", "percent": 40.0, "left": 600}}))]);
        assert!(dialog(&s).1.contains("net:pause") && dialog(&s).1.contains("10 min left"));
        s.net.stopping = true;
        assert!(dialog(&s).1.contains("Stop the print?"));
        s.net.made = None;
        s.net.stopping = false;
        s.net.printers[0] = printer(json!({}));
        assert!(dialog(&s).1.contains("Making the print file"));
        s.net.asking = true;
        assert_eq!(dialog(&s).0, "Is the plate empty?");
    }

    #[test]
    fn every_stage_of_a_job_has_words() {
        let mut s = open(vec![printer(json!({}))]);
        for stage in [Stage::Taking, Stage::Checking, Stage::Asking, Stage::Sending, Stage::Starting, Stage::Started, Stage::Stored, Stage::Queued, Stage::Canceled, Stage::Failed] {
            s.net.job = Some(Job { job: 1, printer: "p1".into(), name: "a <b>".into(), stage, percent: None, trouble: (stage == Stage::Failed).then(|| Trouble::new("busy", "It is busy.", "")) });
            let h = dialog(&s).1;
            sound(&h);
            assert_eq!(s.net.running(), h.contains("<progress"), "{stage:?}");
        }
    }
}
