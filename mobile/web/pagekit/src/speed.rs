//! "How fast is this device?": a window of its own ("?measure") that starts the page as a visit does, slices a 3DBenchy, turns the preview, builds a
//! small design, and says how long each of it took. It reads nothing of the person's and keeps nothing, and nothing is sent: the numbers are on the
//! screen and can be copied.
use crate::words::{escape as esc, number};
use serde_json::Value;
use std::fmt::Write;

/// What is measured, in this order: the key and what it is called.
pub const STEPS: [(&str, &str); 6] = [("start", "Start of the page"), ("core", "One core of the processor"), ("slice", "3DBenchy: open and slice"), ("turn", "Turning the preview"), ("design", "Design tool"), ("memory", "Memory (the browser takes a minute for that)")];

/// A time: below a second in milliseconds, above with one decimal.
pub fn time(ms: f64) -> String {
    if !ms.is_finite() || ms < 0. { "–".into() } else if ms < 995. { format!("{} ms", number(ms, 0)) } else if ms < 99_500. { format!("{} s", number(ms / 1000., 1)) } else { format!("{} min", number(ms / 60_000., 1)) }
}
fn f(v: &Value, k: &str) -> f64 { v[k].as_f64().unwrap_or(f64::NAN) }
fn mb(v: f64) -> String { if v.is_finite() { format!("{} MB", number(v, 0)) } else { "not told by this browser".into() } }

