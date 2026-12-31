//! Several presets of one's own in one file, to hand on or to keep: a printer with all that belongs to it, a filament for all its printers, or plain
//! ZIP files of one kind. What is in them is the engine's doing (`bundle.*`), and every version of the program opens them. And the way back: such files,
//! and single presets, are taken apart by `lookkit/src/preset_files.rs`, in the app too, and the picture of the plate is kept with those the person
//! chose.
use crate::{state::State, words::escape as esc};
use serde_json::Value;
use std::fmt::Write;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bundle {
    /// what the engine has for each kind of file
    pub v: Value,
    pub kind: String,
    /// the names that are left out of a ZIP file; everything is in at first
    pub without: Vec<String>,
    /// a printer or a material with everything is a file by itself: which one
    pub one: usize,
    /// with the picture and the model of the printer's plate
    pub plate: bool,
    /// files that were opened and are for another printer than the one that is set
    pub waits: Option<Waits>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Waits {
    pub brand: String,
    pub model: String,
    pub nozzle: String,
    /// the printer in the files, when there is one: it is what the person wants to use
    pub printer: Option<String>,
    pub files: Vec<(String, Vec<u8>)>,
    /// what came the first time
    pub came: Vec<[String; 2]>,
}
/// The kinds, in words of the page: (the engine's name, what it is called, what is in it).
const KINDS: [(&str, &str, &str); 5] = [
    ("preset_bundle", "A printer with everything", "The printer, and your materials and print presets that fit it."),
    ("filament_bundle", "A material with everything", "Your presets of this material, for all printers."),
    ("printer_preset", "Printers", "All your printers, or some of them."),
    ("filament_preset", "Materials", "All your materials, or some of them."),
    ("process_preset", "Print presets", "Your print presets, by the printer they are for."),
];
fn items<'a>(b: &'a Bundle, kind: &str) -> Vec<&'a str> {
    b.v["types"].as_array().into_iter().flatten().find(|t| t["key"] == kind).and_then(|t| t["items"].as_array()).into_iter().flatten().filter_map(Value::as_str).collect()
}
/// A file for one, not a ZIP file for several.
fn single(kind: &str) -> bool { kind.ends_with("_bundle") }
/// The names that go in.
pub fn chosen(b: &Bundle) -> Vec<String> {
    if single(&b.kind) { return items(b, &b.kind).get(b.one).map(|n| n.to_string()).into_iter().collect() }
    items(b, &b.kind).into_iter().filter(|n| !b.without.iter().any(|w| w == n)).map(str::to_string).collect()
}
/// The first kind there is something for.
pub fn first(b: &Bundle) -> String {
    KINDS.iter().find(|k| !items(b, k.0).is_empty()).map_or("", |k| k.0).into()
}

