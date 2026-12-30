//! The state as HTML. Every control says in `data-do` what it does; `page` hands that on. Text from outside goes through `esc`.
use crate::{
    APP,
    draw::{dome, icon, mark, strength},
    state::{Dialog, LINES, Phase, State, Tab},
    words::{Notice, Tone, clock, escape as esc, megabytes, number, printer_name, short_preset},
};
use serde_json::Value;

/// what the preview's colors stand for (libvgcode's EViewType)
pub const BY_LINE: i64 = 1;
pub const BY_MATERIAL: i64 = 2;

fn part_name(v: &Value) -> String {
    let n = v["name"].as_str().unwrap_or("Part");
    esc(n.strip_suffix(".stl").or(n.strip_suffix(".STL")).or(n.strip_suffix(".obj")).unwrap_or(n))
}

fn on(yes: bool) -> &'static str {
    if yes { "true" } else { "false" }
}

/// The bar at the top: name, workspaces, the one main action.
pub fn head(s: &State) -> String {
    let tab = |t: Tab, id: &str, name: &str, ic: &str, off: bool| {
        format!(r#"<button role="tab" id="tab-{id}" aria-controls="side" aria-selected="{}" data-do="tab:{id}"{}>{}<span>{name}</span></button>"#, on(s.tab == t), if off { " disabled" } else { "" }, icon(ic))
    };
    format!(
        r#"<div class="brand">{}<b>{APP}</b></div><nav role="tablist" aria-label="Workspaces">{}{}</nav><span class="gap"></span>{}<button class="quiet square" id="about" data-do="about" aria-label="About this page">{}</button>{}"#,
        mark(),
        tab(Tab::Prepare, "prepare", "Prepare", "layers", false),
        tab(Tab::Preview, "preview", "Preview", "preview", !s.sliced()),
        r#"<button class="quiet square" id="shade" data-do="shade" aria-label="Light or dark">"#.to_string() + &icon("theme") + "</button>",
        icon("info"),
        main_action(s, "")
    )
}

/// Slice, or stop, or save: whatever comes next.
pub fn main_action(s: &State, id: &str) -> String {
    if s.slicing.is_some() && s.stopping {
        return format!(r#"<button class="main stop" id="go{id}" disabled><span>Stopping</span></button>"#);
    }
    if let Some(p) = s.slicing {
        return format!(r#"<button class="main stop" id="go{id}" data-do="stop"><i style="width:{p:.0}%"></i>{}<span>Stop, {p:.0} %</span></button>"#, icon("close"));
    }
    if s.sliced() {
        return format!(r#"<button class="main" id="go{id}" data-do="save">{}<span>Save print file</span></button>"#, icon("save"));
    }
    format!(r#"<button class="main" id="go{id}" data-do="slice"{}>{}<span>Slice</span></button>"#, if s.can_slice() { "" } else { " disabled" }, icon("slice"))
}

/// The bar at the bottom of a phone.
pub fn foot(s: &State) -> String {
    let t = |t: Tab, id: &str, name: &str, sub: String, off: bool| format!(r#"<button aria-pressed="{}" id="foot-{id}" data-do="tab:{id}"{}><b>{name}</b><small>{sub}</small></button>"#, on(s.tab == t), if off { " disabled" } else { "" });
    let n = s.parts().len();
    format!(
        r#"{}<nav aria-label="Steps">{}{}</nav>"#,
        main_action(s, "2"),
        t(Tab::Prepare, "prepare", "Prepare", match n { 0 => "No model".into(), 1 => "1 part".into(), n => format!("{n} parts") }, false),
        t(Tab::Preview, "preview", "Preview", if s.sliced() { clock(s.result["time"].as_f64().unwrap_or(0.)) } else { "Not sliced".into() }, !s.sliced())
    )
}

pub fn side(s: &State) -> String {
    let body = match &s.phase {
        Phase::Starting => format!(r#"<section class="wait" aria-busy="true"><p>{}</p><p class="q">The first visit fetches about 8 MB, later visits start from this device.</p></section>"#, esc(s.busy.as_deref().unwrap_or("Starting"))),
        Phase::FirstPrinter => r#"<section class="wait"><h2>Which printer?</h2><p class="q">This is asked once and stays on this device.</p><button class="main" id="choose" data-do="printer">Choose a printer</button></section>"#.into(),
        Phase::Never(t, x) => format!(r#"<section class="wait" role="alert"><h2>{}</h2><p>{}</p></section>"#, esc(t), esc(x)),
        Phase::Ready if s.tab == Tab::Preview => preview(s),
        Phase::Ready => prepare(s),
    };
    body + &legal()
}

/// at the end of every panel: what it is, that nothing is sent, and where the source is
fn legal() -> String {
    format!(r#"<footer class="q">{APP}. No account, no tracking: models, settings and print files stay on this device. <b>Early test version:</b> no print has been made with it yet. Look at the preview, and stay with the printer for the first prints. Free software (AGPL-3.0): <a href="source.html">source and licenses</a></footer>"#)
}

fn group(id: &str, title: &str, sub: &str, body: &str) -> String {
    format!(r#"<section aria-labelledby="h-{id}"><h2 id="h-{id}">{title}{}</h2>{body}</section>"#, if sub.is_empty() { String::new() } else { format!(" <small>{sub}</small>") })
}

fn prepare(s: &State) -> String {
    let mut o = String::new();
    // what is printed
    let slots = s.slots();
    let mut list = String::new();
    for (i, p) in s.parts().iter().enumerate().filter(|(_, p)| s.here(p)) {
        let size: Vec<String> = p["size"].as_array().map(|a| a.iter().map(|v| number(v.as_f64().unwrap_or(0.), 1)).collect()).unwrap_or_default();
        let e = p["extruder"].as_u64().unwrap_or(0).max(1);
        let slot = if slots.len() > 1 {
            let opts: String = slots.iter().enumerate().map(|(k, f)| format!(r#"<option value="{}"{}>{} {}</option>"#, k + 1, if e == k as u64 + 1 { " selected" } else { "" }, k + 1, esc(f["type"].as_str().unwrap_or("")))).collect();
            let c = slots.get(e as usize - 1).and_then(|f| f["color"].as_str()).unwrap_or("#888888");
            format!(r#"<label class="slot"><i style="background:{}"></i><select id="part-slot-{i}" data-do="part-slot:{i}" aria-label="Material of {}">{opts}</select></label>"#, esc(c), part_name(p))
        } else {
            String::new()
        };
        list += &format!(
            r#"<li{}><button class="name" id="part-{i}" data-do="pick:{i}" aria-pressed="{}"><b>{}</b><small>{} mm</small></button>{slot}<button class="quiet square" id="part-del-{i}" data-do="remove:{i}" aria-label="Remove {}">{}</button></li>"#,
            if s.chosen(i) { " class=\"on\"" } else { "" }, on(s.chosen(i)), part_name(p), size.join(" × "), part_name(p), icon("trash")
        );
    }
    let open = format!(r#"<button class="wide" id="open" data-do="open">{}<span>{}</span></button>"#, icon("folder"), if list.is_empty() { "Open a model" } else { "Add a model" });
    let plates = if s.plates() < 2 { String::new() } else {
        format!(r#"<label class="plates">Plate shown<select id="plate" data-do="plate">{}</select></label>"#, (0..s.plates()).map(|i| format!(r#"<option value="{i}"{}>{} of {}</option>"#, if i == s.plate() { " selected" } else { "" }, i + 1, s.plates())).collect::<String>())
    };
    o += &group("model", "Model", "", &format!(r#"{plates}{}{open}<p class="q">STL, 3MF or OBJ. It stays on this device, nothing is sent anywhere.</p>"#, if list.is_empty() { String::new() } else { format!("<ul class=\"parts\">{list}</ul>") }));
    // the machine
    let pr = &s.presets["printer"];
    let (name, _) = printer_name(pr["name"].as_str().unwrap_or(""));
    let model = s.brands.iter().find(|b| b.id == s.choice.brand).and_then(|b| b.models.iter().find(|m| m.0 == s.choice.model));
    let nozzles: String = model.map(|m| m.1.iter().map(|n| format!(r#"<option{}>{}</option>"#, if *n == s.choice.nozzle { " selected" } else { "" }, esc(n))).collect()).unwrap_or_default();
    let mut machine = format!(
        r#"<button class="row" id="printer" data-do="printer">{}<span><b>{}</b><small>Change the printer</small></span>{}</button><div class="pair"><label>Nozzle<select id="nozzle" data-do="nozzle">{nozzles}</select></label>"#,
        icon("printer"), esc(if s.choice.model.is_empty() { &name } else { &s.choice.model }), icon("right")
    );
    let bed = &pr["bed_type"];
    if bed["enabled"] == true && bed["types"].as_array().is_some_and(|t| t.len() > 1) {
        let types: String = bed["types"].as_array().into_iter().flatten().map(|t| format!(r#"<option value="{}"{}>{}</option>"#, t["value"], if t["value"] == bed["value"] { " selected" } else { "" }, esc(t["label"].as_str().unwrap_or("")))).collect();
        machine += &format!(r#"<label>Plate type<select id="bed" data-do="bed">{types}</select></label>"#);
    }
    o += &group("printer", "Printer", "", &(machine + "</div>"));
    // material
    let mut m = String::new();
    for (i, f) in slots.iter().enumerate() {
        let label = short_preset(f["label"].as_str().unwrap_or("")).to_string();
        let color = f["color"].as_str().filter(|c| c.len() == 7).unwrap_or("#888888");
        m += &format!(
            r#"<div class="mat"><input type="color" id="color-{i}" data-do="color:{i}" value="{}" aria-label="Color of material {}"><button class="row" id="mat-{i}" data-do="material:{i}"><span><b>{}</b><small>{}</small></span>{}</button>{}</div>"#,
            esc(color), i + 1, esc(&label), if slots.len() > 1 { format!("Slot {}", i + 1) } else { esc(f["type"].as_str().unwrap_or("")) }, icon("right"),
            if slots.len() > 1 { format!(r#"<button class="quiet square" id="mat-del-{i}" data-do="slot-remove:{i}" aria-label="Remove material {}">{}</button>"#, i + 1, icon("minus")) } else { String::new() }
        );
    }
    if slots.len() < 4 {
        m += &format!(r#"<button class="wide" id="slot-add" data-do="slot-add">{}<span>Add a color</span></button>"#, icon("plus"));
        if slots.len() > 1 && s.bambu() { m += r#"<p class="q">The slots of the AMS are matched on the printer's screen when the print starts.</p>"#; }
    }
    o += &group("material", "Material", "", &m);
    // the choices of the easy mode
    let quality = s.quality();
    let cards: String = s.qualities().iter().map(|q| card("quality", &q.id, q.name, &format!("{:.2}", q.layer), "mm", quality.as_deref() == Some(&q.id), &dome(q.layer))).collect();
    o += &group("quality", "Quality", "Layer height", &format!(r#"<div class="cards" role="radiogroup" aria-labelledby="h-quality">{cards}</div>"#));
    let now = s.strength();
    let cards: String = s.strengths().iter().map(|&(id, name, w, i)| card("strength", id, name, &i.to_string(), "%", now == Some(id), &strength(w, i))).collect();
    o += &group("strength", "Strength", "Walls and infill", &format!(r#"<div class="cards" role="radiogroup" aria-labelledby="h-strength">{cards}</div>"#));
    let hang = s.check["parts"].as_array().into_iter().flatten().filter(|p| p["hangs"].as_f64().unwrap_or(0.) > 100.).map(|p| p["from"].as_f64().unwrap_or(0.)).min_by(|a, b| a.total_cmp(b));
    let sub = if s.parts().is_empty() { "Under what would print in the air".into() } else { hang.map_or("No large overhangs here".into(), |h| format!("Overhangs start at {} mm", number(h, 1))) };
    o += &format!(r#"<section><label class="switch"><span><b>Supports where needed</b><small>{sub}</small></span><input type="checkbox" role="switch" id="supports" data-do="supports"{}><i></i></label></section>"#, if s.supports() { " checked" } else { "" });
    o
}

fn card(group: &str, id: &str, name: &str, value: &str, unit: &str, chosen: bool, picture: &str) -> String {
    format!(r#"<label class="card"><input type="radio" name="{group}" id="{group}-{id}" data-do="{group}:{id}"{}>{picture}<span class="v">{value}<small> {unit}</small></span><span>{name}</span></label>"#, if chosen { " checked" } else { "" })
}

fn preview(s: &State) -> String {
    let r = &s.result;
    let f = |k: &str| r[k].as_f64().unwrap_or(0.);
    let fact = |name: &str, v: String, unit: &str| format!("<div><dt>{name}</dt><dd>{v}<small> {unit}</small></dd></div>");
    let mut o = format!(
        r#"<section><p class="big">{}</p><dl class="facts">{}{}{}</dl></section>"#,
        clock(f("time")), fact("Material", number(f("weight"), 1), "g"), fact("Length", number(f("filament_m"), 2), "m"), fact("Layers", number(f("layers"), 0), "")
    );
    let roles = s.preview["roles"].as_array().cloned().unwrap_or_default();
    let all: f64 = roles.iter().filter_map(|x| x["time"].as_f64()).sum();
    let mut rows: Vec<(f64, String)> = roles.iter().filter_map(|x| {
        let (_, name, role) = LINES.iter().find(|l| Some(l.0) == x["role"].as_i64())?;
        let t = x["time"].as_f64().unwrap_or(0.);
        let on_ = x["visible"] != false;
        Some((t, format!(r#"<li><button role="switch" aria-checked="{}" id="line-{}" data-do="line:{}"><i style="background:var(--{role})"></i><span>{name}</span><span>{}</span><span>{} %</span></button></li>"#, on(on_), x["role"], x["role"], clock(t), number(if all > 0. { t / all * 100. } else { 0. }, 0))))
    }).collect();
    rows.sort_by(|a, b| b.0.total_cmp(&a.0));
    let materials = s.preview["view_type"] == BY_MATERIAL;
    if s.slots().len() > 1 {
        let one = |id: &str, name: &str, yes: bool| format!(r#"<label><input type="radio" name="show" id="show-{id}" data-do="show:{id}"{}><span>{name}</span></label>"#, if yes { " checked" } else { "" });
        o += &format!(r#"<section><div class="seg" role="radiogroup" aria-label="What the colors show">{}{}</div></section>"#, one("materials", "Materials", materials), one("lines", "Kinds of lines", !materials));
    }
    if !rows.is_empty() {
        o += &group("lines", "Lines", "Press one to hide it", &format!("<ul class=\"lines{}\">{}</ul>", if materials { " plain" } else { "" }, rows.into_iter().map(|r| r.1).collect::<String>()));
    }
    let how = if s.bambu() {
        "Save it to the microSD card, put the card into the printer and choose the file under Print Files. For several colors the printer asks which slot holds which."
    } else {
        "Save it to the card or stick your printer reads, or upload it on the printer's own page."
    };
    o + &format!(r#"<section><button class="wide" id="save-project" data-do="save-project">{}<span>Save the project (3MF)</span></button><p class="q">{how}</p></section>"#, icon("folder"))
}

/// What lies over the 3D view: an invitation while it is empty, tools, warnings.
pub fn over(s: &State) -> String {
    let mut o = String::new();
    if s.phase == Phase::Ready && s.tab == Tab::Prepare {
        if s.parts().is_empty() && s.busy.is_none() {
            o += &format!(r#"<button class="drop" id="drop" data-do="open">{}<b>Open a model or drop it here</b><small>STL, 3MF, OBJ. It stays on this device.</small></button>"#, icon("onplate"));
        } else if !s.parts().is_empty() {
            let t = |id: &str, name: &str, ic: &str| format!(r#"<button id="tool-{id}" data-do="{id}">{}<span>{name}</span></button>"#, icon(ic));
            o += &format!(r#"<div class="tools" role="toolbar" aria-label="Tools">{}{}{}{}{}{}</div>"#, t("laydown", "Lay flat", "layflat"), t("turn:z", "Turn", "turn"), t("turn:x", "Tip over", "steps"), t("size", "Size", "size"), t("copy", "Copy", "copies"), t("arrange", "Arrange", "arrange"));
        }
    }
    let mut n = s.notices.clone();
    if s.phase == Phase::Ready && s.tab == Tab::Prepare && s.slicing.is_none() { n.extend(crate::words::plate_notices(&s.check, s.supports())); }
    if s.phase == Phase::Ready && s.tab == Tab::Preview {
        n.extend(crate::words::slice_notices(&s.result["warnings"], s.supports()));
    }
    if !n.is_empty() { o += &format!(r#"<div class="notes">{}</div>"#, n.iter().enumerate().map(|(i, x)| note(i, x, i < s.notices.len())).collect::<String>()); }
    if let Some(b) = s.busy.as_ref().filter(|_| s.phase == Phase::Ready) { o += &format!(r#"<p class="busy">{}</p>"#, esc(b)); }
    o
}

fn note(i: usize, n: &Notice, closes: bool) -> String {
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

pub fn dialog(s: &State) -> String {
    let frame = |title: &str, body: String| format!(r#"<header><h2 id="dialog-title">{title}</h2><button class="quiet square" id="dialog-close" data-do="close" aria-label="Close">{}</button></header>{body}"#, icon("close"));
    let field = |what: &str| format!(r#"<label class="find">{}<input type="search" id="query" data-do="query" value="{}" placeholder="{what}" aria-label="{what}" autocomplete="off" spellcheck="false" aria-controls="hits"></label>"#, icon("search"), esc(&s.query));
    match &s.dialog {
        None => String::new(),
        Some(Dialog::Printer) => frame("Choose your printer", field("Name or brand") + r#"<div id="hits">"# + &printer_hits(s) + "</div>"),
        Some(Dialog::Material(_)) => frame("Material", field("Name, kind or maker") + r#"<div id="hits">"# + &material_hits(s) + "</div>"),
        Some(Dialog::Size) => frame("Size", format!(r#"<label class="line">Percent of what it is now<input id="query" data-do="query" inputmode="decimal" value="{}" placeholder="100" autocomplete="off" aria-controls="hits"></label><div id="hits">{}</div>"#, esc(&s.query), size_hits(s))),
        Some(Dialog::About) => frame(APP, about(s)),
        Some(Dialog::Ask(title, text, buttons)) => frame(&esc(title), format!(r#"<p class="ask">{}</p><p class="answers">{}</p>"#, esc(text).replace('\n', "<br>"), buttons.iter().map(|(id, l)| format!(r#"<button id="answer-{id}" data-do="answer:{id}">{}</button>"#, esc(l))).collect::<String>())),
    }
}

pub fn printer_hits(s: &State) -> String {
    let hits = s.printers();
    if hits.is_empty() { return r#"<p class="q" role="status">No printer with that name. "Custom Printer" has plain ones for Klipper, Marlin and RepRap firmware.</p>"#.into(); }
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
        let size: Vec<String> = p["size"].as_array().map(|a| a.iter().map(|v| number(v.as_f64().unwrap_or(0.) * f, 1)).collect()).unwrap_or_default();
        format!("<li><span>{}</span><small>{} mm</small></li>", part_name(p), size.join(" × "))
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
    format!("<ul>{}</ul>", hits.iter().take(400).enumerate().map(|(i, m)| {
        let name = m["name"].as_str().unwrap_or("");
        format!(r#"<li><button id="hit-{i}" data-do="take-material" data-name="{}"{}><span>{}</span><small>{}</small></button></li>"#, esc(name), if name == now { r#" aria-current="true""# } else { "" }, esc(short_preset(m["label"].as_str().unwrap_or(name))), esc(m["filament_type"].as_str().unwrap_or("")))
    }).collect::<String>())
}

fn about(s: &State) -> String {
    let schemes: String = crate::scheme::SEEDS.iter().map(|x| format!(r#"<option value="{}"{}>{}</option>"#, x.id, if x.id == s.choice.scheme { " selected" } else { "" }, x.name)).collect();
    let bytes: f64 = s.brands.iter().map(|b| b.bytes).sum();
    format!(
        r#"<p>Models are opened, sliced and saved on this device. The page sends nothing: no account, no counting of visits.</p>
<label class="line">Colors<select id="scheme" data-do="scheme">{schemes}</select></label>
<p class="q">{} {} The presets of all {} brands are {}.</p>
<p class="q">Not in the page yet: STEP files, painting, cutting, sending to a printer over the network. The program for tablets and computers has them.</p>
<p class="q">Free software under the AGPL-3.0, built on OrcaSlicer, Bambu Studio, PrusaSlicer and Slic3r. <a href="source.html">Source and licenses</a></p>"#,
        if s.threads > 1 { format!("Slices on {} threads.", s.threads) } else { "Slices on one thread, because this browser does not share memory between threads here. It works, but slower.".into() },
        if s.offline { "Works without a network." } else { "Not stored for use without a network yet." }, s.brands.len(), megabytes(bytes)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::sample;

    /// Every opened element is closed, in order; no id twice.
    fn sound(html: &str) {
        let (mut open, mut ids) = (vec![], std::collections::HashSet::new());
        for t in html.split('<').skip(1) {
            let tag = t.split('>').next().unwrap();
            if let Some(id) = tag.split(" id=\"").nth(1).and_then(|x| x.split('"').next()) { assert!(ids.insert(id.to_string()), "twice: {id}"); }
            let name = tag.trim_start_matches('/').split([' ', '/']).next().unwrap();
            if tag.starts_with('/') { assert_eq!(open.pop(), Some(name.to_string()), "at </{name}> in {html}"); }
            else if !tag.ends_with('/') && !["br", "input", "img"].contains(&name) { open.push(name.to_string()); }
        }
        assert!(open.is_empty(), "{open:?}");
    }

    #[test]
    fn all_pictures_of_the_page_are_sound() {
        let mut s = sample();
        for tab in [Tab::Prepare, Tab::Preview] {
            for d in [None, Some(Dialog::Printer), Some(Dialog::Material(0)), Some(Dialog::Size), Some(Dialog::About), Some(Dialog::Ask("<i>".into(), "a <b>\nc".into(), vec![(1, "Yes".into())]))] {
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
    fn names_from_files_stay_text() {
        let h = side(&sample());
        assert!(h.contains("&lt;b&gt;part&lt;/b&gt;") && !h.contains("<b>part"));
    }

    #[test]
    fn the_main_action_is_what_comes_next() {
        let mut s = sample();
        assert!(main_action(&s, "").contains("Save print file"));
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
