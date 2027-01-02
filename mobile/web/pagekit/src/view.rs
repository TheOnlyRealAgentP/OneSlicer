//! The state as HTML. Every control says in `data-do` what it does; `page` hands that on. Text from outside goes through `esc`.
use crate::{
    APP, LITE,
    draw::{dome, icon, mark},
    panel,
    state::{Dialog, LINES, Mode, Phase, State, Tab},
    units::{self, Unit},
    words::{Notice, Tone, clock, escape as esc, megabytes, number, printer_name, short_preset},
};
use serde_json::Value;

/// A name without the ending of a model's file.
pub fn plain_name(n: &str) -> &str {
    let low = n.to_ascii_lowercase();
    [".stl", ".3mf", ".obj", ".amf", ".drc", ".step", ".stp"].iter().find(|e| low.len() > e.len() && low.ends_with(*e)).map_or(n, |e| &n[..n.len() - e.len()])
}

/// what the preview's colors stand for (libvgcode's EViewType)
pub const BY_LINE: i64 = 1;
pub const BY_MATERIAL: i64 = 2;
/// what the colors can stand for: the engine's number, name, unit
pub const VIEWS: [(i64, &str, &str); 9] = [(1, "Kinds of lines", ""), (2, "Materials", ""), (3, "Speed", "mm/s"), (7, "Flow", "mm\u{b3}/s"), (5, "Layer height", "mm"), (6, "Line width", "mm"), (12, "Temperature", "\u{b0}C"), (11, "Fan", "%"), (9, "Time of a layer", "s")];
/// what else can be shown (EOptionType)
const MARKS: [(i64, &str); 4] = [(0, "Moves without printing"), (4, "Seams"), (2, "Pulled back here"), (1, "Wiped here")];

pub fn part_name(v: &Value) -> String {
    let n = v["name"].as_str().unwrap_or("Part");
    esc(plain_name(n))
}

fn on(yes: bool) -> &'static str {
    if yes { "true" } else { "false" }
}

pub const MODES: [(&str, &str, Mode); 3] = [("easy", "Easy", Mode::Easy), ("middle", "Intermediate", Mode::Middle), ("pro", "Pro", Mode::Pro)];