pub fn dialog(s: &State) -> (String, String) {
    let b = &s.bundle;
    let mut o = String::from(r#"<div class="for bundle">"#);
    if b.kind.is_empty() { return ("Several presets in one file".into(), o + "<p>There are no presets of your own yet. Change a setting and save it as a preset first.</p></div>") }
    o += r#"<div class="kinds" role="radiogroup" aria-label="What goes into the file">"#;
    for (key, name, line) in KINDS {
        let n = items(b, key).len();
        if n == 0 { continue }
        let _ = write!(o, r#"<label class="kind"><input type="radio" name="bundle-kind" id="bundle-{key}" data-do="bundle:kind:{key}"{}><span><b>{name}</b><small>{line}</small></span></label>"#, if key == b.kind { " checked" } else { "" });
    }
    o += "</div>";
    let l = items(b, &b.kind);
    if l.len() > 1 {
        o += if single(&b.kind) { "<h3>Which one</h3>" } else { "<h3>Which ones</h3>" };
        if single(&b.kind) { let _ = write!(o, r#"<select id="bundle-one" data-do="bundle:one" aria-label="Which one">{}</select>"#, l.iter().enumerate().map(|(i, n)| format!(r#"<option value="{i}"{}>{}</option>"#, if i == b.one { " selected" } else { "" }, esc(n))).collect::<String>()); }
        else { for (i, n) in l.iter().enumerate() { let _ = write!(o, r#"<label class="check"><span>{}</span><span class="tick"><input type="checkbox" id="bundle-item-{i}" data-do="bundle:item:{i}"{}></span></label>"#, esc(n), if b.without.iter().any(|w| w == n) { "" } else { " checked" }); } }
    } else if let Some(n) = l.first() { let _ = write!(o, "<p>In the file: <b>{}</b></p>", esc(n)); }
    if b.kind == "preset_bundle" { let _ = write!(o, r#"<label class="check"><span>With the picture and the model of its plate</span><span class="tick"><input type="checkbox" id="bundle-plate" data-do="bundle:plate"{}></span></label>"#, if b.plate { " checked" } else { "" }); }
    let _ = write!(o, r#"<p class="answers"><button id="bundle-save" data-do="bundle:save"{}>Save the file</button><button id="bundle-no" data-do="own-presets">Back</button></p><p class="q">Addresses and passwords of printers in the network are left out.</p></div>"#, if chosen(b).is_empty() { " disabled" } else { "" });
    ("Several presets in one file".into(), o)
}

#[cfg(target_arch = "wasm32")]
pub use on_page::{act, take};
#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use crate::{preset_files::{Here, Model, PLATE, again, open, said}, page::{App, ask, call, dialog as show, download, job, keep_presets, look, lost, refresh, render, set_printer, with, with_note}, state::{Along, Dialog}, words::{Notice, Tone}};
    use js_sys::{Object, Reflect, Uint8Array};
    use serde_json::json;
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;

    const FOLDER: &str = "/out/bundle";
    /// What lies in the folder now: (name, content). Read files go.
    async fn taken() -> Result<Vec<(String, Vec<u8>)>, String> {
        let all = ask(vec![("type", "folder".into()), ("root", FOLDER.into()), ("have", js_sys::Array::new().into())], None).await?;
        let mut out = vec![];
        for k in Object::keys(all.unchecked_ref::<Object>()).iter().filter_map(|k| k.as_string()) {
            let data = Reflect::get(&all, &k.as_str().into()).map_err(|_| "The file could not be read.")?;
            out.push((k.clone(), Uint8Array::new(&data).to_vec()));
            let _ = ask(vec![("type", "remove".into()), ("path", format!("{FOLDER}/{k}").into())], None).await;
        }
        Ok(out)
    }
    /// Files with presets, chosen or dropped on the page.
    pub fn take(files: Vec<web_sys::File>) {
        if files.is_empty() { return }
        show(None);
        job("Opening the presets", async move {
            let mut l = vec![];
            for f in &files {
                let data = JsFuture::from(f.array_buffer()).await.map_err(|_| format!("{} could not be read.", f.name()))?;
                l.push((f.name(), Uint8Array::new(&data).to_vec()));
            }
            take_in(l, None).await
        });
    }
    /// `came`: what came the first time, when the files are opened again on their printer
    async fn take_in(files: Vec<(String, Vec<u8>)>, came: Option<Vec<[String; 2]>>) -> Result<(), String> {
        let first = came.is_none();
        let mut found = open(files.clone(), crate::own_plate::FOLDER, crate::own_plate::FOLDER)?;
        keep_presets().await?;
        // a plate's file that is only said to be here
        for p in &mut found.presets {
            for (key, ..) in PLATE {
                let Some(name) = p[key].as_str().and_then(|n| n.strip_prefix(crate::own_plate::FOLDER)).map(str::to_string) else { continue };
                if found.plates.iter().any(|f| f.0 == name) { continue }
                let here = ask(vec![("type", "folder".into()), ("root", crate::own_plate::FOLDER.into()), ("have", js_sys::Array::of1(&name.as_str().into()).into())], None).await?;
                if !Reflect::has(&here, &name.as_str().into()).unwrap_or(false) { p[key] = "".into(); }
            }
        }
        let list = |a: &App| a.s.own.as_array().into_iter().flatten().map(|p| [&p["kind"], &p["name"], &p["mark"]].map(|v| v.as_str().unwrap_or("").to_string())).collect::<Vec<Here>>();
        let before = with(|a| list(a));
        // the second time what was left out the first time, and what came then: now it is based on the preset it belongs to
        let taken: Vec<usize> = came.map_or_else(|| (0..found.presets.len()).collect(), |c| again(&found.presets, &before, &c));
        // without its picture a plate is still a plate
        for (name, data) in found.plates { let _ = crate::own_plate::store(name, Uint8Array::from(&data[..]).buffer().into()).await; }
        let mut paths = vec![];
        for (i, p) in found.presets.iter().enumerate().filter(|(i, _)| taken.contains(i)) {
            let path = format!("/in/preset {i}.json");
            let data: JsValue = Uint8Array::from(p.to_string().as_bytes()).buffer().into();
            ask(vec![("type", "write".into()), ("path", path.as_str().into()), ("data", data.clone())], Some(data)).await?;
            paths.push(path);
        }
        // of those in use, the ones without a change: afterwards they are as the file says
        let used: Vec<(&str, String)> = with(|a| crate::settings::TABS.iter().filter(|t| a.s.changes(t.0).is_empty()).map(|t| (t.0, a.s.conf[t.0]["preset"].as_str().unwrap_or("").to_string())).collect());
        let r = call("configs.import", json!({"paths": paths, "overwrite": !first})).await;
        for p in &paths { let _ = ask(vec![("type", "remove".into()), ("path", p.as_str().into())], None).await; }
        r?;
        let kept = keep_presets().await?;
        let after = with(|a| list(a));
        for (kind, name) in &used { if after.iter().any(|n| n[0] == *kind && n[1] == *name && !before.contains(n)) { call("presets.discard", json!({"type": kind})).await?; } }
        refresh().await?;
        let s = with(|a| {
            let models: Vec<Model> = a.s.brands.iter().flat_map(|b| b.models.iter().map(|m| (b.id.clone(), m.0.clone(), m.1.clone()))).collect();
            said(&found.presets, &before, &after, &models, (&a.s.choice.model, &a.s.choice.nozzle), first)
        });
        let only_here = if kept || s.warn { "" } else { " This browser does not let the page keep them: they are gone when you close it." };
        let mut note = Notice::new(if s.warn { Tone::Warn } else { Tone::Info }, s.title, s.text + only_here, &[]);
        // with a way on, the list would only be in front of it
        if s.to.is_some() { note.fixes.push(("bundle:switch".into(), s.button)); } else { show(Some(Dialog::Own)); }
        let (printer, came) = (s.printer, s.came);
        with(|a| a.s.bundle.waits = s.to.map(|(brand, model, nozzle)| Waits { brand, model, nozzle, printer, files, came }));
        with_note(note);
        Ok(())
    }
    /// The printer the files are for, then the files once more, then the printer that is in them.
    fn switch() {
        if with(|a| a.s.bundle.waits.is_none()) || lost(&["printer", "filament", "print"], "bundle:switch", "") { return }
        let Some(w) = with(|a| a.s.bundle.waits.take()) else { return };
        with(|a| a.s.notices.retain(|n| !n.fixes.iter().any(|f| f.0 == "bundle:switch")));
        job("Choosing the printer", async move {
            set_printer(w.brand, w.model, w.nozzle, None, Along::Nozzle).await?;
            take_in(w.files, Some(w.came)).await?;
            if let Some(name) = w.printer.filter(|n| with(|a| a.s.own.as_array().is_some_and(|l| l.iter().any(|p| p["name"] == n.as_str() && p["kind"] == "printer")))) {
                crate::strengths::select(json!({"type": "printer", "name": name, "force": true})).await?;
                refresh().await?;
                keep_presets().await?;
                look(json!({"do": "zoom_to", "name": "plate"}));
                render();
            }
            Ok(())
        });
    }
    pub fn act(rest: &str, value: &str) {
        let (verb, rest) = rest.split_once(':').unwrap_or((rest, ""));
        match verb {
            "open" => job("", async { let v = call("bundle.state", json!({})).await?; with(|a| { let mut b = Bundle { v, plate: true, waits: a.s.bundle.waits.take(), ..Bundle::default() }; b.kind = first(&b); a.s.bundle = b; }); show(Some(Dialog::Bundle)); Ok(()) }),
            "kind" => { with(|a| { a.s.bundle.kind = rest.into(); a.s.bundle.without.clear(); a.s.bundle.one = 0; }); render() }
            "item" => { with(|a| { let b = &mut a.s.bundle; let Some(n) = rest.parse::<usize>().ok().and_then(|i| items(b, &b.kind).get(i).map(|n| n.to_string())) else { return }; if value == "true" { b.without.retain(|w| *w != n) } else { b.without.push(n) } }); render() }
            "switch" => switch(),
            "one" => { with(|a| a.s.bundle.one = value.parse().unwrap_or(0)); render() }
            "plate" => { with(|a| a.s.bundle.plate = value == "true"); render() }
            "save" => {
                let b = with(|a| a.s.bundle.clone());
                show(None);
                job("Writing the file", async move {
                    let _ = taken().await;   // left there by one that went wrong
                    let r = call("bundle.export", json!({"type": b.kind, "items": chosen(&b), "dir": FOLDER, "include_bed": b.plate})).await?;
                    let l = taken().await?;
                    let Some((name, data)) = l.into_iter().next().filter(|_| r["ok"] == true) else { return Err(format!("The file could not be written: {}", r["message"].as_str().unwrap_or(""))) };
                    download(&Uint8Array::from(&data[..]).into(), &name)?;
                    with_note(Notice::new(Tone::Info, "Saved", format!("{name}. \u{201c}Open a preset file\u{201d} under \u{201c}My presets\u{201d} takes it in again, here and in the program for tablets and computers."), &[]));
                    Ok(())
                });
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{state::tests::sample, view::tests::sound};
    use serde_json::json;

    #[test]
    fn only_what_there_is() {
        let mut s = sample();
        s.bundle.v = json!({"types": [{"key": "preset_bundle", "items": []}, {"key": "filament_bundle", "items": ["a<b", "c"]}, {"key": "process_preset", "items": ["x"]}]});
        s.bundle.kind = first(&s.bundle);
        assert_eq!((s.bundle.kind.as_str(), chosen(&s.bundle)), ("filament_bundle", vec!["a<b".to_string()]));
        s.bundle.one = 1;
        assert_eq!(chosen(&s.bundle), ["c"]);
        let (_, o) = dialog(&s);
        sound(&o);
        assert!(!o.contains("bundle-preset_bundle") && o.contains("bundle-process_preset") && !o.contains("a<b") && !o.contains("bundle-plate"));
        s.bundle.kind = "process_preset".into();
        assert_eq!(chosen(&s.bundle), ["x"]);
        s.bundle.without = vec!["x".into()];
        assert!(dialog(&s).1.contains(r#"id="bundle-save" data-do="bundle:save" disabled"#));
        s.bundle = Bundle::default();
        sound(&dialog(&s).1);
        assert!(dialog(&s).1.contains("no presets of your own"));
    }
}
