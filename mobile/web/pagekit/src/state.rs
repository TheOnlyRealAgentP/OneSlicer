//! Everything the page knows. The engine's answers stay as they came (JSON); what the page needs of them is asked for here.
use crate::{easy, find, middle, settings, units::{self, Unit}, words};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Brand {
    /// the engine's name, also the name of the file with its presets
    pub id: String,
    pub name: String,
    pub bytes: f64,
    /// how large the files of its build plates are; 0: there are none, the plain grid is shown
    #[serde(default)]
    pub plate: f64,
    /// (name, nozzles): the usual nozzle first
    pub models: Vec<(String, Vec<String>)>,
    /// models that began with an unusual nozzle in older versions of the page, and with which
    #[serde(default)]
    pub was: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Slot {
    pub preset: String,
    pub color: String,
}

/// What is remembered on this device between visits.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Choice {
    pub brand: String,
    pub model: String,
    pub nozzle: String,
    /// the nozzle was chosen by the person, or began as the usual one
    pub nozzle_sure: bool,
    /// nozzle, plate type and filament unit are shown in a low window, too (Easy)
    pub machine_open: bool,
    pub bed: i64,
    pub slots: Vec<Slot>,
    pub quality: String,
    /// the strength and the extras as one text, "impact+water" (`easy::Choice`), and the settings that have their value from them
    pub strength: String,
    pub of_strength: Vec<String>,
    pub supports: bool,
    /// the look: the id of a preset or of one of `looks.mine`
    pub scheme: String,
    /// "dark", "light", "clock", "device", or empty: nobody chose yet, so it is as on the device until a look is picked
    pub shade: String,
    pub looks: crate::look_box::Looks,
    /// "easy" (or empty), "middle" or "pro"
    pub mode: String,
    /// where the person was in the settings: the group of Intermediate, the tab of Pro and the page of each tab
    pub group: String,
    pub kind: String,
    pub pages: HashMap<String, String>,
    /// the print preset, when it is none of the three qualities, and a printer preset of the person's own
    pub preset: String,
    pub own_printer: String,
    /// the slot whose material the settings are shown of
    pub edit: usize,
    /// what a model that comes in is for: "print", "plate", or empty to ask; the site that was last looked at; "no" when the offer to install the page was declined
    pub arrive: String,
    pub site: String,
    pub install: String,
    /// guided examples that were gone through; an example was opened or the line about them closed
    pub learned: Vec<String>,
    /// the gallery: what is marked, what was used last, and the maker files of the person's own
    pub favorites: Vec<String>,
    pub recent: Vec<String>,
    pub own_makers: Vec<String>,
    /// the cards that were drawn for them, by id
    pub own_cards: HashMap<String, String>,
    pub invited: bool,
    /// the preview while it moves: 0 lighter when the device needs that, 1 always, 2 never
    pub lighter: u8,
    /// sizes in inches; nothing until the person chooses, then it is what the country of the browser measures in
    pub inches: Option<bool>,
    /// the printer that was used last through the print station
    pub printer: String,
    /// the filament unit of each printer (model -> "cfs*1", "none"), chosen once
    pub units: BTreeMap<String, String>,
    /// What differs from the presets, for each kind of preset: the engine forgets it when the page is closed.
    pub changed: BTreeMap<String, BTreeMap<String, Value>>,
    /// how much is purged between the colors: the factor of each nozzle, and the amount for each change
    pub factors: Vec<f64>,
    pub amounts: Vec<f64>,
    /// keyboard shortcuts with other keys than usual, as the engine writes them; it forgets them when the page is closed
    pub keys: BTreeMap<String, Value>,
}