/// The bar at the top: name, how much is shown, workspaces, the one main action.
pub fn head(s: &State) -> String {
    let tab = |t: Tab, id: &str, name: &str, ic: &str, off: bool| {
        format!(r#"<button role="tab" id="tab-{id}" aria-controls="side" aria-selected="{}" data-do="tab:{id}"{}>{}<span>{name}</span></button>"#, on(s.shows(t)), if off { " disabled" } else { "" }, icon(ic))
    };
    if s.phone { return phone_head(s, tab) }
    format!(
        r#"<div class="brand">{}<b>{APP}</b><small>Lite</small></div><div class="seg modes" role="radiogroup" aria-label="How much is shown">{}</div><nav role="tablist" aria-label="Workspaces">{}{}{}</nav><span class="gap"></span>{}<button class="quiet square" id="about" data-do="about" aria-label="About this page">{}</button>{}"#,
        mark(),
        MODES.map(|(id, name, m)| format!(r#"<label><input type="radio" name="mode" id="mode-{id}" data-do="mode:{id}"{}><span>{name}</span></label>"#, if s.mode() == m { " checked" } else { "" })).concat(),
        tab(Tab::Models, "models", "Models", "globe", false) + &tab(Tab::Design, "design", "Design", "sketch", false),
        tab(Tab::Prepare, "prepare", "Prepare", "layers", false),
        tab(Tab::Preview, "preview", "Preview", "preview", !s.sliced() && !s.old_picture()),
        crate::tools::unit_switch(s, "unit") + r#"<button class="quiet square" id="shade" data-do="look" aria-label="Look" title="Look">"# + &icon("look") + r#"</button><button class="quiet square" id="stock" data-do="stock" aria-label="My spools">"# + &icon("spool") + "</button>",
        icon("info"),
        main_action(s, "")
    )
}

/// On a phone: the mode behind one button, undo and redo where there are tools for them. Held sideways it has the workspaces too.
fn phone_head(s: &State, tab: impl Fn(Tab, &str, &str, &str, bool) -> String) -> String {
    let mode = MODES.iter().find(|m| m.2 == s.mode()).map_or("", |m| m.1);
    let quick = |id: &str, name: &str, ic: &str, off: bool| format!(r#"<button class="quiet square" id="{id}" data-do="{id}" aria-label="{name}"{}>{}</button>"#, if off { " disabled" } else { "" }, icon(ic));
    let back = if s.tab == Tab::Design { quick("undo", "Undo", "undo", s.design.v["can_undo"] != true) + &quick("redo", "Redo", "redo", s.design.v["can_redo"] != true) } else if s.mode() != Mode::Easy && s.tab == Tab::Prepare && !s.parts().is_empty() { quick("undo", "Undo", "undo", s.project["can_undo"] != true) + &quick("redo", "Redo", "redo", s.project["can_redo"] != true) } else { String::new() };
    format!(r#"<div class="brand">{}<small>Lite</small></div><button class="pill" id="mode-now" data-do="modes" aria-haspopup="dialog" aria-label="Mode: {mode}">{mode}{}</button>{}<span class="gap"></span>{back}{}{}{}"#, mark(), icon("down"),
        if s.lying { format!(r#"<nav role="tablist" aria-label="Workspaces">{}{}{}</nav>"#, tab(Tab::Models, "models", "Models", "globe", false) + &tab(Tab::Design, "design", "Design", "sketch", false), tab(Tab::Prepare, "prepare", "Prepare", "layers", false), tab(Tab::Preview, "preview", "Preview", "preview", !s.sliced() && !s.old_picture())) } else { String::new() },
        quick("look", "Look", "look", false), quick("about", "About this page", "info", false), if s.lying { main_action(s, "") } else { String::new() })
}
fn modes(s: &State) -> String {
    const SAYS: [&str; 3] = ["Quality, strength and supports, in three steps", "The settings most prints need, each with a drawing, and all tools", "Every setting there is"];
    format!(r#"<div class="for much" role="menu" aria-label="How much is shown">{}</div>"#, MODES.iter().zip(SAYS).map(|((id, name, m), says)| format!(r#"<button class="card" role="menuitemradio" id="mode-{id}" data-do="mode:{id}" aria-checked="{}"><b>{name}</b><small>{says}</small></button>"#, s.mode() == *m)).collect::<String>())
}

/// In the bar of a narrow window only the first word is there: all of it would take three lines.
const SAVE: &str = r#"Save<em class="rest"> print file</em>"#;
/// Slice, or stop, or save: whatever comes next.
pub fn main_action(s: &State, id: &str) -> String {
    if s.tab == Tab::Design && s.slicing.is_none() { return crate::design::main_action(s, id) }
    if s.tab == Tab::Make && s.slicing.is_none() { return crate::maker::main_action(s, id) }
    if s.slicing.is_some() && s.stopping {
        return format!(r#"<button class="main stop" id="go{id}" disabled><span>Stopping</span></button>"#);
    }
    if let Some(p) = s.slicing {
        return format!(r#"<button class="main stop" id="go{id}" data-do="stop"><i style="width:{p:.0}%"></i>{}<span>Stop, {p:.0} %</span></button>"#, icon("close"));
    }
    if s.sliced() {
        let known = s.net.known.is_some();
        // a browser that cannot print has one button here; the panel tells why it is so
        if !known && !s.net.able { return format!(r#"<button class="main" id="go{id}" data-do="save">{}<span>{}</span></button>"#, icon("save"), if s.phone { "Save" } else { SAVE }); }
        let (print, save) = if known { ("main", "wide") } else { ("wide", "main") };
        return format!(r#"<div class="both-ways{}"><button class="{print}" id="print{id}" data-do="net:start">{}<span>Print</span></button><button class="{save}" id="go{id}" data-do="save">{}<span>{}</span></button></div>"#, if known { " known" } else { "" }, icon("printer"), icon("save"), if known || s.phone { "Save" } else { SAVE });
    }
    format!(r#"<button class="main" id="go{id}" data-do="slice"{}>{}<span>Slice</span></button>"#, if s.can_slice() { "" } else { " disabled" }, icon("slice"))
}

/// What a closed sheet still says: the part and its size, or what the print takes. A press opens the sheet.
fn info(s: &State) -> String {
    let (name, more) = match s.tab {
        Tab::Preview if s.sliced() => { let f = |k: &str| s.result[k].as_f64().unwrap_or(0.); (clock(f("time")), format!("{} g, {} layers", number(f("weight"), 1), number(f("layers"), 0))) }
        Tab::Preview => ("Not up to date".into(), "Slice again".into()),
        Tab::Design => crate::design::info(s),
        Tab::Make => crate::maker::info(s),
        _ => {
            let l: Vec<Value> = s.parts().into_iter().filter(|p| s.here(p) || s.nowhere(p)).collect();
            let one = s.parts().iter().enumerate().find(|(i, p)| s.chosen(*i) && s.here(p)).map(|x| x.1.clone()).or_else(|| (l.len() == 1).then(|| l[0].clone()));
            match one {
                Some(p) => (part_name(&p), s.size(&p["size"], 1.)),
                None if l.is_empty() => ("Settings".into(), esc(if s.choice.model.is_empty() { "Printer, material, quality" } else { &s.choice.model })),
                None => (format!("{} parts", l.len()), esc(&s.choice.model)),
            }
        }
    };
    format!(r#"<button class="lies" id="info" data-do="sheet" aria-expanded="{}" aria-controls="side"><span><b>{name}</b><small>{more}</small></span>{}</button>"#, on(s.sheet > 0), icon(if s.sheet > 0 { "down" } else { "up" }))
}
/// The main button of a phone: it is never off, but says what is missing.
fn phone_action(s: &State) -> String {
    let one = |does: &str, ic: &str, name: &str| format!(r#"<button class="main" id="go2" data-do="{does}">{}<span>{name}</span></button>"#, icon(ic));
    match &s.phase {
        Phase::Starting => format!(r#"<div class="loads" role="status"><span>{}</span>{}</div>"#, esc(s.busy.as_deref().unwrap_or("Starting")), fetching(s)),
        Phase::FirstPrinter => one("printer", "printer", "Choose a printer"),
        Phase::Ready if s.tab == Tab::Prepare && s.slicing.is_none() && !s.parts().iter().any(|p| s.here(p)) => one("open", "folder", "Open a model"),
        _ if matches!(s.tab, Tab::Design | Tab::Make) => main_action(s, "2"),
        _ if s.sliced() && s.can_share => format!(r#"<div class="acts"><button class="wide square" id="share" data-do="share" aria-label="Share the print file">{}</button>{}</div>"#, icon("share"), main_action(s, "2")),
        _ => main_action(s, "2"),
    }
}

/// The bar at the bottom of a phone.
pub fn foot(s: &State) -> String {
    let t = |t: Tab, id: &str, name: &str, sub: String, off: bool| format!(r#"<button aria-pressed="{}" id="foot-{id}" data-do="tab:{id}"{}><b>{name}</b><small>{sub}</small></button>"#, on(s.shows(t)), if off { " disabled" } else { "" });
    let n = s.parts().len();
    format!(
        r#"{}<nav aria-label="Steps">{}{}{}</nav>"#,
        if s.phone { format!(r#"<div class="bar">{}{}</div>"#, info(s), phone_action(s)) } else { main_action(s, "2") },
        t(Tab::Models, "models", "Models", "Find one".into(), false) + &t(Tab::Design, "design", "Design", "Make one".into(), false),
        t(Tab::Prepare, "prepare", "Prepare", match n { 0 => "No model".into(), 1 => "1 part".into(), n => format!("{n} parts") }, false),
        t(Tab::Preview, "preview", "Preview", if s.sliced() { clock(s.result["time"].as_f64().unwrap_or(0.)) } else if s.old_picture() { "Old".into() } else { "Not sliced".into() }, !s.sliced() && !s.old_picture())
    )
}

pub fn side(s: &State) -> String {
    let body = match &s.phase {
        Phase::Starting => format!(r#"<section class="wait" aria-busy="true"><p>{}</p>{}<p class="q">The first visit fetches about 10 MB, later visits start from this device.</p></section>"#, esc(s.busy.as_deref().unwrap_or("Starting")), fetching(s)),
        Phase::FirstPrinter => r#"<section class="wait"><h2>Which printer?</h2><p class="q">This is asked once and stays on this device.</p><button class="main" id="choose" data-do="printer">Choose a printer</button></section>"#.into(),
        Phase::Never(t, x) => format!(r#"<section class="wait" role="alert"><h2>{}</h2><p>{}</p></section>"#, esc(t), esc(x)),
        Phase::Ready if s.tab == Tab::Preview => preview(s),
        Phase::Ready if s.tab == Tab::Design => crate::design::panel(s),
        Phase::Ready if s.tab == Tab::Make => crate::maker::panel(s),
        Phase::Ready if s.tool == crate::colors_box::TOOL => crate::colors_box::panel(s),
        Phase::Ready if s.mode() == Mode::Easy => prepare(s),
        Phase::Ready => panel::panel(s),
    };
    // while it slices nothing here can be changed: the engine would not take it
    let end = if s.new_address { crate::moving::line() } else { String::new() } + &legal();
    if s.slicing.is_some() && s.tab == Tab::Prepare { format!(r#"<div inert class="held">{body}</div>{end}"#) } else { body + &end }
}

/// how much of the engine is here, while it comes for the first time
fn fetching(s: &State) -> String {
    let (n, of) = s.fetched;
    if of > 0. && n < of { format!(r#"<progress max="100" value="{:.0}" aria-label="Fetching the slicing engine"></progress>"#, n / of * 100.) } else { String::new() }
}

/// at the end of every panel: what it is, what leaves this device, and where the source is
fn legal() -> String {
    format!(r#"<footer class="q">{LITE}. No account, no tracking: models and settings stay on this device, and so does the print file, unless you print it over your own network. <b>Early test version:</b> no print has been made with it yet. Look at the preview, and stay with the printer for the first prints. Free software (AGPL-3.0): <a href="source.html">source and licenses</a></footer>"#)
}

fn group(id: &str, title: &str, sub: &str, body: &str) -> String {
    format!(r#"<section aria-labelledby="h-{id}"><h2 id="h-{id}">{title}{}</h2>{body}</section>"#, if sub.is_empty() { String::new() } else { format!(" <small>{sub}</small>") })
}

/// What is printed: the parts on the plate and a way to more.
pub fn models(s: &State) -> String {
    let slots = s.slots();
    let mut list = String::new();
    for (i, p) in s.parts().iter().enumerate().filter(|(_, p)| s.here(p) || s.nowhere(p)) {
        let e = p["extruder"].as_u64().unwrap_or(0).max(1);
        let slot = if slots.len() > 1 {
            let opts: String = slots.iter().enumerate().map(|(k, f)| format!(r#"<option value="{}"{}>{} {}</option>"#, k + 1, if e == k as u64 + 1 { " selected" } else { "" }, k + 1, esc(f["type"].as_str().unwrap_or("")))).collect();
            let c = slots.get(e as usize - 1).and_then(|f| f["color"].as_str()).unwrap_or("#888888");
            format!(r#"<label class="slot"><i style="background:{}"></i><select id="part-slot-{i}" data-do="part-slot:{i}" aria-label="Material of {}">{opts}</select></label>"#, esc(c), part_name(p))
        } else {
            String::new()
        };
        list += &format!(
            r#"<li{}><button class="name" id="part-{i}" data-do="pick:{i}" aria-pressed="{}"><b>{}</b><small>{}</small></button>{slot}<button class="quiet square" id="part-del-{i}" data-do="remove:{i}" aria-label="Remove {}">{}</button></li>"#,
            if s.chosen(i) { " class=\"on\"" } else { "" }, on(s.chosen(i)), part_name(p), s.size(&p["size"], 1.), part_name(p), icon("trash")
        );
    }
    let open = format!(r#"<button class="wide" id="open" data-do="open">{}<span>{}</span></button>"#, icon("folder"), if list.is_empty() { "Open a model" } else { "Add a model" });
    let plates = if s.plates() < 2 { String::new() } else {
        format!(r#"<label class="plates">Plate shown<select id="plate" data-do="plate">{}</select></label>"#, (0..s.plates()).map(|i| format!(r#"<option value="{i}"{}>{} of {}</option>"#, if i == s.plate() { " selected" } else { "" }, i + 1, s.plates())).collect::<String>())
    };
    format!(r#"{plates}{}{open}<p class="q">STL, 3MF, STEP, OBJ, AMF or ZIP. It stays on this device.</p>"#, if list.is_empty() { String::new() } else { format!("<ul class=\"parts\">{list}</ul>") })
}

/// The printer with what is set at it. In a low window (see app.css) nozzle, plate type and filament unit are folded into one line, until somebody opens
/// them; then they stay open on this device. What is asked stays in sight.
fn machine(s: &State, name: &str) -> String {
    let (open, bed) = (s.choice.machine_open, &s.presets["printer"]["bed_type"]);
    let plate = bed["types"].as_array().filter(|_| bed["enabled"] == true).and_then(|t| t.iter().find(|t| t["value"] == bed["value"])).and_then(|t| t["label"].as_str());
    let set: Vec<String> = [(!s.choice.nozzle.is_empty()).then(|| format!("Nozzle {}", s.choice.nozzle)), plate.map(str::to_string)].into_iter().flatten().collect();
    format!(r#"<div class="machine"><button class="row" id="printer" data-do="printer">{}<span><b>{}</b><small>Change the printer</small><small class="is-set">{}</small></span>{}</button><button class="quiet square" id="printer-fold" data-do="printer-fold" aria-expanded="{open}" aria-label="Nozzle, plate type and filament unit">{}</button></div><div class="details{}">{}</div>{}"#,
        icon("printer"), esc(name), esc(&set.join(", ")), icon("right"), icon(if open { "up" } else { "down" }), if open { "" } else { " folded" }, panel::printer_choices(s) + &crate::feeding::row(s), crate::feeding::asks(s))
}

fn prepare(s: &State) -> String {
    let mut o = group("model", "Model", "", &models(s));
    // the machine
    let (name, _) = printer_name(s.presets["printer"]["name"].as_str().unwrap_or(""));
    o += &group("printer", "Printer", "", &machine(s, crate::own_plate::name(s).unwrap_or(if s.choice.model.is_empty() { &name } else { &s.choice.model })));
    // material
    let slots = s.materials();
    let mut m = String::new();
    for (i, f) in slots.iter().map(|(i, f)| (*i, f)) {
        let label = short_preset(f["label"].as_str().unwrap_or("")).to_string();
        let color = f["color"].as_str().filter(|c| c.len() == 7).unwrap_or("#888888");
        m += &format!(
            r#"<div class="mat"><input type="color" id="color-{i}" data-do="color:{i}" value="{}" aria-label="Color of material {}"><button class="row" id="mat-{i}" data-do="material:{i}"><span><b>{}</b><small>{}</small></span>{}</button>{}{}</div>"#,
            esc(color), i + 1, esc(&label), if slots.len() > 1 { format!("Slot {}", i + 1) } else { esc(f["type"].as_str().unwrap_or("")) }, icon("right"), crate::stock_box::at_slot(s, i),
            if slots.len() > 1 { format!(r#"<button class="quiet square" id="mat-del-{i}" data-do="slot-remove:{i}" aria-label="Remove material {}">{}</button>"#, i + 1, icon("minus")) } else { String::new() }
        );
    }
    if slots.len() < 4 {
        m += &format!(r#"<button class="wide" id="slot-add" data-do="slot-add">{}<span>Add a color</span></button>"#, icon("plus"));
    }
    m += &crate::mixing::rows(s);
    m += &crate::purging::row(s);
    m += &crate::feeding::below(s);
    o += &group("material", "Material", "", &m);
    // the choices of the easy mode
    o += &crate::easy_box::back(s);
    o += &crate::easy_box::purpose(s);
    o += &crate::easy_box::ready(s);
    let quality = s.quality();
    let cards: String = s.qualities().iter().map(|q| card("quality", &q.id, q.name, &format!("{:.2}", q.layer), "mm", quality.as_deref() == Some(&q.id), &dome(q.layer))).collect();
    let own = if quality.is_none() { s.prints["selected"].as_str().filter(|n| !n.is_empty()).map(|n| format!(r#"<p class="q">Now: {}</p>"#, esc(short_preset(n)))).unwrap_or_default() } else { String::new() };
    o += &group("quality", "Quality", "Layer height", &format!(r#"<div class="cards" role="radiogroup" aria-labelledby="h-quality">{cards}</div>{own}"#));
    o += &crate::strengths::easy(s);
    o += &crate::strengths::what_changes(s);
    o += &crate::easy_box::more(s);
    o + &panel::customized(s)
}

fn card(group: &str, id: &str, name: &str, value: &str, unit: &str, chosen: bool, picture: &str) -> String {
    format!(r#"<label class="card"><input type="radio" name="{group}" id="{group}-{id}" data-do="{group}:{id}"{}>{picture}<span class="v">{value}<small> {unit}</small></span><span>{name}</span></label>"#, if chosen { " checked" } else { "" })
}

/// a metric unit, and for who measures in inches what that is, small beside it
pub fn beside(unit: &str, s: &State, theirs: impl Fn() -> String) -> String {
    if s.unit() == Unit::Mm { unit.into() } else { format!(r#"{unit}<span class="us">{}</span>"#, theirs()) }
}

fn preview(s: &State) -> String {
    let r = &s.result;
    let f = |k: &str| r[k].as_f64().unwrap_or(0.);
    let fact = |name: &str, v: String, unit: &str| format!("<div><dt>{name}</dt><dd>{v}<small> {unit}</small></dd></div>");
    let used = s.used_plates();
    let several = s.mode() != Mode::Easy && s.plates() > 1;
    let mut o = if several { format!(r#"<section class="which">{}</section>"#, crate::tools::plates(s, "plate-of", false)) } else { String::new() };
    o += &format!(
        r#"<section><p class="big{}">{}{}</p><dl class="facts">{}{}{}</dl></section>"#,
        if s.old().is_some() { " was" } else { "" },
        clock(f("time")), if s.old().is_some() { " <small>before the change</small>" } else { "" }, fact("Material", number(f("weight"), 1), &beside("g", s, || units::ounces(f("weight")))), fact("Length", number(f("filament_m"), 2), &beside("m", s, || units::feet(f("filament_m") * 1000.))), fact("Layers", number(f("layers"), 0), "")
    );
    o += &crate::costs::line(s);
    let roles = s.picture()["roles"].as_array().cloned().unwrap_or_default();
    let all: f64 = roles.iter().filter_map(|x| x["time"].as_f64()).sum();
    let mut rows: Vec<(f64, String)> = roles.iter().filter_map(|x| {
        let (_, name, role) = LINES.iter().find(|l| Some(l.0) == x["role"].as_i64())?;
        let t = x["time"].as_f64().unwrap_or(0.);
        let on_ = x["visible"] != false;
        Some((t, format!(r#"<li><button role="switch" aria-checked="{}" id="line-{}" data-do="line:{}"><i style="background:var(--{role})"></i><span>{name}</span><span>{}</span><span>{}</span></button></li>"#, on(on_), x["role"], x["role"], clock(t), if s.mode() == Mode::Easy { format!("{} %", number(if all > 0. { t / all * 100. } else { 0. }, 0)) } else { format!("{} g", number(x["grams"].as_f64().unwrap_or(0.), 1)) })))
    }).collect();
    rows.sort_by(|a, b| b.0.total_cmp(&a.0));
    let materials = s.picture()["view_type"] == BY_MATERIAL;
    let more = s.mode() != Mode::Easy;
    if more {
        let now = s.picture()["view_type"].as_i64().unwrap_or(BY_LINE);
        o += &format!(r#"<section><label class="line-num"><span>Colors show</span><select id="view-type" data-do="view-type">{}</select></label>"#, VIEWS.iter().filter(|v| v.0 != 2 || s.slots().len() > 1).map(|(v, n, _)| format!(r#"<option value="{v}"{}>{n}</option>"#, if *v == now { " selected" } else { "" })).collect::<String>());
        let unit = VIEWS.iter().find(|v| v.0 == now).map_or("", |v| v.2);
        let (values, colors) = (s.picture()["range"]["values"].as_array().cloned().unwrap_or_default(), &s.picture()["range"]["colors"]);
        if !values.is_empty() {
            // the largest on top; two that read the same are one
            let mut last = String::new();
            o += r#"<ul class="ramp">"#;
            for (i, v) in values.iter().enumerate().rev() {
                let v = v.as_f64().unwrap_or(0.);
                let t = number(v, if v.abs() < 1. { 3 } else if v.abs() < 10. { 2 } else if v.abs() < 100. { 1 } else { 0 });
                if t == last { continue }
                let c = &colors[i];
                o += &format!(r#"<li><i style="background:rgb({},{},{})"></i>{t} <small>{unit}</small></li>"#, c[0], c[1], c[2]);
                last = t;
            }
            o += "</ul>";
        }
        o += "</section>";
    } else if s.slots().len() > 1 {
        let one = |id: &str, name: &str, yes: bool| format!(r#"<label><input type="radio" name="show" id="show-{id}" data-do="show:{id}"{}><span>{name}</span></label>"#, if yes { " checked" } else { "" });
        o += &format!(r#"<section><div class="seg" role="radiogroup" aria-label="What the colors show">{}{}</div></section>"#, one("materials", "Materials", materials), one("lines", "Kinds of lines", !materials));
    }
    if !rows.is_empty() {
        o += &group("lines", "Lines", "Press one to hide it", &format!("<ul class=\"lines{}\">{}</ul>", if materials || s.picture()["range"].is_object() { " plain" } else { "" }, rows.into_iter().map(|r| r.1).collect::<String>()));
    }
    if more {
        let l: String = MARKS.iter().filter_map(|(id, name)| { let x = s.picture()["options"].as_array()?.iter().find(|x| x["option"] == *id)?; Some(format!(r#"<li><button role="switch" aria-checked="{}" id="mark-{id}" data-do="mark:{id}"><i></i><span>{name}</span></button></li>"#, on(x["visible"] == true))) }).collect();
        if !l.is_empty() { o += &group("marks", "Also show", "", &format!(r#"<ul class="lines marks">{l}</ul>"#)); }
    }
    o += &crate::changes::section(s);
    if more { o += &crate::inside::section(s); }
    let how = if s.bambu() {
        "save the print file to the microSD card, put the card into the printer and choose the file under Print Files. For several colors the printer asks which slot holds which."
    } else {
        "save the print file to the card or stick your printer reads, or upload it on the printer's own page."
    };
    if s.mode() == Mode::Pro { o += &crate::code::section(s); }
    if more { o += &format!("<section>{}</section>", crate::extra::select("lighter", "lighter", "Lighter preview while it moves", &["Automatic", "Always", "Never"].map(String::from), i64::from(s.choice.lighter))); }
    o + &format!(r#"<section aria-labelledby="h-send"><h2 id="h-send">To the printer</h2>{}<p class="q">Without the network: {how}</p>{}<button class="wide" id="save-project" data-do="save-project">{}<span>Save the project (3MF)</span></button><button class="wide" id="leaflet" data-do="leaflet:open"><span>Notes and pictures</span></button></section><section>{}</section>"#, crate::network::section(s),
        if several && used.len() > 1 {
            if !s.bambu() { r#"<p class="q">Each plate is a print file of its own: choose the plate above, then save.</p>"#.to_string() }
            else if used.iter().all(|p| p.1) { format!(r#"<button class="wide" id="save-all" data-do="save-all">{}<span>Save all plates in one file</span></button>"#, icon("save")) }
            else { String::new() }
        } else { String::new() }, icon("folder"), crate::doctor_box::row("doctor"))
}

/// What lies over the 3D view: an invitation while it is empty, tools, warnings.
pub fn over(s: &State) -> String {
    let mut o = String::new();
    // the Models page has its own place for all of this
    if s.tab == Tab::Models { return o }
    // a model can be chosen before the engine is here
    if s.phase == Phase::Starting && s.tab == Tab::Prepare && !s.brands.is_empty() {
        o += &format!(r#"<button class="drop" id="drop" data-do="open">{}<b>Open a model</b><small>It is put on the plate as soon as the engine is here.</small></button>"#, icon("onplate"));
    }
    if s.phase == Phase::Ready && s.tab == Tab::Prepare {
        if s.parts().is_empty() && s.busy.is_none() {
            o += &format!(r#"<button class="drop" id="drop" data-do="open">{}<b>{}</b><small>STL, 3MF, STEP, OBJ, AMF or ZIP. It stays on this device.</small></button>"#, icon("onplate"), if s.phone { "Open a model" } else { "Open a model or drop it here" });
            let shelf = if s.phone && s.shelf.count > 0 { format!(r#"<button class="wide" id="to-objects" data-do="to-objects">{}<span>Useful objects to print</span></button>"#, icon("box")) } else { String::new() };
            o = format!(r#"<div class="starts">{o}{shelf}<button class="wide" id="to-design" data-do="tab:design">{}<span>Design a part</span></button></div>"#, icon("sketch"));
            o += &crate::learn::invitation(s);
        } else if !s.parts().is_empty() && s.mode() != Mode::Easy {
            o += &crate::tools::bar(s);
            o += &crate::tools::plates(s, "plates", true);
        } else if !s.parts().is_empty() {
            let t = |id: &str, name: &str, ic: &str| format!(r#"<button id="tool-{id}" data-do="{id}">{}<span>{name}</span></button>"#, icon(ic));
            o += &format!(r#"<div class="tools" role="toolbar" aria-label="Tools">{}{}{}{}{}{}{}</div>"#, t("laydown", "Lay flat", "layflat"), t("turn:z", "Turn", "turn"), t("turn:x", "Tip over", "steps"), t("size", "Size", "size"), t("copy", "Copy", "copies"), t("arrange", "Arrange", "arrange"), r#"<button id="tool-edit" data-do="d-edit">"#.to_string() + &icon("sketch") + "<span>Edit</span></button>");
        }
    }
    if s.phase == Phase::Ready && s.tab == Tab::Design { o += &crate::design::over(s); }
    if s.phase == Phase::Ready && s.tab == Tab::Make { o += &crate::maker::over(s); }
    let mut n = s.notices.clone();
    if s.phase == Phase::Ready && s.tab == Tab::Prepare && s.slicing.is_none() {
        // Easy says it in its panel. What keeps the part from being printed at all is said here, too: in a small window the panel has it below the edge.
        let said = crate::easy_box::instead_of_notes(s);
        n.extend(crate::words::plate_notices(&s.check, s.supports()).into_iter().filter(|x| !said || x.tone == Tone::Bad).map(|x| Notice { text: crate::words::measured(&x.text, s.unit()), ..x }));
    }
    if s.phase == Phase::Ready && !matches!(s.tab, Tab::Design | Tab::Make) && s.old().is_some() {
        n.insert(s.notices.len(), Notice::new(Tone::Warn, &format!("{}. Slice again", s.old().unwrap_or("")), if s.tab == Tab::Preview { "This is the print as it was before. It does not fit any more." } else { "" }, &[("slice", "Slice again")]));
    }
    if s.phase == Phase::Ready && s.tab == Tab::Preview && s.sliced() {
        n.extend(crate::words::check_notices(&s.result["check"]).into_iter().map(|x| Notice { text: crate::words::measured(&x.text, s.unit()), ..x }));
        n.extend(crate::words::slice_notices(&s.result["warnings"], s.supports()));
        n.extend(crate::purging::notice(s));
    }
    if crate::learn::holds_back(s) { let own = s.notices.len(); let mut i = 0; n.retain(|x| { i += 1; i <= own || x.tone == Tone::Bad }); }
    // why the plate cannot be printed comes before everything else, such as "It could not be sliced": on a phone the first one has room, the next one not always
    let (own, mut l) = (s.notices.len(), n.iter().enumerate().collect::<Vec<_>>());
    l.sort_by_key(|(i, x)| *i < own || x.tone != Tone::Bad);
    if !l.is_empty() { o += &format!(r#"<div class="notes">{}</div>"#, l.into_iter().map(|(i, x)| note(i, x, i < own)).collect::<String>()); }
    // the layers come a moment after the numbers; a large print takes longer
    if s.phase == Phase::Ready && s.tab == Tab::Preview && s.sliced() && s.layer_heights().is_empty() { o += r#"<p class="busy slowly">Drawing the layers</p>"#; }
    if let Some(w) = s.work.as_ref().filter(|_| s.phase == Phase::Ready) { o += &w.line(); }
    else if let Some(b) = s.busy.as_ref().filter(|b| !b.is_empty() && s.phase == Phase::Ready) { o += &format!(r#"<p class="busy">{}{}</p>"#, esc(b), if s.stoppable { r#"<button id="busy-stop" data-do="step:stop">Cancel</button>"# } else { "" }); }
    o
}

pub fn note(i: usize, n: &Notice, closes: bool) -> String {
    let (class, ic) = match n.tone { Tone::Bad => ("bad", "warn"), Tone::Warn => ("warn", "warn"), Tone::Info => ("info", "info") };
    let fixes: String = n.fixes.iter().enumerate().map(|(k, (does, says))| format!(r#"<button id="fix-{i}-{k}" data-do="{}">{}</button>"#, esc(does), esc(says))).collect();
    format!(
        r#"<div class="note {class}"{}>{}<div><b>{}</b>{}{}</div>{}</div>"#,
        if n.tone == Tone::Bad { r#" role="alert""# } else { "" }, icon(ic), esc(&n.title), if n.text.is_empty() { String::new() } else { format!("<p>{}</p>", esc(&n.text)) },
        if fixes.is_empty() { String::new() } else { format!("<p>{fixes}</p>") },
        if closes { format!(r#"<button class="quiet square" id="note-{i}" data-do="close-note:{i}" aria-label="Close this message">{}</button>"#, icon("close")) } else { String::new() }
    )
}

/// The label of the layer slider, and what a screen reader says.
pub fn layer_text(s: &State) -> (String, String) {
    let z = s.layer_heights();
    let i = s.layer().min(z.len().saturating_sub(1));
    let h = number(z.get(i).copied().unwrap_or(0.), 2);
    (format!("<b>{}</b> of {}<br>{h} mm", i + 1, z.len()), format!("Layer {} of {}, {h} millimeters", i + 1, z.len()))
}

/// The engine's names of the lines by their numbers (EGCodeExtrusionRole), to say it as the list does.
fn line_name(theirs: &str) -> &str {
    const NAMES: [&str; 20] = ["Unknown", "Inner wall", "Outer wall", "Overhang wall", "Sparse infill", "Internal solid infill", "Top surface", "Ironing", "Bridge", "Gap infill", "Skirt", "Support", "Support interface", "Prime tower", "Custom", "Bottom surface", "Internal bridge", "Brim", "Support transition", "Mixed"];
    NAMES.iter().position(|n| *n == theirs).and_then(|i| LINES.iter().find(|l| l.0 == i as i64)).map_or(theirs, |l| l.1)
}
/// The slider of the moves: how many there are up to the top layer, how many are shown, and what the nozzle does at the last one.
pub fn moves(s: &State) -> Option<(i64, i64, i64, String)> {
    let (full, now) = (&s.picture()["full_range"], &s.picture()["view_range"]);
    let (from, to, at) = (full[0].as_i64()?, full[1].as_i64()?, now[1].as_i64()?);
    if to <= from { return None }
    let d = &s.picture()["needle"];
    let f = |k: &str, digits: usize| number(d[k].as_f64().unwrap_or(0.), digits);
    let text = if d.is_object() { format!("{}, {} mm/s, {} mm\u{b3}/s, {} \u{b0}C", line_name(d["name"].as_str().unwrap_or("")), f("speed", 0), f("flow", 1), f("heat", 0)) } else { "Moves to the next place".into() };
    Some((from, to, at, text))
}

pub fn dialog(s: &State) -> String {
    let frame = |title: &str, body: String| format!(r#"<header><h2 id="dialog-title">{title}</h2><button class="quiet square" id="dialog-close" data-do="close" aria-label="Close">{}</button></header>{body}"#, icon("close"));
    let field = |what: &str| format!(r#"<label class="find">{}<input type="search" id="query" data-do="query" value="{}" placeholder="{what}" aria-label="{what}" autocomplete="off" spellcheck="false" aria-controls="hits"></label>"#, icon("search"), esc(&s.query));
    match &s.dialog {
        None => String::new(),
        Some(Dialog::Extra(kind, v)) => { let (title, body) = crate::extra::dialog(s, kind, v); frame(&title, body) }
        Some(Dialog::Arrived(_) | Dialog::Quick | Dialog::Zip(..)) => crate::models::dialog(s).map_or(String::new(), |(t, b)| frame(t, b)),
        Some(Dialog::Printer) => frame("Choose your printer", field("Name or brand") + &makers(s) + &if !s.choice.brand.is_empty() { r#"<p class="q">The page makes the print file for it. You carry it there on a card, or print over your own network.</p>"#.to_string() } else { String::new() } + &crate::extra::button("own-new", "ownp:new", "My printer is not in the list", true) + r#"<div id="hits">"# + &printer_hits(s) + "</div>"),
        Some(Dialog::Material(slot)) => frame("Material", crate::mixing::join(s, *slot) + &crate::apart::button(s, *slot) + &field("Name, kind or brand") + r#"<div id="hits">"# + &material_hits(s) + "</div>"),
        Some(Dialog::Calib) => { let (title, body) = crate::calib::dialog(s); frame(&title, body) }
        Some(Dialog::Change(layer)) => { let (title, body) = crate::changes::dialog(s, *layer); frame(&title, body) }
        Some(Dialog::Cost) => frame("What it costs", crate::costs::dialog(s)),
        Some(Dialog::Stock(w)) => { let (title, body) = crate::stock_box::dialog(s, w); frame(&title, body) }
        Some(Dialog::Net) => { let (title, body) = crate::network::dialog(s); frame(title, body) }
        Some(Dialog::Prepare) => frame("Make it ready for editing", crate::design::ready(&s.design.ready)),
        Some(Dialog::Modes) => frame("How much is shown", modes(s) + &format!(r#"<div class="line">Sizes in{}</div>"#, crate::tools::unit_switch(s, "menu-unit"))),
        Some(Dialog::Size) => frame("Size", format!(r#"<div class="line">Sizes in{}</div><label class="line">Percent of what it is now<input id="query" data-do="query" inputmode="decimal" value="{}" placeholder="100" autocomplete="off" aria-controls="hits"></label><div id="hits">{}</div>"#, crate::tools::unit_switch(s, "size-unit"), esc(&s.query), size_hits(s))),
        Some(Dialog::Save(kind)) => frame("Save as a preset of your own", save_preset(s, kind)),
        Some(Dialog::Own) => frame("My presets", own_presets(s)),
        Some(Dialog::Changes(kind, does, _)) => {
            let (l, n) = (s.changes(kind), s.changes(kind).len());
            let names: Vec<String> = l.iter().take(5).map(|k| s.name_of(k)).collect();
            let list = format!("{}{}", names.join(", "), if n > names.len() { format!(" and {} more", n - names.len()) } else { String::new() });
            let what = crate::settings::TABS.iter().find(|t| t.0 == kind).map_or("", |t| t.1).to_lowercase();
            let b = |id: &str, name: &str| format!(r#"<button id="{id}" data-do="{id}">{name}</button>"#);
            frame("Some settings are changed", format!(r#"<p class="ask">{n} {what} {} changed and not saved as a preset. What becomes of {}?</p><p class="q">{}</p><p class="answers">{}{}{}</p>"#, if n == 1 { "setting is" } else { "settings are" }, if n == 1 { "it" } else { "them" }, esc(&list),
                if does.starts_with("preset") { b("changes-take", "Take along") } else { b("changes-save", "Save first") }, b("changes-drop", "Discard"), b("close", "Cancel")))
        }
        Some(Dialog::Name(_)) => frame("Name of the part", format!(r#"<label class="line">Name<input id="query" data-do="query" value="{}" autocomplete="off" maxlength="200"></label><div id="hits" class="said"><p class="answers"><button id="name-save" data-do="name-save">Take it over</button></p></div>"#, esc(&s.query))),
        Some(Dialog::Replace(act)) => frame("Values set by hand", crate::strengths::replace(s, act)),
        Some(Dialog::AllBack) => frame("Back to the presets", format!(r#"<p class="ask">Every changed setting gets the value of its preset again. Your own presets stay.</p><p class="answers"><button id="all-back-yes" data-do="all-back-yes">Back to the presets</button><button id="all-back-no" data-do="close">Cancel</button></p>"#)),
        Some(Dialog::Code(kind, i)) => match s.rows(kind).get(*i) {
            Some(r) => frame(&esc(&r.name), format!(r#"<p class="q">{}</p><textarea id="query" spellcheck="false" autocapitalize="off" wrap="off" aria-label="{}">
{}</textarea>{}<p class="answers"><button id="code-save" data-do="code-save:{kind}:{i}">Take it over</button><button id="code-no" data-do="close">Cancel</button></p>"#, esc(r.help.lines().next().unwrap_or("")), esc(&r.name), esc(&r.value), crate::placeholders::part(s, &r.key))),
            None => String::new(),
        },
        Some(Dialog::About) => frame(LITE, about(s)),
        Some(Dialog::Look) => frame("Look", crate::look_box::all(s)),
        Some(Dialog::WhatFor) => frame("What is it for?", crate::easy_box::uses(s)),
        Some(Dialog::ReadyBy) => frame("Ready by", crate::easy_box::by(s)),
        Some(Dialog::LookOwn) => frame("Make your own", crate::look_box::builder(s)),
        Some(Dialog::Purging) => { let (title, body) = crate::purging::dialog(s); frame(&title, body) }
        Some(Dialog::Unit) => { let (title, body) = crate::feeding::dialog(s); frame(&title, body) }
        Some(Dialog::Order) => { let (title, body) = crate::feeding::order_dialog(s); frame(&title, body) }
        Some(Dialog::Card) => { let (title, body) = crate::feeding::card_dialog(s); frame(&title, body) }
        Some(Dialog::Take) => { let (title, body) = crate::feeding::take_dialog(s); frame(&title, body) }
        Some(Dialog::OwnPlate) => { let (title, body) = crate::own_plate::dialog(s); frame(&title, body) }
        Some(Dialog::Table) => { let (title, body) = crate::table::dialog(s); frame(&title, body) }
        Some(Dialog::Leaflet) => { let (title, body) = crate::leaflet::dialog(s); frame(&title, body) }
        Some(Dialog::Bundle) => { let (title, body) = crate::bundle::dialog(s); frame(&title, body) }
        Some(Dialog::Keys) => frame("Keyboard shortcuts", crate::keys::list(s, &s.key_pages, s.mac)),
        Some(Dialog::Ask(title, text, buttons, main)) => frame(&esc(title), format!(r#"<p class="ask">{}</p><p class="answers">{}</p>"#, esc(text).replace('\n', "<br>"), buttons.iter().map(|(id, l)| format!(r#"<button id="answer-{id}" data-do="answer:{id}"{}>{}</button>"#, if *main == Some(*id) { r#" class="main""# } else { "" }, esc(l))).collect::<String>())),
    }
}

/// A name for what was changed.
fn save_preset(s: &State, kind: &str) -> String {
    let mut o = r#"<div class="seg" role="radiogroup" aria-label="What is saved">"#.to_string();
    for (id, name) in crate::settings::TABS {
        let n = s.changes(id).len();
        o += &format!(r#"<label><input type="radio" name="save-kind" id="save-kind-{id}" data-do="save-preset:{id}"{}><span>{name}{}</span></label>"#, if id == kind { " checked" } else { "" }, if n > 0 { format!(" <small>{n} changed</small>") } else { String::new() });
    }
    o += &format!(r#"</div><label class="line">Name<input id="query" data-do="preset-name" value="{}" autocomplete="off" maxlength="120" aria-describedby="hits"></label><div id="hits" class="said">{}</div>"#, esc(&s.name.0), name_said(s));
    o
}
/// what the engine says about the name, and the button
pub fn name_said(s: &State) -> String {
    let bad = s.name.0.trim().is_empty() || s.name.1 == "error";
    format!(r#"<p class="q" role="status">{}</p><p class="answers"><button id="preset-save" data-do="preset-save"{}>Save</button></p>"#, esc(&s.name.2), if bad { " disabled" } else { "" })
}

/// The person's own presets, by kind: use, save as a file, delete.
fn own_presets(s: &State) -> String {
    let mut o = String::from("<div id=\"hits\">");
    let mut any = false;
    for (kind, name) in crate::settings::TABS {
        let l: Vec<&Value> = s.own.as_array().into_iter().flatten().filter(|p| p["kind"] == kind).collect();
        if l.is_empty() { continue }
        any = true;
        o += &format!("<h3>{name}</h3><ul class=\"mine\">");
        for p in l {
            let (n, i) = (p["name"].as_str().unwrap_or(""), &p["at"]);
            let now = s.conf[kind]["preset"] == p["name"];
            let fits = p["fits"] == true;
            o += &format!(r#"<li><button id="own-{i}" data-do="own-use:{i}"{}{}><span>{}</span><small>{}</small></button><button class="quiet square" id="own-file-{i}" data-do="own-file:{i}" aria-label="Save {} as a file">{}</button><button class="quiet square" id="own-del-{i}" data-do="own-del:{i}" aria-label="Delete {}">{}</button></li>"#,
                if now { r#" aria-current="true""# } else { "" }, if fits { "" } else { " disabled" }, esc(n), if now { "in use" } else if fits { "" } else { "for another printer" }, esc(n), icon("save"), esc(n), icon("trash"));
        }
        o += "</ul>";
    }
    if !any { o += r#"<p class="q">None yet. Change settings and save them under a name, or open a preset file.</p>"#; }
    o + &format!(r#"</div><p class="answers"><button id="own-open" data-do="own-open">{}<span>Open a preset file</span></button><button id="own-bundle" data-do="bundle:open"><span>Several in one file</span></button><button id="own-taken" data-do="x:taken:open">{}<span>Settings from a print file</span></button></p><p class="q">They are kept in this browser. A file is safer: browsers may clear what pages keep. The files are those of OrcaSlicer, both ways.</p>"#, icon("folder"), icon("gear"))
}

/// The makers most people have, before the list of all by name.
const MAKERS: [(&str, &str); 6] = [("BBL", "Bambu Lab"), ("Creality", "Creality"), ("Prusa", "Prusa"), ("Anycubic", "Anycubic"), ("Elegoo", "Elegoo"), ("Qidi", "Qidi")];
fn makers(s: &State) -> String {
    format!(r#"<div class="chips makers" role="group" aria-label="Makers">{}</div>"#, MAKERS.iter().filter(|m| s.brands.iter().any(|b| b.id == m.0)).map(|(id, name)| format!(r#"<button class="chip" id="maker-{}" data-do="maker:{name}">{name}</button>"#, id.to_lowercase())).collect::<String>())
}

pub fn printer_hits(s: &State) -> String {
    let hits = s.printers();
    if hits.is_empty() { return "<p class=\"q\" role=\"status\">No printer with that name. \u{201c}My printer is not in the list\u{201d} makes one.</p>".into(); }
    let mut o = String::new();
    let mut last = usize::MAX;
    let grouped = s.query.trim().is_empty();
    for (b, m) in hits.into_iter().take(if grouped { 2000 } else { 60 }) {
        let brand = &s.brands[b];
        if grouped && b != last { o += &format!("{}<h3>{}</h3><ul>", if last == usize::MAX { "" } else { "</ul>" }, esc(&brand.name)); }
        if !grouped && last == usize::MAX { o += "<ul>"; }
        last = b;
        let here = brand.id == s.choice.brand && brand.models[m].0 == s.choice.model;
        o += &format!(r#"<li><button id="hit-{b}-{m}" data-do="take:{b}:{m}"{}><span>{}</span>{}</button></li>"#, if here { r#" aria-current="true""# } else { "" }, esc(&brand.models[m].0), if grouped { String::new() } else { format!("<small>{}</small>", esc(&brand.name)) });
    }
    o + "</ul>"
}

/// what the parts would measure, and the usual sizes to press
pub fn size_hits(s: &State) -> String {
    let typed = crate::words::percent(&s.query);
    let mut o = String::new();
    if let Some(v) = typed {
        o += &format!(r#"<p class="answers"><button id="resize" data-do="resize:{v}">Make it {} %</button></p>"#, number(v, 1));
    } else if !s.query.trim().is_empty() {
        o += r#"<p class="q" role="status">Type a number from 1 to 10000.</p>"#;
    }
    let any = (0..s.parts().len()).any(|i| s.chosen(i));
    let lines: String = s.parts().iter().enumerate().filter(|(i, _)| !any || s.chosen(*i)).take(20).map(|(_, p)| {
        let f = typed.unwrap_or(100.) / 100.;
        format!("<li><span>{}</span><small>{}</small></li>", part_name(p), s.size(&p["size"], f))
    }).collect();
    o += &format!("<ul class=\"plain\">{lines}</ul>");
    if typed.is_none() {
        o += &format!(r#"<ul>{}</ul>"#, [(50, "Half"), (200, "Double"), (2540, "Drawn in inches"), (1000, "Drawn in centimeters")].map(|(v, n)| format!(r#"<li><button id="size-{v}" data-do="resize:{v}"><span>{n}</span><small>{v} %</small></button></li>"#)).concat());
    }
    o
}

pub fn material_hits(s: &State) -> String {
    let Some(Dialog::Material(slot)) = s.dialog else { return String::new() };
    let now = s.slots().get(slot).and_then(|f| f["name"].as_str().map(str::to_string)).unwrap_or_default();
    let hits = s.found_materials();
    if hits.is_empty() { return r#"<p class="q" role="status">Nothing with that name fits this printer.</p>"#.into(); }
    let one = |i: usize| {
        let m = &hits[i];
        let name = m["name"].as_str().unwrap_or("");
        format!(r#"<li><button id="hit-{i}" data-do="take-material" data-name="{}"{}><span>{}</span><small>{}</small></button></li>"#, esc(name), if name == now { r#" aria-current="true""# } else { "" }, esc(short_preset(m["label"].as_str().unwrap_or(name))), esc(m["filament_type"].as_str().unwrap_or("")))
    };
    if !s.query.trim().is_empty() { return format!("<ul>{}</ul>", (0..hits.len().min(80)).map(one).collect::<String>()) }
    // Without a word they stand by maker: the person's own, the printer's maker, plain ones. All other brands are one line each, to be opened.
    let maker = s.presets["printer"]["vendor"].as_str().unwrap_or("").to_lowercase();
    let mut order: Vec<(usize, String, usize)> = hits.iter().enumerate().map(|(i, m)| {
        let v = m["filament_vendor"].as_str().filter(|v| !v.is_empty()).unwrap_or("Others");
        let short = v.to_lowercase();
        if m["user"] == true { (0, "My own".into(), i) } else if maker.starts_with(short.split(' ').next().unwrap_or("-")) || short.starts_with(&maker) && !maker.is_empty() { (1, v.into(), i) } else if short == "generic" { (2, v.into(), i) } else { (3, v.into(), i) }
    }).collect();
    order.sort_by_key(|(k, v, i)| (*k, v.to_lowercase(), short_preset(hits[*i]["label"].as_str().unwrap_or("")).to_lowercase()));
    let brand_now = order.iter().find(|x| hits[x.2]["name"] == now.as_str()).map_or("", |x| x.1.as_str());
    let mut o = String::new();
    let mut more = false;
    for g in order.chunk_by(|a, b| (a.0, a.1.to_lowercase()) == (b.0, b.1.to_lowercase())) {
        let (kind, brand) = (g[0].0, g[0].1.as_str());
        if kind == 3 {
            if !std::mem::replace(&mut more, true) { o += "<h3>More brands</h3>"; }
            let open = s.brand_open == brand || s.brand_open.is_empty() && brand == brand_now;
            o += &format!(r#"<ul><li><button class="brand-row" id="brand-{0}" data-do="brand:{1}" aria-expanded="{2}"><span>{1}</span><small>{3}</small>{4}</button></li></ul>"#, g[0].2, esc(brand), on(open), g.len(), icon(if open { "up" } else { "down" }));
            if !open { continue }
        } else {
            o += &format!("<h3>{}</h3>", esc(brand));
        }
        o += &format!(r#"<ul{}>{}</ul>"#, if kind == 3 { r#" class="of""# } else { "" }, g.iter().map(|x| one(x.2)).collect::<String>());
    }
    o
}

fn about(s: &State) -> String {
    let bytes: f64 = s.brands.iter().map(|b| b.bytes).sum();
    format!(
        r#"<p>Models are opened, sliced and saved on this device. No account, no counting of visits. Only a print file ever leaves it, when you print over the network, and it goes to the print station or printer that you chose.</p>
{}
<div class="line">Sizes in{}</div>
{}<p class="q">Version {} ({}). {} {} The presets of all {} brands are {}.</p>
<p class="q">This is the Lite version, for the browser. The full one runs on tablets and computers. {}</p>
<p class="q">Free software under the AGPL-3.0, built on OrcaSlicer, Bambu Studio, PrusaSlicer and Slic3r. <a href="source.html">Source and licenses</a></p>
<p class="q"><a id="things" href="move.html" target="_blank" rel="noopener">What this browser keeps, as a file, or from one</a> &middot; <a id="speed" href="./?measure" target="_blank" rel="noopener">How fast is this device?</a></p>
<p class="q">{}</p>"#,
        crate::tools::wide("about-look", "look", "look", "Look: colors, shapes and letters"),
        crate::tools::unit_switch(s, "about-unit"), if s.phone { String::new() } else { crate::tools::wide("keys", "keys", "keyboard", "Keyboard shortcuts") } + &crate::tools::wide("about-stock", "stock", "spool", "My spools") + &crate::tools::wide("about-prints", "prints", "history", "Prints") + &if s.phase == Phase::Ready { crate::tools::wide("about-doctor", "doctor:open", "info", "What went wrong with a print?") } else { String::new() }, esc(&s.release), esc(&s.build),
        if s.threads > 1 { format!("Slices on {} threads.", s.threads) } else { "Slices on one thread, because this browser does not share memory between threads here. It works, but slower.".into() },
        if s.offline { "Works without a network." } else { "Not stored for use without a network yet." }, s.brands.len(), megabytes(bytes), crate::wiki::link(&crate::wiki::wiki_page("what-each-can-do"), "What each version can do"), crate::wiki::link(&crate::wiki::wiki_page(""), "The wiki: how everything works") + " \u{b7} " + &crate::wiki::report(&s.release)
    )
}

#[cfg(test)]
pub mod tests {
    use super::*;
    pub fn panel_of(s: &State) -> String { prepare(s) }
    use crate::state::tests::sample;

    /// Every opened element is closed, in order; no id twice.
    pub fn sound(html: &str) {
        let (mut open, mut ids) = (vec![], std::collections::HashSet::new());
        for t in html.split('<').skip(1) {
            let tag = t.split('>').next().unwrap();
            if tag.starts_with("!--") { continue }
            // the same cut of a drawing may stand there several times under its name, but only with the same shape
            if tag.starts_with("clipPath") { let shape = html.split(&format!("<{tag}>")).skip(1).map(|x| x.split("</clipPath>").next().unwrap()).collect::<std::collections::HashSet<_>>(); assert_eq!(shape.len(), 1, "{tag}"); open.push("clipPath".into()); continue }
            if let Some(id) = tag.split(" id=\"").nth(1).and_then(|x| x.split('"').next()) { assert!(ids.insert(id.to_string()), "twice: {id}"); }
            let name = tag.trim_start_matches('/').split([' ', '/']).next().unwrap();
            if tag.starts_with('/') { assert_eq!(open.pop(), Some(name.to_string()), "at </{name}> in {html}"); }
            else if !tag.ends_with('/') && !["br", "input", "img"].contains(&name) { open.push(name.to_string()); }
        }
        assert!(open.is_empty(), "{open:?}");
    }

    #[test]
    fn what_keeps_a_part_from_being_printed_comes_first() {
        let mut s = sample();
        s.tab = Tab::Prepare;
        s.check = serde_json::json!({"height": 256, "parts": [{"obj": 0, "name": "a.stl", "height": 300, "hangs": 500, "from": 20}]});
        s.strengths.values = serde_json::json!({"print": {}});
        s.notices = vec![Notice::new(Tone::Bad, "It could not be sliced", "Nothing to be sliced", &[])];
        for m in ["easy", "middle"] {
            s.choice.mode = m.into();
            let h = over(&s);
            sound(&h);
            assert!(h.find("Too tall for this printer").unwrap() < h.find("It could not be sliced").unwrap(), "{h}");
            assert!(h.contains("close-note:0") && !h.contains("close-note:1"), "the note that can be closed is still the first of its list");
            assert_eq!(h.contains("Part of it hangs"), m != "easy", "Easy says in its panel what can be printed all the same");
        }
    }
    #[test]
    fn the_printer_says_what_is_set_when_it_is_folded() {
        let mut s = sample();
        (s.choice.model, s.choice.nozzle) = ("A <1>".into(), "0.4".into());
        s.presets["printer"]["bed_type"] = serde_json::json!({"enabled": true, "value": 2, "types": [{"value": 1, "label": "Cool"}, {"value": 2, "label": "Textured <PEI>"}]});
        let h = prepare(&s);
        sound(&h);
        assert!(h.contains("Nozzle 0.4, Textured &lt;PEI&gt;") && h.contains(r#"class="details folded""#) && h.contains(r#"id="printer-fold" data-do="printer-fold" aria-expanded="false""#), "{h}");
        s.choice.machine_open = true;
        let h = prepare(&s);
        assert!(h.contains(r#"class="details""#) && h.contains(r#"aria-expanded="true" aria-label="Nozzle"#));
        // a printer without a choice of plates
        s.presets["printer"]["bed_type"] = Value::Null;
        assert!(prepare(&s).contains(r#"<small class="is-set">Nozzle 0.4</small>"#));
    }
    #[test]
    fn all_pictures_of_the_page_are_sound() {
        let mut s = sample();
        for tab in [Tab::Prepare, Tab::Preview, Tab::Design, Tab::Make] {
            for d in [None, Some(Dialog::Keys), Some(Dialog::Printer), Some(Dialog::Material(0)), Some(Dialog::Size), Some(Dialog::About), Some(Dialog::Ask("<i>".into(), "a <b>\nc".into(), vec![(1, "Yes".into())], Some(1)))] {
                s.tab = tab;
                s.dialog = d;
                sound(&format!("{}{}{}{}{}", head(&s), side(&s), over(&s), foot(&s), dialog(&s)));
            }
        }
        for p in [Phase::Starting, Phase::FirstPrinter, Phase::Never("x".into(), "y".into())] { s.phase = p; sound(&format!("{}{}{}{}", head(&s), side(&s), over(&s), foot(&s))); }
        let empty = State::default();
        sound(&format!("{}{}{}{}", head(&empty), side(&empty), over(&empty), foot(&empty)));
        s = State { phase: Phase::Ready, ..Default::default() };
        sound(&format!("{}{}{}", head(&s), side(&s), over(&s)));
    }

    #[test]
    fn the_numbers_of_another_plate_are_not_shown() {
        let mut s = sample();
        s.choice.mode = "pro".into();
        s.preview = serde_json::json!({"plate": 0, "layers": [0.2, 0.4], "layer_range": [0, 1], "full_range": [0, 9], "view_range": [0, 9], "roles": [{"role": 2, "time": 60.0}]});
        assert!(s.layer_heights().len() == 2 && moves(&s).is_some() && preview(&s).contains("Outer wall"));
        s.project["current_plate"] = serde_json::json!(1);
        assert!(s.layer_heights().is_empty() && moves(&s).is_none() && !preview(&s).contains("Outer wall"));
    }

    #[test]
    fn names_from_files_stay_text() {
        let h = side(&sample());
        assert!(h.contains("&lt;b&gt;part&lt;/b&gt;") && !h.contains("<b>part"));
    }

    #[test]
    fn the_main_action_is_what_comes_next() {
        let mut s = sample();
        assert!(main_action(&s, "").contains(SAVE));
        s.result = Value::Null;
        assert!(main_action(&s, "").contains(r#"data-do="slice">"#));
        s.slicing = Some(41.7);
        assert!(main_action(&s, "").contains("Stop, 42 %"));
        s.slicing = None;
        s.project["objects"] = serde_json::json!([]);
        assert!(main_action(&s, "").contains("disabled"));
    }

    #[test]
    fn every_control_has_a_name() {
        let mut s = sample();
        s.dialog = Some(Dialog::Printer);
        for t in format!("{}{}{}", head(&s), side(&s), dialog(&s)).split("<button").skip(1) {
            let b = t.split("</button>").next().unwrap();
            let text: String = b.split('<').map(|x| x.split('>').nth(1).unwrap_or("")).collect();
            assert!(b.contains("aria-label") || !text.trim().is_empty(), "{b}");
        }
    }
}