/// The results as lines: (what, value). What was not reached is left out.
pub fn lines(v: &Value) -> Vec<(String, String)> {
    let mut o: Vec<(String, String)> = vec![];
    let mut line = |a: &str, b: String| o.push((a.into(), b));
    let d = &v["device"];
    if d.is_object() {
        line("Device", format!("{} cores, {} of memory{}", number(f(d, "cores"), 0), if f(d, "gb") > 0. { format!("{} GB{}", number(f(d, "gb"), 1).trim_end_matches(".0"), if f(d, "gb") >= 8. { " or more" } else { "" }) } else { "an unknown amount".into() }, if d["touch"] == true { ", touch" } else { "" }));
        let each = number(f(d, "scale"), 2);
        let each = each.trim_end_matches('0').trim_end_matches('.');
        line("Window", format!("{} × {} points, {each} pixel{} for each", number(f(d, "width"), 0), number(f(d, "height"), 0), if each == "1" { "" } else { "s" }));
        line("Browser", d["browser"].as_str().unwrap_or("").into());
        line("Graphics", format!("{}{}", d["graphics"].as_str().filter(|t| !t.is_empty()).unwrap_or("not told by this browser"), if d["software"] == true { " (no graphics chip: the processor draws)" } else { "" }));
    }
    let s = &v["start"];
    if s.is_object() {
        line("Something to see after", time(f(s, "seen")));
        line("Engine there after", time(f(s, "engine")));
        line("Ready for a model after", time(f(s, "ready")));
        line("Came over the network", if f(s, "network") > 0.05 { format!("{} MB, so this was not a start from this device alone", number(f(s, "network"), 1)) } else { "nothing, all from this device".into() });
    }
    if let Some(c) = v["core"].as_f64() { line("One core", format!("{} million steps a second", number(c, 0))); }
    let s = &v["slice"];
    if s.is_object() {
        line("3DBenchy opened in", time(f(s, "open")));
        line("3DBenchy sliced in", format!("{} on {}", time(f(s, "slice")), if s["threads"] == 1 { "one thread".into() } else { format!("{} threads", s["threads"]) }));
        line("Layers shown after another", time(f(s, "shown")));
    }
    let t = &v["turn"];
    if t.is_object() {
        line("Preview while it turns", format!("{} pictures a second{}", number(f(t, "rate"), 0), if t["light"] == true { ", the lighter ones" } else { "" }));
        if f(t, "full") > 0. { line("One full picture takes", time(f(t, "full"))); }
    }
    let d = &v["design"];
    if d.is_object() {
        line("Design tool open after", time(f(d, "open")));
        line("A box", time(f(d, "box")));
        line("A new size", time(f(d, "size")));
    }
    let m = &v["memory"];
    if m.is_object() {
        line("Memory of the engine", mb(f(m, "engine")));
        line("Memory of the whole page", mb(f(m, "page")));
    }
    if v["hidden"] == true { line("Careful", "This window was not in front all the time. Browsers slow such windows down: measure once more.".into()); }
    if let Some(t) = v["trouble"].as_str() { line("It ended early", t.into()); }
    o
}
/// What "Copy" takes.
pub fn text(v: &Value) -> String {
    let mut o = format!("{} {} ({}), {}\n", crate::LITE, v["release"].as_str().unwrap_or(""), v["build"].as_str().unwrap_or(""), v["when"].as_str().unwrap_or(""));
    for (a, b) in lines(v) { let _ = writeln!(o, "{a}: {b}"); }
    o
}
/// Title and contents of the box.
pub fn dialog(v: &Value) -> (String, String) {
    let done = v["done"] == true;
    let mut o = String::from(r#"<div class="for speed">"#);
    if !done {
        o += r#"<p>This window measures by itself and keeps nothing. Leave it in front until it is done, a minute or two.</p><ol class="stages">"#;
        let at = STEPS.iter().position(|s| v["at"] == s.0).unwrap_or(0);
        for (i, (_, name)) in STEPS.iter().enumerate() { let _ = write!(o, r#"<li{}>{}<span>{name}</span></li>"#, if i == at { r#" aria-current="step""# } else { "" }, if i < at { crate::draw::icon("check") } else { r#"<i class="dot"></i>"#.into() }); }
        o += "</ol>";
    }
    if done {
        // with more threads, or with the usual number again: which one is quicker depends on how different the cores are
        let more = other_threads(v).map_or(String::new(), |n| format!(r#"<button class="wide" id="speed-threads" data-do="speed:threads:{n}">{}<span>Measure with {n} threads</span></button>"#, crate::draw::icon("gauge")));
        let _ = write!(o, r#"<button class="main" id="speed-copy" data-do="speed:copy">{}</button><button class="wide" id="speed-again" data-do="speed:again">{}<span>Measure once more</span></button>{more}<p class="q">The numbers are only here. Nothing was sent and nothing was kept; copy them if you want to show them to somebody.</p>"#, if v["copied"] == true { "Copied" } else { "Copy the numbers" }, crate::draw::icon("refresh"));
    }
    let l = lines(v);
    if !l.is_empty() { let _ = write!(o, r#"<dl class="facts" id="speed-facts">{}</dl>"#, l.iter().map(|(a, b)| format!("<dt>{}</dt><dd>{}</dd>", esc(a), esc(b))).collect::<String>()); }
    ("How fast is this device?".into(), o + "</div>")
}
/// Another number of threads that is worth a try on this device: all cores up to 8 when it was fewer, otherwise the usual 4.
pub fn other_threads(v: &Value) -> Option<u64> {
    let (cores, now) = (v["device"]["cores"].as_f64()? as u64, v["slice"]["threads"].as_u64()?);
    let most = cores.min(8);
    if now == 1 || most <= 4 { None } else if now < most { Some(most) } else { Some(4) }
}
/// A fixed amount of work for one core: so many steps of a simple mixing. The result is used, so that the compiler cannot leave it out.
pub fn work(steps: u32) -> u64 {
    let mut x = 0x9e37_79b9_7f4a_7c15_u64;
    for i in 0..steps { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x = x.wrapping_add(u64::from(i)); }
    x
}
pub fn middle(mut l: Vec<f64>) -> f64 {
    l.sort_by(f64::total_cmp);
    l.get(l.len() / 2).copied().unwrap_or(f64::NAN)
}
/// The choice the measuring begins with, the same everywhere.
pub fn choice() -> crate::state::Choice {
    crate::state::Choice { brand: "BBL".into(), model: "Bambu Lab A1".into(), nozzle: "0.4".into(), nozzle_sure: true, invited: true, ..Default::default() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::tests::sound;
    use serde_json::json;

    #[test]
    fn times() {
        assert_eq!([0.4, 12.6, 994., 996., 18_040., 99_000., 150_000., f64::NAN].map(time), ["0 ms", "13 ms", "994 ms", "1 s", "18 s", "99 s", "2.5 min", "–"]);
        assert_eq!(middle(vec![9., 1., 5.]), 5.);
        assert!(middle(vec![]).is_nan());
        assert_ne!(work(10), work(11));
    }

    #[test]
    fn from_nothing_to_all_numbers() {
        sound(&dialog(&json!({})).1);
        assert!(lines(&json!({})).is_empty());
        let v = json!({"release": "0.16.0", "build": "abc", "when": "1 Jan 2027", "done": true, "device": {"cores": 8, "gb": 4, "touch": true, "width": 1366, "height": 625, "scale": 1, "browser": "Chrome 147, ChromeOS", "graphics": "Mali <G52>", "software": false},
            "start": {"seen": 900., "engine": 1700., "ready": 6200., "network": 0.}, "core": 310.4, "slice": {"open": 800., "slice": 18_040., "shown": 1600., "threads": 4}, "turn": {"rate": 51.7, "light": true, "full": 130.}, "design": {"open": 2100., "box": 420., "size": 150.}, "memory": {"engine": 397.2, "page": 735.}});
        let t = text(&v);
        for w in ["OneSlicer Lite 0.16.0 (abc), 1 Jan 2027\n", "Device: 8 cores, 4 GB of memory, touch\n", "Window: 1366 × 625 points, 1 pixel for each\n", "3DBenchy sliced in: 18 s on 4 threads\n", "Preview while it turns: 52 pictures a second, the lighter ones\n", "Came over the network: nothing, all from this device\n", "Memory of the engine: 397 MB\n"] { assert!(t.contains(w), "{w}: {t}"); }
        let h = dialog(&v).1;
        sound(&h);
        assert!(h.contains("Mali &lt;G52&gt;") && h.contains("speed-copy") && !h.contains("aria-current"));
        assert!(h.contains(r#"data-do="speed:threads:8""#) && h.contains("Measure with 8 threads"));
        let of = |cores: f64, now: u64| other_threads(&json!({"device": {"cores": cores}, "slice": {"threads": now}}));
        assert_eq!([of(8., 4), of(16., 8), of(4., 4), of(8., 1), of(6., 4)], [Some(8), Some(4), None, None, Some(6)]);
        assert_eq!(other_threads(&json!({})), None);
        for (at, _) in STEPS { let h = dialog(&json!({"at": at, "core": 5})).1; sound(&h); assert!(h.contains("aria-current") && !h.contains("speed-copy")); }
        assert!(text(&json!({"memory": {"engine": 1}, "hidden": true, "trouble": "x"})).contains("Memory of the whole page: not told by this browser\nCareful: "));
    }
}

// ---- what it does; only in a browser ---------------------------------------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
pub use on_page::*;
#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use serde_json::json;
    use crate::{
        page::{act as press, ask, call, design_order, design_still, dialog as open_box, el, get, later, look, render, sleep, slice_this, window, with},
        state::{Dialog, Phase, Tab},
    };
    use js_sys::Array;
    use std::cell::{Cell, RefCell};
    use wasm_bindgen::{JsCast, JsValue, closure::Closure};
    use wasm_bindgen_futures::{JsFuture, spawn_local};

    thread_local! { static NOW: RefCell<Value> = const { RefCell::new(Value::Null) }; static ENGINE: Cell<f64> = const { Cell::new(f64::NAN) }; }

    /// Is this the window that measures?
    pub fn measuring() -> bool {
        window().location().search().is_ok_and(|q| q.trim_start_matches('?').split('&').any(|p| p == "measure"))
    }
    fn clock() -> f64 { window().performance().map_or(f64::NAN, |p| p.now()) }
    /// The engine is there.
    pub fn engine_there() { if ENGINE.get().is_nan() { ENGINE.set(clock()) } }
    fn put(key: &str, v: Value) {
        NOW.with_borrow_mut(|n| n[key] = v);
        show();
    }
    fn show() {
        let v = NOW.with_borrow(Value::clone);
        with(|a| a.s.dialog = Some(Dialog::Extra("speed".into(), v)));
        crate::page::dialog_anew();
        render();
    }
    fn at(step: &str) { put("at", json!(step)) }
    async fn until(what: &str, ms: f64, f: impl Fn() -> bool) -> Result<(), String> {
        let end = clock() + ms;
        while !f() {
            if with(|a| matches!(a.s.phase, Phase::Never(..))) { return Err("The engine does not start here.".into()) }
            if clock() > end { return Err(format!("{what} took longer than {}.", time(ms))) }
            sleep(20).await;
        }
        Ok(())
    }
    async fn picture() {
        let p = js_sys::Promise::new(&mut |ok, _| { let _ = window().request_animation_frame(&ok); });
        let _ = JsFuture::from(p).await;
    }
    async fn view_stats() -> Value {
        ask(vec![("type", "viewStats".into())], None).await.ok().and_then(|v| js_sys::JSON::stringify(&v).ok()).and_then(|t| t.as_string()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)
    }

    /// Begins with the page, before its engine.
    pub fn begin() {
        NOW.set(json!({"at": "start"}));
        show();
        let w = window();
        let c = Closure::wrap(Box::new(|| if window().document().is_some_and(|d| get(&d, "hidden") == true) { NOW.with_borrow_mut(|n| if n["done"] != true { n["hidden"] = json!(true) }) }) as Box<dyn FnMut()>);
        if let Some(d) = w.document() { let _ = d.add_event_listener_with_callback("visibilitychange", c.as_ref().unchecked_ref()); }
        c.forget();
        spawn_local(async {
            if let Err(e) = all().await { NOW.with_borrow_mut(|n| n["trouble"] = json!(e)); }
            let d = js_sys::Date::new_0();
            let when = d.to_locale_date_string("en-GB", &JsValue::UNDEFINED).as_string().unwrap_or_default();
            let (release, build) = with(|a| (a.s.release.clone(), a.s.build.clone()));
            NOW.with_borrow_mut(|n| { n["done"] = json!(true); n["when"] = json!(when); n["release"] = json!(release); n["build"] = json!(build); });
            show();
        });
    }
    async fn all() -> Result<(), String> {
        until("The start", 600e3, || with(|a| a.s.phase == Phase::Ready && a.s.busy.is_none())).await?;
        let ready = clock();
        let p = window().performance().ok_or("This browser has no clock for it.")?;
        let list = |f: &str, name: &str| -> Array { get(&p, f).dyn_into::<js_sys::Function>().ok().and_then(|g| g.call1(&p, &name.into()).ok()).and_then(|l| l.dyn_into().ok()).unwrap_or_default() };
        let seen = list("getEntriesByName", "first-contentful-paint").get(0);
        let network: f64 = list("getEntriesByType", "resource").iter().map(|e| get(&e, "transferSize").as_f64().unwrap_or(0.)).sum();
        let (w, nav) = (window(), window().navigator());
        let n = |o: &JsValue, k: &str| get(o, k).as_f64().unwrap_or(0.);
        let stats = view_stats().await;
        put("device", json!({"cores": n(&nav, "hardwareConcurrency"), "gb": n(&nav, "deviceMemory"), "touch": n(&nav, "maxTouchPoints") > 0., "width": n(&w, "innerWidth"), "height": n(&w, "innerHeight"), "scale": n(&w, "devicePixelRatio"), "browser": browser(&get(&nav, "userAgent").as_string().unwrap_or_default()), "graphics": stats["graphics"], "software": stats["software"]}));
        put("start", json!({"seen": get(&seen, "startTime").as_f64(), "engine": ENGINE.get(), "ready": ready, "network": network / 1e6}));
        at("core");
        picture().await;
        sleep(300).await;
        let rounds: Vec<f64> = (0..5).map(|i| { let t = clock(); let x = work(20_000_000 + i); let ms = clock() - t; if x == 1 { 0. } else { 20_000. / ms.max(0.1) } }).collect();
        put("core", json!(middle(rounds)));

        at("slice");
        ask(vec![("type", "pack".into()), ("name", "benchy".into())], None).await.map_err(|_| "The 3DBenchy could not be fetched. Is there a network?")?;
        let t = clock();
        call("project.load", json!({"paths": ["/res/handy_models/3DBenchy.drc"], "ask_multi": false})).await?;
        crate::page::refresh().await?;
        let open = clock() - t;
        put("slice", json!({"open": open, "slice": null, "shown": null, "threads": with(|a| a.s.threads)}));
        let t = clock();
        slice_this();
        until("Slicing", 1_800e3, || with(|a| a.s.sliced() || a.s.slicing.is_none() && a.s.busy.is_none() && a.s.notices.iter().any(|n| n.tone == crate::words::Tone::Bad))).await?;
        if !with(|a| a.s.sliced()) { return Err(with(|a| a.s.notices.iter().find(|n| n.tone == crate::words::Tone::Bad).map_or("It was not sliced.".into(), |n| format!("{}. {}", n.title, n.text)))) }
        let slice = clock() - t;
        until("The preview", 300e3, || with(|a| a.s.tab == Tab::Preview && a.s.preview["layers"].as_array().is_some_and(|l| !l.is_empty()))).await?;
        // the picture is there when the engine has nothing left to draw
        while view_stats().await["waits"] == true { sleep(20).await }
        put("slice", json!({"open": open, "slice": slice, "shown": clock() - t - slice, "threads": with(|a| a.s.threads)}));

        at("turn");
        sleep(1500).await;
        view_stats().await;
        look(json!({"do": "hold", "on": true}));
        let t = clock();
        while clock() - t < 4000. { look(json!({"do": "orbit", "x": 4, "y": 0})); picture().await; }
        let (ms, s) = (clock() - t, view_stats().await);
        look(json!({"do": "hold", "on": false}));
        sleep(1200).await;
        // asked for once more, now that it has drawn
        look(json!({"do": "preview_set", "set": {"light": 0}}));
        sleep(500).await;
        let pace = with(|a| a.s.preview["pace"].clone());
        put("turn", json!({"rate": s["frames"].as_f64().unwrap_or(0.) / ms * 1000., "light": pace["full_ms"].as_f64().is_some_and(|ms| ms > 25.), "full": pace["full_ms"]}));

        at("design");
        let t = clock();
        if let Some(e) = el("tab-design").or_else(|| el("foot-design")) { press("tab:design", "", &e); }
        until("The design tool", 300e3, || with(|a| a.s.tab == Tab::Design) && design_still()).await?;
        let open = clock() - t;
        let t = clock();
        design_order(json!({"do": "arm", "kind": "box"}));
        sleep(30).await;
        until("A box", 120e3, design_still).await?;
        let first = clock() - t;
        let mut l = vec![];
        for (key, v) in [("width", "40"), ("height", "12"), ("depth", "30"), ("width", "44"), ("height", "18")] {
            let t = clock();
            design_order(json!({"do": "set", "key": key, "value": v}));
            sleep(10).await;
            until("A size", 120e3, design_still).await?;
            l.push(clock() - t);
        }
        put("design", json!({"open": open, "box": first, "size": middle(l)}));

        at("memory");
        let heap = ask(vec![("type", "heap".into())], None).await.ok().and_then(|v| v.as_f64()).map(|b| b / 1_048_576.);
        put("memory", json!({"engine": heap, "page": null}));
        // the browser counts when it has time for it, and only tells a page that is shut off from others
        let p = window().performance().unwrap();
        let (p, whole) = (JsValue::from(p), std::rc::Rc::new(Cell::new(None)));
        let w = whole.clone();
        spawn_local(async move { let v = later(&p, "measureUserAgentSpecificMemory", &Array::new()).await; w.set(Some(v.and_then(|v| get(&v, "bytes").as_f64()))); });
        for _ in 0..750 { if whole.get().is_some() { break } sleep(100).await }
        put("memory", json!({"engine": heap, "page": whole.get().flatten().map(|b| b / 1_048_576.)}));
        Ok(())
    }
    fn browser(agent: &str) -> String {
        let of = |k: &str| agent.split(k).nth(1).map(|t| t.chars().take_while(|c| c.is_ascii_digit()).collect::<String>()).filter(|t| !t.is_empty());
        let name = [("Edg/", "Edge"), ("Firefox/", "Firefox"), ("Chrome/", "Chrome"), ("Version/", "Safari")].iter().find_map(|(k, n)| of(k).map(|v| format!("{n} {v}"))).unwrap_or_else(|| "unknown".into());
        let on = [("CrOS", "ChromeOS"), ("Android", "Android"), ("iPhone", "iPhone"), ("iPad", "iPad"), ("Windows", "Windows"), ("Mac OS", "macOS"), ("Linux", "Linux")].iter().find(|(k, _)| agent.contains(k)).map_or("", |x| x.1);
        if on.is_empty() { name } else { format!("{name}, {on}") }
    }

    pub fn act(what: &str) {
        match what {
            "copy" => {
                let (t, c) = (NOW.with_borrow(text), get(&window().navigator(), "clipboard"));
                spawn_local(async move { if later(&c, "writeText", &Array::of1(&t.into())).await.is_some() { put("copied", json!(true)) } });
            }
            "again" => { let _ = window().location().reload(); }
            n if n.starts_with("threads:") => { let _ = window().location().set_search(&format!("?measure&threads={}", n.trim_start_matches("threads:").parse::<u32>().unwrap_or(4))); }
            _ => {}
        }
    }
    /// Nothing else can be done in this window: what the box would be closed for is not there.
    pub fn stays() -> bool { let _ = open_box; measuring() }
}