impl Choice {
    /// How the page is used now, with printer, materials and settings from another time.
    pub fn with_settings_of(&self, then: &Choice) -> Choice {
        let t = then.clone();
        Choice { brand: t.brand, model: t.model, nozzle: t.nozzle, nozzle_sure: t.nozzle_sure, bed: t.bed, slots: t.slots, quality: t.quality, strength: t.strength, of_strength: t.of_strength, supports: t.supports, preset: t.preset, own_printer: t.own_printer, edit: t.edit, changed: t.changed, factors: t.factors, amounts: t.amounts, ..self.clone() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Easy,
    Middle,
    Pro,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Tab {
    #[default]
    Prepare,
    Preview,
    Models,
    Design,
    /// something made from a photo, a text or numbers; it belongs to Models
    Make,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Dialog {
    Printer,
    /// how much is shown: on a phone, where the bar has no room for the three of them
    Modes,
    /// the material of this slot
    Material(usize),
    About,
    /// all looks, and the one that is made (`State::look`)
    Look,
    LookOwn,
    /// "What is it for?" and "Ready by" of Easy (`State::easy`)
    WhatFor,
    ReadyBy,
    /// the keyboard shortcuts (`State::key_pages`)
    Keys,
    /// what color changes throw away (`State::purging`)
    Purging,
    /// the filament unit of the printer; the filaments in the order of its slots; what is loaded there (`State::feeding`)
    Unit,
    Order,
    Take,
    Card,
    /// several presets in one file (`State::bundle`)
    Bundle,
    /// what the project says about itself, and its pictures (`State::leaflet`)
    Leaflet,
    /// all parts in one table (`State::table`)
    Table,
    /// a printer of the person's own, or the plate of the one that is set (`State::own_plate`)
    OwnPlate,
    /// a new size, typed in percent
    Size,
    /// a name for the changed preset of this kind ("print", "filament", "printer")
    Save(String),
    /// the person's own presets: use, save as a file, delete, open
    Own,
    /// settings of this kind are changed and what was pressed (`data-do`, value) would lose them: take them along?
    Changes(String, String, String),
    /// "Back to the presets" for everything at once
    AllBack,
    /// what was pressed (as JSON) would replace values set by hand
    Replace(String),
    /// a long text of a setting, by its row
    Code(String, usize),
    /// another name for a part
    Name(usize),
    /// what the printer does at this layer
    Change(usize),
    /// a test print is set up (`State::calib`)
    Calib,
    /// a model came in: what is it for?
    Arrived(crate::models::Arrival),
    /// "Print": over the network (`State::net`)
    Net,
    /// "Get ready to print": how far it is (`State::quick`)
    Quick,
    /// "What it costs"
    Cost,
    /// "My spools" (`State::stock`)
    Stock(crate::stock_box::What),
    /// the models in a ZIP file, by their place in it, and whether they are wanted; how many there are that cannot be opened here
    Zip(String, Vec<(String, bool)>, usize),
    /// Pro: what is done to a model before it is changed in the design tool (`State::design`)
    Prepare,
    /// a question of the engine: title, text and (id, label) of its buttons
    /// title, text, answers, and the one that stands out
    Ask(String, String, Vec<(i64, String)>, Option<i64>),
    /// a box of one of the object tools (`extra::dialog`): which, and what it shows
    Extra(String, serde_json::Value),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Phase {
    /// what is being done
    #[default]
    Starting,
    /// no printer was ever chosen
    FirstPrinter,
    Ready,
    /// it cannot run here: title and text
    Never(String, String),
}

#[derive(Clone, Debug, Default)]
pub struct State {
    /// what the box "Look" shows
    pub look: crate::look_box::View,
    /// what Easy has beside quality and strength
    pub easy: crate::easy_box::View,
    /// a part is colored, while the tool is that
    pub colors: crate::colors_box::View,
    pub phase: Phase,
    pub tab: Tab,
    /// what is being done right now, shown in the bar; nothing else can be started meanwhile
    pub busy: Option<String>,
    /// percent of the slice
    pub slicing: Option<f64>,
    /// it was told to stop and comes to its end
    pub stopping: bool,
    pub brands: Vec<Brand>,
    pub choice: Choice,
    pub dialog: Option<Dialog>,
    pub query: String,
    pub notices: Vec<words::Notice>,
    pub threads: usize,
    /// GB the browser tells, 0 when it does not
    pub memory: f64,
    /// MB the engine may take
    pub limit: f64,
    pub offline: bool,
    // answers of the engine
    pub presets: Value,
    pub prints: Value,
    pub values: Value,
    pub project: Value,
    pub check: Value,
    pub materials: Value,
    pub preview: Value,
    /// every value and rule of the presets, by kind: `config.get`
    pub conf: Value,
    /// what changed values were, by kind: `look.before`
    pub before: Value,
    /// the pages of Pro, the engine's descriptions and its own lists; fetched when Pro is first opened
    pub layout: Value,
    pub schema: Value,
    pub lists: Value,
    /// the person's own presets, by kind
    pub own: Value,
    /// the setting that is open, by its key (Intermediate) or its row (Pro)
    pub open: String,
    /// what is looked for in the settings
    pub search: String,
    /// only what was changed is shown
    pub only_changed: bool,
    /// the list of parts is shown in the place of the settings
    pub parts_shown: bool,
    /// the name typed for a preset, and what the engine says about it: level and text
    pub name: (String, String, String),
    /// the Models page: what is looked for, the link that was typed, the browser and what it can do
    pub words: String,
    pub link: String,
    pub browser: crate::models::Browser,
    pub can_install: bool,
    /// the system's menu for sharing takes print files
    pub can_share: bool,
    pub quick: Option<crate::models::Quick>,
    /// a small screen: the picture fills it and the panel is a sheet; `lying`: held sideways, then the panel stands at the left
    pub phone: bool,
    pub lying: bool,
    /// how far the sheet is open: 0 closed, 1 half, 2 full
    pub sheet: u8,
    /// how much of the engine was fetched: bytes, and of how many
    pub fetched: (f64, f64),
    /// the examples on the Models page, the guided one that runs, and what its steps look at: slices that were finished, print files that were saved
    pub shelf: crate::learn::Shelf,
    pub guide: Option<crate::learn::Guide>,
    pub slices: u32,
    pub saves: u32,
    /// printing over the network
    pub net: crate::network::Net,
    /// what is done now can be canceled
    pub stoppable: bool,
    pub texture: crate::texture::Texture,
    /// what the engine says about a long piece of its work
    pub work: Option<crate::work::Work>,
    /// test prints
    pub calib: crate::calib::Calib,
    /// what happens at a height of the print
    pub changes: crate::changes::Changes,
    /// the engine's list of keyboard shortcuts, and whether this is a Mac
    pub key_pages: serde_json::Value,
    pub mac: bool,
    /// the shortcut that gets other keys now
    pub key_edit: Option<crate::keys::Edit>,
    pub purging: crate::purging::Purging,
    /// what "What went wrong?" changed
    pub doctor: Vec<crate::doctor_box::Step>,
    /// filament units: what is half done in their boxes
    pub feeding: crate::feeding::Feeding,
    pub bundle: crate::bundle::Bundle,
    pub leaflet: crate::leaflet::Leaflet,
    pub table: crate::table::Table,
    /// the values the slicer fills into own code, in the box of such a setting
    pub holders: crate::placeholders::Holders,
    /// other sizes for a useful object, on its card
    pub sizes: crate::sizes::Sizes,
    /// the mixed colors of this project, as the engine tells them (`filaments.state`)
    pub mixed: Value,
    pub own_plate: crate::own_plate::Own,
    /// how far the picture is cut open, from 0 (whole) to 1
    pub inside: f64,
    /// the tool for layer heights: between two heights, or by the shape; nothing until the person chooses
    pub heights_by_hand: Option<bool>,
    /// "What it costs"
    pub costs: crate::costs::Costs,
    /// "My spools": what is open, typed and said; the lists themselves are in stock_box.rs
    pub stock: crate::stock_box::View,
    /// the person's own Spoolman behind the open connection
    pub shelves: crate::spoolman_box::View,
    /// "Prints": which part, what is open and typed
    pub made: crate::prints_box::View,
    /// the strengths and extras: what the engine says of them, and what is open
    pub strengths: crate::strengths::View,
    /// "Compare": the tries and how far they are
    pub tries: crate::compare_box::View,
    /// the version of the program, the same as on Android and Linux, and which build of the page this is
    pub release: String,
    /// this is the page's old address, and the person has not said that they know
    pub new_address: bool,
    pub build: String,
    /// the design tool
    pub design: crate::design::Design,
    pub make: crate::maker::Make,
    /// what people measure in where the browser is
    pub usual: Unit,
    /// models that were opened before, and the time of now
    pub recent: Vec<crate::models::Recent>,
    pub now: f64,
    /// what fits the printer but is not switched on, and the brand of it that is open in the list
    pub more: Value,
    pub brand_open: String,
    /// the tool that is open (the engine's name of it), and what the engine says about it: "world", "own" (numbers of the part), "cut", "paint"
    pub tool: String,
    pub info: Value,
    /// what becomes of the halves: the switches of the cut
    pub cut: Value,
    /// a new size keeps the proportions
    pub uniform: bool,
    /// the settings shown are only those of this part, or of one piece of it (-1: the whole part)
    pub scope: Option<(usize, i64)>,
    /// the nozzle a printer with several shows
    pub nozzle: usize,
    /// the last slice of the plate that is shown, with "mark": what it was made from
    pub result: Value,
    /// the last slice of each plate
    pub results: BTreeMap<usize, Value>,
}

/// The names of the lines in the print file, with the role of their color in the scheme.
pub const LINES: [(i64, &str, &str); 19] = [
    (2, "Outer wall", "pathOuter"), (1, "Inner walls", "pathInner"), (9, "Gap fill", "pathGap"), (5, "Solid infill", "pathSolid"), (6, "Upper surface", "pathTop"), (15, "Lower surface", "pathTop"),
    (7, "Ironing", "pathIroning"), (4, "Infill", "pathInfill"), (8, "Bridges", "pathBridge"), (16, "Bridges inside", "pathBridge"), (3, "Overhangs", "pathOverhang"), (11, "Supports", "pathSupport"),
    (12, "Under the part", "pathSupportFace"), (18, "Support layers", "pathSupport"), (17, "Brim", "pathBrim"), (10, "Skirt", "pathBrim"), (13, "Purge tower", "pathTower"), (14, "Start and end", "pathTower"), (19, "Mixed", "pathTower"),
];

/// What Easy sets; the rest of what differs is "customized" there.
pub const EASY_KEYS: [&str; 5] = ["layer_height", "wall_loops", "sparse_infill_density", "enable_support", "support_type"];

/// These belong to a nozzle or to a quality: they do not go along to another one.
fn bound(key: &str) -> bool {
    key.contains("line_width") || key.contains("layer_height") || key == "initial_layer_print_height"
}

/// what is taken along
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Along {
    /// the same presets again (a new visit, the engine started again): everything
    All,
    /// the same printer with another nozzle
    Nozzle,
    /// another quality of the easy mode
    Quality,
    /// another print preset, chosen by its name, when the person says so
    Preset,
}

impl Choice {
    /// The changed settings to put on again, as (kind, key, value), the printer's first.
    pub fn carry(&self, what: Along) -> Vec<(String, String, Value)> {
        let mut out = vec![];
        // what the strength and the extras set is worked out from the new preset's own numbers
        let named = |k: &str| self.of_strength.iter().any(|x| x == k);
        for kind in ["printer", "filament", "print"] {
            for (k, v) in self.changed.get(kind).into_iter().flatten() {
                let goes = match (what, kind) {
                    (Along::All, _) | (Along::Preset, "print") => true,
                    (Along::Nozzle, "print") => !bound(k) && !named(k),
                    (Along::Quality, "print") => !k.contains("layer_height") && k != "initial_layer_print_height" && !named(k),
                    _ => false,
                };
                if goes { out.push((kind.to_string(), k.clone(), v.clone())); }
            }
        }
        out
    }
}

/// the keys the page asks the engine for each time (`look.values`)
pub fn asked() -> Value {
    let of = |home: &str| -> Vec<&str> {
        let mut l: Vec<&str> = middle::GROUPS.iter().flat_map(|g| g.defs).filter(|d| d.home == home).flat_map(|d| d.keys.iter().copied()).collect();
        if home == "filament" { for p in middle::PLATES { l.extend(p.1); } }
        // what a strength sets: a material can have a value of its own for it, and says so with the value
        if home == "print" { for w in easy::keys() { if !l.contains(&w) { l.push(w); } } }
        l
    };
    json!({"print": of("print"), "filament": of("filament"), "project": of("project")})
}

impl State {
    /// The tab that is marked: what one makes from a photo or a text belongs to Models.
    pub fn shows(&self, t: Tab) -> bool {
        self.tab == t || t == Tab::Models && self.tab == Tab::Make
    }
    pub fn mode(&self) -> Mode {
        match self.choice.mode.as_str() { "middle" => Mode::Middle, "pro" => Mode::Pro, _ => Mode::Easy }
    }
    /// The usual nozzle, when this printer still has the unusual one an older version of the page gave it without asking.
    pub fn unusual_nozzle(&self) -> Option<String> {
        let c = &self.choice;
        if c.nozzle_sure || !c.own_printer.is_empty() { return None }
        let b = self.brands.iter().find(|b| b.id == c.brand)?;
        (b.was.get(&c.model)? == &c.nozzle).then(|| b.models.iter().find(|m| m.0 == c.model)?.1.first().cloned()).flatten()
    }
    /// what sizes are shown and typed in. Values are kept in mm always; layer heights, widths, speeds and the like stay metric.
    pub fn unit(&self) -> Unit {
        self.choice.inches.map_or(self.usual, Unit::of)
    }
    /// "72 × 40 × 30 mm", from a list of numbers in mm; `factor`: as it would be when it is scaled
    pub fn size(&self, v: &Value, factor: f64) -> String {
        let l: Vec<String> = v.as_array().into_iter().flatten().map(|x| units::short(x.as_f64().unwrap_or(0.) * factor, self.unit(), 1)).collect();
        format!("{} {}", l.join(" \u{d7} "), self.unit().name())
    }
    /// the surface of the plate that is on the printer, in the engine's word
    pub fn bed(&self) -> &str {
        self.now("curr_bed_type")
    }
    /// what the settings shown come from: those of one part have a place of their own
    pub fn home<'a>(&self, kind: &'a str) -> &'a str {
        if self.scope.is_some() && kind == "print" { "part" } else { kind }
    }
    /// what differs from the preset of this kind; a setting with an element for each nozzle or slot counts once
    pub fn changes(&self, kind: &str) -> Vec<String> {
        self.changes_in(self.home(kind))
    }
    fn changes_in(&self, home: &str) -> Vec<String> {
        let mut l: Vec<String> = self.conf[home]["dirty"].as_array().into_iter().flatten().filter_map(Value::as_str).map(|k| k.split('#').next().unwrap_or(k).to_string()).collect();
        // what a project notes about its presets is no setting
        l.retain(|k| !k.ends_with("_settings_id") && !k.starts_with("inherits"));
        l.sort();
        l.dedup();
        l
    }
    pub fn rows(&self, kind: &str) -> Vec<settings::Row> {
        settings::From { layout: &self.layout, schema: &self.schema, lists: &self.lists, conf: &self.conf[self.home(kind)], nozzle: self.nozzle }.rows(kind)
    }
    /// what a setting is called, for a sentence
    pub fn name_of(&self, key: &str) -> String {
        let own = middle::GROUPS.iter().flat_map(|g| g.defs).find(|d| d.keys.contains(&key)).map(|d| d.name.to_string());
        own.or_else(|| self.schema[key]["label"].as_str().filter(|l| !l.is_empty()).map(str::to_string)).unwrap_or_else(|| { let t = key.replace('_', " "); t[..1].to_uppercase() + &t[1..] })
    }
    /// is a print setting of use now? The engine's rule, and its reason when it has one
    pub fn off(&self, home: &str, key: &str) -> Option<String> {
        let c = &self.conf[self.home(home)];
        let said = |what: &str| { let v = &c[what][key]; if v.is_null() { c[what][format!("{key}#0").as_str()].clone() } else { v.clone() } };
        (said("enabled") == false || said("visible") == false).then(|| said("why").as_str().filter(|w| !w.is_empty()).unwrap_or("Another setting makes this one of no use.").to_string())
    }
    pub fn now(&self, key: &str) -> &str {
        self.values[key]["v"].as_str().unwrap_or("")
    }
    pub fn qualities(&self) -> Vec<easy::Quality> {
        let list: Vec<easy::Preset> = serde_json::from_value(self.prints["presets"].clone()).unwrap_or_default();
        easy::qualities(&list, self.prints["nozzle"].as_f64().unwrap_or(0.4))
    }
    /// which of the qualities is on: the one whose preset is chosen
    pub fn quality(&self) -> Option<String> {
        let on = self.prints["selected"].as_str()?;
        self.qualities().into_iter().find(|q| q.preset == on).map(|q| q.id)
    }
    /// (a part can say for itself that it needs none)
    pub fn supports(&self) -> bool {
        crate::own::supports(&self.strengths.values, self.now("enable_support") == "1")
    }
    pub fn parts(&self) -> Vec<Value> {
        self.project["objects"].as_array().cloned().unwrap_or_default()
    }
    /// is this part selected in the view?
    pub fn chosen(&self, i: usize) -> bool {
        self.project["selection"].as_array().is_some_and(|l| l.iter().any(|x| x["obj"].as_u64() == Some(i as u64)))
    }
    /// the plate that is shown, and how many there are
    pub fn plate(&self) -> usize {
        self.project["current_plate"].as_u64().unwrap_or(0) as usize
    }
    pub fn plates(&self) -> usize {
        self.project["plates"].as_array().map_or(1, Vec::len).max(1)
    }
    /// does this part (one of `parts`) lie on the plate that is shown?
    pub fn here(&self, part: &Value) -> bool {
        self.plates() < 2 || part["instances"].as_array().is_none_or(|l| l.iter().any(|i| i["plate"].as_i64().is_none_or(|p| p == self.plate() as i64)))
    }
    /// lies beside all plates: it is too large for one, or was moved off
    pub fn nowhere(&self, part: &Value) -> bool {
        part["instances"].as_array().is_some_and(|l| l.iter().all(|i| i["plate"].as_i64() == Some(-1)))
    }
    pub fn slots(&self) -> Vec<Value> {
        self.presets["filaments"].as_array().cloned().unwrap_or_default()
    }
    /// the slots that hold a material, with their number; the others are mixed from these
    pub fn materials(&self) -> Vec<(usize, Value)> {
        self.slots().into_iter().enumerate().filter(|f| f.1["mixed"] != true).collect()
    }
    pub fn bambu(&self) -> bool {
        self.presets["bbl"] == true
    }
    /// What differs from the presets now, to be remembered. "extruders_count" is no setting but the number of nozzles.
    pub fn changed(&self) -> BTreeMap<String, BTreeMap<String, Value>> {
        ["print", "filament", "printer"].iter().filter_map(|kind| {
            let m: BTreeMap<String, Value> = self.changes_in(kind).into_iter().filter(|k| k != "extruders_count").filter_map(|k| { let v = self.conf[*kind]["values"][&k].clone(); (!v.is_null()).then_some((k, v)) }).collect();
            (!m.is_empty()).then(|| (kind.to_string(), m))
        }).collect()
    }
    /// changed settings that another mode shows and Easy does not
    pub fn customized(&self) -> bool {
        let mine = self.told_keys(); let other = |k: &String| !EASY_KEYS.contains(&k.as_str()) && !mine.contains(k);
        self.changes_in("print").iter().any(other) || self.changes_in("filament").iter().any(other) || !self.changes_in("printer").is_empty()
    }
    /// The settings a strength or an extra stands for, also when one of them was set by hand: Easy tells of them there.
    pub fn told_keys(&self) -> Vec<String> {
        self.told()["lines"].as_array().into_iter().flatten().filter(|l| l["state"] != "off").filter_map(|l| l["key"].as_str().map(str::to_string)).collect()
    }
    /// The old slice can still be looked at: its picture was made. That happens a moment after the slice, and only when the preview is shown.
    pub fn old_picture(&self) -> bool {
        self.old().is_some() && self.picture()["layers"].as_array().is_some_and(|l| !l.is_empty())
    }
    /// The last slice does not fit any more: says what changed.
    pub fn old(&self) -> Option<&'static str> {
        if self.sliced() || self.result["state"] != "done" || self.slicing.is_some() { return None }
        if self.result["plate"].as_u64().unwrap_or(0) as usize != self.plate() || !self.parts().iter().any(|p| self.here(p)) { return None }
        Some(if self.result["mark"] != self.values["#"]["v"] { "Settings changed" } else { "The plate changed" })
    }
    /// a slice is there and still stands for what is on the plate and in the settings
    pub fn sliced(&self) -> bool {
        self.result["state"] == "done" && self.result["mark"] == self.values["#"]["v"] && self.result["plate"].as_u64().unwrap_or(0) as usize == self.plate() && self.project["plates"][self.plate()]["sliced"] == true
    }
    pub fn can_slice(&self) -> bool {
        self.phase == Phase::Ready && self.busy.as_deref().is_none_or(str::is_empty) && self.slicing.is_none() && self.parts().iter().any(|p| self.here(p))
    }
    /// the plates with something on them, and whether each is sliced and still fits
    pub fn used_plates(&self) -> Vec<(usize, bool)> {
        self.project["plates"].as_array().into_iter().flatten().enumerate().filter(|(_, p)| p["count"].as_u64().unwrap_or(0) > 0)
            .map(|(i, p)| (i, p["sliced"] == true && self.results.get(&i).is_some_and(|r| r["state"] == "done" && r["mark"] == self.values["#"]["v"]))).collect()
    }
    /// The plate that is shown has the result it had. What was made of a plate stays known while another one is shown.
    pub fn show_result(&mut self) {
        if self.result["plate"].as_u64() != Some(self.plate() as u64) { self.result = self.results.get(&self.plate()).cloned().unwrap_or(Value::Null); }
    }
    /// How far a slice is: percent of this plate, and of all when there are several.
    pub fn progress(v: &Value) -> f64 {
        let (i, n) = (v["index"].as_f64().unwrap_or(0.), v["count"].as_f64().unwrap_or(1.).max(1.));
        ((i * 100. + v["percent"].as_f64().unwrap_or(0.)) / n).clamp(0., 100.)
    }
    /// What the engine says about the picture of the print, as long as it is that of the plate which is shown: after another plate is chosen the
    /// picture follows a moment later, and until then nothing is said about it.
    pub fn picture(&self) -> &Value {
        if self.preview["plate"].as_u64().is_none_or(|p| p == self.plate() as u64) { &self.preview } else { &Value::Null }
    }
    pub fn layer_heights(&self) -> Vec<f64> {
        self.picture()["layers"].as_array().map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default()
    }
    /// the top layer that is shown, from 0
    pub fn layer(&self) -> usize {
        self.picture()["layer_range"][1].as_u64().unwrap_or(0) as usize
    }
    /// printers that fit what was typed: (brand, model); without a word all of them
    pub fn printers(&self) -> Vec<(usize, usize)> {
        let all: Vec<(usize, usize)> = self.brands.iter().enumerate().flat_map(|(b, x)| (0..x.models.len()).map(move |m| (b, m))).collect();
        if self.query.trim().is_empty() {
            return all;
        }
        let list: Vec<find::Entry> = all.iter().map(|&(b, m)| find::Entry { name: &self.brands[b].models[m].0, key: &self.brands[b].name, place: &self.brands[b].id, help: "" }).collect();
        find::find(&self.query, &list).into_iter().map(|i| all[i]).collect()
    }
    pub fn found_materials(&self) -> Vec<Value> {
        let all: Vec<Value> = [&self.materials, &self.more].iter().flat_map(|l| l.as_array().cloned().unwrap_or_default()).collect();
        if self.query.trim().is_empty() {
            return all;
        }
        let text = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_string();
        let rows: Vec<[String; 3]> = all.iter().map(|m| [text(m, "label"), text(m, "filament_type"), text(m, "filament_vendor")]).collect();
        let list: Vec<find::Entry> = rows.iter().map(|r| find::Entry { name: &r[0], key: &r[1], place: &r[2], help: "" }).collect();
        let mut hits = find::find(&self.query, &list);
        // the search does not mind signs, but "PLA+" is another material than "PLA": the very name comes first, then what has it in its name
        let q = self.query.trim().to_lowercase();
        hits.sort_by_key(|&i| { let n = words::short_preset(&rows[i][0]).to_lowercase(); if n == q || n.ends_with(&format!(" {q}")) { 0 } else if n.contains(&q) { 1 } else { 2 } });
        hits.into_iter().map(|i| all[i].clone()).collect()
    }
    /// what the engine needs to know the colors of the look
    pub fn scene(&self, dark: bool) -> Value {
        let r = self.roles(dark);
        let c = |n: &str| r.get(n).map(|x| x.hex()).unwrap_or_default();
        let paths: serde_json::Map<String, Value> = LINES.iter().map(|&(n, _, role)| (n.to_string(), json!(c(role)))).collect();
        json!({"on": true, "paths": paths, "colors": {"ground": c("sceneGround"), "sky": c("sceneSky"), "plate": c("scenePlate"), "grid": c("sceneGrid"), "grid_bold": c("sceneGridBold"), "rim": c("sceneRim"), "select": c("sceneSelect"),
            "blocked": c("sceneBlocked"), "axis_x": c("axisX"), "axis_y": c("axisY"), "axis_z": c("axisZ"), "model": c("sceneModel")}})
    }
    pub fn roles(&self, dark: bool) -> crate::scheme::Roles {
        self.choice.look(dark).colors(dark)
    }
}

/// The colors of the scheme as CSS variables.
pub fn css(roles: &crate::scheme::Roles) -> String {
    crate::scheme::Roles::NAMES.iter().zip(roles.values()).map(|(n, c)| format!("--{n}:{};", c.hex())).collect()
}

/// The files a saved print gets: Bambu Lab printers read a sliced 3MF from their card, the others plain print code.
pub fn file_name(model: &str, bambu: bool) -> String {
    let base: String = model.chars().map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { '_' } else { c }).collect();
    let base = crate::view::plain_name(base.trim()).trim_matches('.');
    format!("{}{}", if base.is_empty() { "print" } else { base }, if bambu { ".gcode.3mf" } else { ".gcode" })
}

#[cfg(test)]
pub mod tests {
    use super::*;
    pub fn sample() -> State {
        let brand = |id: &str, name: &str, m: &[&str]| Brand { id: id.into(), name: name.into(), bytes: 3e5, plate: 0., models: m.iter().map(|x| (x.to_string(), vec!["0.4".into(), "0.6".into()])).collect(), was: Default::default() };
        State {
            phase: Phase::Ready,
            brands: vec![brand("BBL", "Bambulab", &["Bambu Lab A1", "Bambu Lab A1 mini"]), brand("Creality", "Creality", &["Creality K1C", "Creality Ender-3 V3"])],
            presets: json!({"bbl": true, "printer": {"name": "Bambu Lab A1 0.4 nozzle", "bed_type": {"types": [{"value": 4, "label": "Textured PEI Plate"}, {"value": 1, "label": "Cool Plate"}], "value": 4, "enabled": true, "label": "Plate Type"}}, "filaments": [{"name": "Bambu PLA Basic @BBL A1", "label": "Bambu PLA Basic @BBL A1", "color": "#D32F2F", "type": "PLA"}]}),
            prints: json!({"nozzle": 0.4, "selected": "0.20mm Standard @BBL A1", "presets": [{"name": "0.12mm Fine @BBL A1", "layer": 0.12, "system": true}, {"name": "0.20mm Standard @BBL A1", "layer": 0.2, "system": true}, {"name": "0.28mm Extra Draft @BBL A1", "layer": 0.28, "system": true}]}),
            values: json!({"#": {"v": "77"}, "wall_loops": {"v": "2", "p": "2"}, "sparse_infill_density": {"v": "15%", "p": "15%"}, "enable_support": {"v": "0", "p": "0"}}),
            project: json!({"objects": [{"name": "<b>part</b>.stl", "size": [72.0, 40.0, 30.0], "facets": 396, "extruder": 1, "instances": [{"plate": 0}]}], "plates": [{"sliced": true}]}),
            result: json!({"state": "done", "mark": "77", "time": 1975.6, "weight": 12.309, "filament_m": 4.1, "layers": 150}),
            ..Default::default()
        }
    }
    #[test]
    fn the_old_nozzle_is_asked_about_once() {
        let mut s = sample();
        (s.choice.brand, s.choice.model, s.choice.nozzle) = ("Creality".into(), "Creality K1C".into(), "0.2".into());
        assert_eq!(s.unusual_nozzle(), None);
        s.brands[1].was.insert("Creality K1C".into(), "0.2".into());
        assert_eq!(s.unusual_nozzle().as_deref(), Some("0.4"));
        // another one was chosen, a printer of the person's own, or it was answered
        for f in [(|s: &mut State| s.choice.nozzle = "0.6".into()) as fn(&mut State), |s| s.choice.own_printer = "Mine".into(), |s| s.choice.nozzle_sure = true, |s| s.choice.model = "Creality Ender-3 V3".into()] {
            let mut s = s.clone();
            f(&mut s);
            assert_eq!(s.unusual_nozzle(), None);
        }
        // what older versions stored has no word about it
        assert!(!serde_json::from_str::<Choice>(r#"{"brand": "Creality"}"#).unwrap().nozzle_sure);
    }

    #[test]
    fn easy_reads_the_engine() {
        let mut s = sample();
        assert_eq!(s.quality().as_deref(), Some("standard"));
        assert_eq!(s.strength().as_deref(), Some("standard"));
        assert!(s.sliced() && s.can_slice() && !s.supports());
        s.values["wall_loops"]["v"] = json!("4");
        s.values["sparse_infill_density"]["v"] = json!("30%");
        assert_eq!(s.strength().as_deref(), Some("strong"));
        s.values["#"]["v"] = json!("78");
        assert!(!s.sliced(), "a changed setting makes the slice stale");
        // it is said also when nobody has looked at the preview yet; there is just nothing to look at
        assert_eq!((s.old(), s.old_picture()), (Some("Settings changed"), false));
        s.preview = json!({"plate": 0, "layers": [0.2]});
        assert!(s.old_picture());
        assert!(!State::default().can_slice() && State::default().qualities().is_empty());
    }
    #[test]
    fn printers_over_all_brands() {
        let mut s = sample();
        assert_eq!(s.printers().len(), 4);
        s.query = "k1c".into();
        assert_eq!(s.printers(), [(1, 0)]);
        s.query = "bambu a1".into();
        assert_eq!(s.printers()[0], (0, 0));
        s.query = "xyzzy".into();
        assert!(s.printers().is_empty());
    }
    #[test]
    fn names_of_files() {
        assert_eq!(file_name("Box/lid.stl", true), "Box_lid.gcode.3mf");
        assert_eq!(file_name("Box.stl", false), "Box.gcode");
        assert_eq!((file_name("tower.drc", true), file_name("Lid.STEP", false)), ("tower.gcode.3mf".to_string(), "Lid.gcode".to_string()));
        assert_eq!(file_name("", false), "print.gcode");
        assert_eq!(file_name("...", true), "print.gcode.3mf");
    }
    #[test]
    fn colors_for_the_engine_are_all_there() {
        let s = sample().scene(true);
        assert!(s["paths"].as_object().unwrap().values().chain(s["colors"].as_object().unwrap().values()).all(|c| c.as_str().unwrap().len() == 7), "{s}");
        assert!(css(&sample().roles(false)).contains("--signal:#"));
    }
    #[test]
    fn what_was_remembered_by_an_older_page_still_opens() {
        let c: Choice = serde_json::from_str(r#"{"brand":"BBL","unknown":1}"#).unwrap();
        assert_eq!(c.brand, "BBL");
    }
}
