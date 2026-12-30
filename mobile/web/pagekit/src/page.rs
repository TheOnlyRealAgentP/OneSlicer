//! Wires the views to the document and to the engine's worker. One rule keeps it simple: nothing borrows the state while it waits or
//! while it calls something that could come back here.
use crate::{
    state::{Choice, Dialog, Phase, Slot, State, Tab, css, file_name},
    view,
    words::{self, Notice, Tone},
};
use js_sys::{Array, Function, Object, Promise, Reflect, Uint8Array};
use serde_json::{Value, json};
use std::{cell::RefCell, collections::HashMap};
use wasm_bindgen::{JsCast, prelude::*};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{Document, Element, Event, File, HtmlElement, HtmlInputElement, HtmlSelectElement, KeyboardEvent, MessageEvent, PointerEvent, WheelEvent, Window, Worker};

type Answer = Result<JsValue, String>;
// other pages may live at the same address (user.github.io), so the names say whose they are
const KEEP: &str = "oneslicer-web.choice";
const DOING: &str = "oneslicer-web.doing";

#[derive(Default)]
struct App {
    s: State,
    worker: Option<Worker>,
    /// where the files of this version are
    base: String,
    kind: String,
    next: u32,
    waiting: HashMap<u32, (Function, Function)>,
    loaded: Option<(Function, Function)>,
    /// what each area shows now, so that only what changed is replaced
    shown: HashMap<&'static str, String>,
    /// the models on the plate, to open them again when the engine had to be started again
    files: Vec<File>,
    packs: Vec<String>,
    canvas: bool,
    sizes: Option<web_sys::ResizeObserver>,
    /// MB the engine has now
    heap: f64,
    fingers: Vec<(i32, f64, f64)>,
    moved: f64,
    /// where the pointer is, in the picture
    at: (f64, f64),
    drag: Option<bool>,
    said: u32,
    /// jobs that came to their end, for the tests (data-done)
    done: u32,
    restarts: u32,
    /// the dialog was put on the screen, and nothing here has closed it since
    modal: bool,
}

thread_local! {
    static APP: RefCell<App> = RefCell::new(App::default());
    static HOLD: RefCell<Vec<Closure<dyn FnMut(JsValue)>>> = const { RefCell::new(vec![]) };
}

fn with<R>(f: impl FnOnce(&mut App) -> R) -> R {
    APP.with(|a| f(&mut a.borrow_mut()))
}
fn window() -> Window {
    web_sys::window().unwrap()
}
fn doc() -> Document {
    window().document().unwrap()
}
fn el(id: &str) -> Option<Element> {
    doc().get_element_by_id(id)
}
fn js(v: &Value) -> JsValue {
    js_sys::JSON::parse(&v.to_string()).unwrap_or(JsValue::NULL)
}
fn get(o: &JsValue, k: &str) -> JsValue {
    Reflect::get(o, &k.into()).unwrap_or(JsValue::UNDEFINED)
}
fn text(o: &JsValue, k: &str) -> String {
    get(o, k).as_string().unwrap_or_default()
}
fn error_text(e: &JsValue) -> String {
    e.as_string().or_else(|| get(e, "message").as_string()).unwrap_or_else(|| "unknown error".into())
}
fn listen(target: &web_sys::EventTarget, kind: &str, passive: bool, f: impl FnMut(JsValue) + 'static) {
    let c = Closure::wrap(Box::new(f) as Box<dyn FnMut(JsValue)>);
    let o = web_sys::AddEventListenerOptions::new();
    o.set_passive(passive);
    let _ = target.add_event_listener_with_callback_and_add_event_listener_options(kind, c.as_ref().unchecked_ref(), &o);
    HOLD.with(|h| h.borrow_mut().push(c));
}
async fn sleep(ms: i32) {
    let p = Promise::new(&mut |ok, _| { let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(&ok, ms); });
    let _ = JsFuture::from(p).await;
}

// ---- the engine ----------------------------------------------------------------------------------------------------------------

/// Sends the worker a request and waits for its answer.
async fn ask(mut m: Vec<(&str, JsValue)>, give: Option<JsValue>) -> Answer {
    let mut p = None;
    let made = with(|a| {
        let w = a.worker.clone()?;
        a.next += 1;
        let id = a.next;
        p = Some(Promise::new(&mut |ok, no| { a.waiting.insert(id, (ok, no)); }));
        m.push(("id", id.into()));
        Some(w)
    });
    let Some(w) = made else { return Err("the engine is not there".into()) };
    let o = Object::new();
    for (k, v) in &m { let _ = Reflect::set(&o, &(*k).into(), v); }
    let sent = match give { Some(g) => w.post_message_with_transfer(&o, &Array::of1(&g)), None => w.post_message(&o) };
    sent.map_err(|e| error_text(&e))?;
    JsFuture::from(p.unwrap()).await.map_err(|e| error_text(&e))
}
/// One of the program's commands, the same as in the Android app.
async fn call(cmd: &str, args: Value) -> Result<Value, String> {
    let r = ask(vec![("type", "call".into()), ("cmd", cmd.into()), ("args", js(&args))], None).await?;
    Ok(serde_json::from_str(&r.as_string().unwrap_or_default()).unwrap_or(Value::Null))
}
fn tell(kind: &str, fields: &[(&str, JsValue)]) {
    let o = Object::new();
    let _ = Reflect::set(&o, &"type".into(), &kind.into());
    for (k, v) in fields { let _ = Reflect::set(&o, &(*k).into(), v); }
    if let Some(w) = with(|a| a.worker.clone()) { let _ = w.post_message(&o); }
}
fn look(what: Value) {
    tell("view", &[("what", js(&what))]);
}

fn from_worker(e: MessageEvent) {
    let m = e.data();
    let (event, data) = (text(&m, "event"), text(&m, "data"));
    match event.as_str() {
        "loaded" => if let Some((ok, _)) = with(|a| a.loaded.take()) { let _ = ok.call1(&JsValue::NULL, &data.into()); },
        "result" => {
            let v: Value = serde_json::from_str(&data).unwrap_or(Value::Null);
            let Some((ok, no)) = with(|a| a.waiting.remove(&(v["id"].as_u64().unwrap_or(0) as u32))) else { return };
            let _ = match v["error"].as_str() { Some(e) => no.call1(&JsValue::NULL, &e.into()), None => ok.call1(&JsValue::NULL, &v["ok"].to_string().into()) };
        }
        "done" => {
            let Some((ok, no)) = with(|a| a.waiting.remove(&(get(&m, "id").as_f64().unwrap_or(0.) as u32))) else { return };
            let _ = if get(&m, "error").is_undefined() { ok.call1(&JsValue::NULL, &get(&m, "data")) } else { no.call1(&JsValue::NULL, &get(&m, "error")) };
        }
        "died" => died(&data),
        "heap" => with(|a| a.heap = data.parse::<f64>().unwrap_or(0.) / 1048576.),
        "log" => web_sys::console::log_1(&data.into()),
        _ => {
            let v: Value = serde_json::from_str(&data).unwrap_or(Value::Null);
            on_event(&event, v);
        }
    }
}

/// something the engine says
fn message(v: &Value) {
    let tone = match v["icon"].as_str() { Some("error") => Tone::Bad, Some("info") => Tone::Info, _ => Tone::Warn };
    let t = v["message"].as_str().unwrap_or("").trim().to_string();
    let (first, rest) = t.split_once('\n').unwrap_or((&t, ""));
    with(|a| a.s.notices.push(Notice::new(tone, first, rest.trim(), &[])));
}

fn on_event(event: &str, v: Value) {
    match event {
        "presets" => with(|a| a.s.presets = v),
        "project" => with(|a| a.s.project = v),
        "preview" => with(|a| a.s.preview = v),
        "ask" => {
            let buttons: Vec<(i64, String)> = v["buttons"].as_array().into_iter().flatten().map(|b| (b["id"].as_i64().unwrap_or(0), b["label"].as_str().unwrap_or("OK").to_string())).collect();
            // what the page decides by itself: changed values are put on again after another preset is chosen
            if v["kind"] == "unsaved_changes" { return tell("answer", &[("data", js(&json!({"action": "discard"})))]); }
            // a message with nothing to decide becomes a notice; what the page has no form for gets the usual answer
            if v["kind"] == "message" && buttons.len() < 2 { tell("answer", &[("data", js(&json!({})))]); message(&v); return render(); }
            if buttons.is_empty() { return tell("answer", &[("data", js(&json!({})))]); }
            settle();
            with(|a| a.s.dialog = Some(Dialog::Ask(v["caption"].as_str().filter(|c| !c.is_empty()).unwrap_or("One question").into(), v["message"].as_str().unwrap_or("").into(), buttons)));
        }
        "drag" => return with(|a| a.drag = Some(v == true && !a.fingers.is_empty())),
        "drag_end" => {
            let d: Vec<f64> = v.as_array().map(|d| d.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
            if v["wipe_tower"].is_number() { job("Moving", async move { call("wipe_tower.move", json!({"plate": v["wipe_tower"], "delta": v["delta"]})).await?; refresh().await }); }
            else if d.iter().any(|x| x.abs() > 0.01) { job("Moving", async move { call("selection.translate", json!({"delta": d})).await?; refresh().await }); }
            return
        }
        "pick" => {
            let hit = v["obj"].as_i64().filter(|_| v["hit"] == true);
            if hit.is_some() || with(|a| a.s.project["selection"].as_array().is_some_and(|l| !l.is_empty())) { select(hit); }
            return
        }
        // without threads nothing can wait for an answer: the engine took the usual one
        "not_asked" => if v["kind"] == "message" { message(&v) },
        "toast" => with(|a| a.s.notices.push(Notice::new(Tone::Info, v["text"].as_str().unwrap_or(""), "", &[]))),
        "slice" => with(|a| match v["state"].as_str() {
            Some("progress") => a.s.slicing = Some(v["percent"].as_f64().unwrap_or(0.)),
            Some("warning") | None => {}
            _ => a.s.result = v.clone(),
        }),
        "slice_finished" => { spawn_local(after_slice()); return }
        _ => return,
    }
    render();
}

/// The engine is gone: say why, start it again, keep the choices.
fn died(why: &str) {
    doing(None);
    web_sys::console::error_1(&why.into());
    let (waiting, first) = with(|a| {
        if let Some(w) = a.worker.take() { w.terminate(); }
        a.s.slicing = None;
        a.s.busy = None;
        let n = words::why_it_stopped(why, std::mem::take(&mut a.heap), a.s.limit);
        a.s.notices.push(n);
        a.s.project = Value::Null;
        a.s.result = Value::Null;
        a.s.check = Value::Null;
        a.s.tab = Tab::Prepare;
        a.files.clear();
        a.restarts += 1;
        (std::mem::take(&mut a.waiting), a.loaded.take())
    });
    for (_, (_, no)) in waiting { let _ = no.call1(&JsValue::NULL, &"stopped".into()); }
    if let Some((_, no)) = first { let _ = no.call1(&JsValue::NULL, &why.into()); }
    if with(|a| a.restarts) > 3 {
        with(|a| a.s.phase = Phase::Never("The slicing engine does not run here".into(), "It stopped several times in a row. Reload the page; if that does not help, this device or browser does not give it what it needs.".into()));
        return render();
    }
    spawn_local(async { start_engine().await; });
    render();
}

async fn start_engine() {
    with(|a| { a.s.phase = Phase::Starting; a.packs.clear(); a.canvas = false; a.s.busy = Some("Fetching the slicing engine".into()); });
    render();
    let o = web_sys::WorkerOptions::new();
    o.set_type(web_sys::WorkerType::Module);
    let (base, kind, threads) = with(|a| (a.base.clone(), a.kind.clone(), a.s.threads as u32));
    let Ok(w) = Worker::new_with_options(&format!("{base}worker.js"), &o) else { return never("This browser cannot start the engine", "Try the newest Chrome, Edge, Firefox or Safari.") };
    listen(&w, "message", true, |e| from_worker(e.unchecked_into()));
    listen(&w, "error", true, |e| { let t = text(&e, "message"); died(if t.is_empty() { "the engine could not be fetched" } else { &t }) });
    with(|a| a.worker = Some(w));
    let p = Promise::new(&mut |ok, no| with(|a| a.loaded = Some((ok, no))));
    tell("start", &[("kind", kind.into()), ("threads", threads.into()), ("vendors", js(&json!([]))), ("limit", with(|a| a.s.limit).into())]);
    if JsFuture::from(p).await.is_err() { return }
    with(|a| a.s.busy = Some("Reading the presets".into()));
    render();
    let r = run_first().await;
    with(|a| a.s.busy = None);
    if let Err(e) = r { if e != "stopped" { never("The engine did not start", &e) } }
    render();
}

fn never(title: &str, why: &str) {
    with(|a| { a.s.phase = Phase::Never(title.into(), why.into()); a.s.busy = None; });
    render();
}

async fn run_first() -> Result<(), String> {
    call("init", json!({"resources": "/res", "data": "/data", "language": "en"})).await?;
    // opening a project instead of what is there is asked once; a second question about saving that first is not needed
    call("app.set", json!({"key": "save_project_choise", "value": "no"})).await?;
    // no copies of open projects for the case of a crash: they would lie in this page's memory and go with it
    call("prefs.set", json!({"kind": "backup", "value": false})).await?;
    colors_to_engine().await;
    let c = with(|a| a.s.choice.clone());
    if with(|a| !a.s.brands.iter().any(|b| b.id == c.brand && b.models.iter().any(|m| m.0 == c.model))) {
        settle();
        with(|a| { a.s.phase = Phase::FirstPrinter; a.s.dialog = Some(Dialog::Printer); a.s.query.clear(); });
        return Ok(());
    }
    set_printer(c.brand.clone(), c.model.clone(), c.nozzle.clone(), Some(c)).await
}

/// Fetches a brand's presets once.
async fn need(brand: &str) -> Result<(), String> {
    if with(|a| a.packs.iter().any(|p| p == brand)) { return Ok(()) }
    ask(vec![("type", "pack".into()), ("name", brand.into())], None).await.map_err(|_| "The presets of this brand could not be fetched. Is there a network?".to_string())?;
    with(|a| a.packs.push(brand.into()));
    Ok(())
}

async fn set_printer(brand: String, model: String, nozzle: String, old: Option<Choice>) -> Result<(), String> {
    need(&brand).await?;
    let first = old.is_none() && with(|a| a.s.choice.brand.is_empty());
    // the setup wizard of the program, without its pages
    call("guide.open", json!({"page": "printers"})).await?;
    call("guide.message", json!({"message": json!({"command": "save_userguide_models", "data": [{"model": model}]}).to_string()})).await?;
    call("guide.message", json!({"message": json!({"command": "user_guide_finish"}).to_string()})).await?;
    let st = call("presets.state", json!({})).await?;
    let variants = st["printer"]["variants"].as_array().cloned().unwrap_or_default();
    if let Some(v) = variants.iter().find(|v| v["variant"] == nozzle.as_str()).or(variants.first()) {
        if v["selected"] != true { call("presets.select", json!({"type": "printer", "name": v["name"], "force": true})).await?; }
        with(|a| a.s.choice.nozzle = v["variant"].as_str().unwrap_or("").into());
    }
    with(|a| { a.s.choice.brand = brand; a.s.choice.model = model; });
    let c = old.unwrap_or_else(|| with(|a| Choice { bed: 0, slots: vec![], ..a.s.choice.clone() }));
    if first { let _ = call("presets.filament_color", json!({"slot": 0, "color": "#C9CDD2"})).await; }
    if c.bed > 0 { let _ = call("presets.bed_type", json!({"value": c.bed})).await; }
    for (i, slot) in c.slots.iter().enumerate().take(4) {
        if i > 0 && with(|a| a.s.slots().len()) <= i { call("filaments.add", json!({})).await?; refresh().await?; }
        // a material of another printer or an older version is passed over; the maker's own stays
        let fits = call("presets.list", json!({"type": "filament"})).await?.as_array().is_some_and(|l| l.iter().any(|m| m["name"] == slot.preset.as_str()));
        if fits { let _ = call("presets.select", json!({"type": "filament", "slot": i, "name": slot.preset})).await; }
        let _ = call("presets.filament_color", json!({"slot": i, "color": slot.color})).await;
    }
    refresh().await?;
    let q = if c.quality.is_empty() { "standard".to_string() } else { c.quality.clone() };
    with(|a| { a.s.choice.strength = c.strength.clone(); a.s.choice.supports = c.supports; });
    set_quality(&q).await?;
    with(|a| { a.s.materials = Value::Null; a.s.phase = Phase::Ready; });
    canvas();
    look(json!({"do": "zoom_to", "name": "plate"}));
    keep_offline();
    Ok(())
}

async fn set_quality(id: &str) -> Result<(), String> {
    let Some(q) = with(|a| a.s.qualities().into_iter().find(|q| q.id == id).or_else(|| a.s.qualities().into_iter().next())) else { return Ok(()) };
    call("presets.discard", json!({"type": "print"})).await?;
    call("presets.select", json!({"type": "print", "name": q.preset, "force": true})).await?;
    with(|a| a.s.choice.quality = q.id);
    refresh().await?;
    let (st, sup) = with(|a| (a.s.choice.strength.clone(), a.s.choice.supports));
    if !st.is_empty() && st != "standard" { set_strength(&st).await?; }
    if sup { set_supports(true).await?; }
    Ok(())
}
async fn put(key: &str, value: &str) -> Result<(), String> {
    call("config.set", json!({"type": "print", "key": key, "value": value})).await.map(|_| ())
}
async fn set_strength(id: &str) -> Result<(), String> {
    if let Some(s) = with(|a| a.s.strengths().into_iter().find(|s| s.0 == id)) {
        put("wall_loops", &s.2.to_string()).await?;
        put("sparse_infill_density", &format!("{}%", s.3)).await?;
        with(|a| a.s.choice.strength = id.into());
    }
    refresh().await
}
async fn set_supports(yes: bool) -> Result<(), String> {
    if yes { put("support_type", "tree(auto)").await?; }
    put("enable_support", if yes { "1" } else { "0" }).await?;
    with(|a| a.s.choice.supports = yes);
    refresh().await
}

/// Asks the engine how things are now.
async fn refresh() -> Result<(), String> {
    let presets = call("presets.state", json!({})).await?;
    let prints = call("look.presets", json!({})).await?;
    let values = call("look.values", json!({"print": crate::state::PRINT_KEYS})).await?;
    let project = call("project.state", json!({})).await?;
    let check = if project["objects"].as_array().is_some_and(|o| !o.is_empty()) { call("look.check", json!({"plate": project["current_plate"]})).await? } else { Value::Null };
    with(|a| {
        let s = &mut a.s;
        s.presets = presets; s.prints = prints; s.values = values; s.project = project; s.check = check;
        s.choice.slots = s.slots().iter().map(|f| Slot { preset: f["name"].as_str().unwrap_or("").into(), color: f["color"].as_str().unwrap_or("#888888").into() }).collect();
        s.choice.bed = s.presets["printer"]["bed_type"]["value"].as_i64().unwrap_or(0);
    });
    remember();
    render();
    Ok(())
}

fn remember() {
    let c = with(|a| serde_json::to_string(&a.s.choice).unwrap_or_default());
    if let Ok(Some(st)) = window().local_storage() { let _ = st.set_item(KEEP, &c); }
}

// ---- what is done ----------------------------------------------------------------------------------------------------------------

/// Runs one thing at a time, with a word about it, and says so when it did not work.
fn job(what: &str, f: impl std::future::Future<Output = Result<(), String>> + 'static) {
    if with(|a| a.s.busy.is_some() || a.s.slicing.is_some()) { return }
    with(|a| a.s.busy = Some(what.into()));
    render();
    spawn_local(async move {
        let r = f.await;
        with(|a| { a.s.busy = None; a.done += 1 });
        if let Err(e) = r { went_wrong("That did not work", &e); }
        look(json!({"do": "redraw"}));
        render();
    });
}

fn open_files(files: Vec<File>) {
    if files.is_empty() { return }
    if with(|a| a.s.phase != Phase::Ready) {
        return with_note(Notice::new(Tone::Info, "Choose your printer first", "Then open the model.", &[]));
    }
    with(|a| a.s.notices.retain(|n| n.tone == Tone::Info));
    let mut good = vec![];
    for f in files {
        match words::before_opening(&f.name(), f.size(), with(|a| a.s.limit)) {
            Err(n) => with(|a| a.s.notices.push(n)),
            Ok(n) => { with(|a| a.s.notices.extend(n)); good.push(f) }
        }
    }
    if good.is_empty() { with(|a| a.done += 1); return render() }
    let what = if good.len() == 1 { format!("Opening {}", good[0].name()) } else { format!("Opening {} files", good.len()) };
    job(&what, async move {
        show_tab(Tab::Prepare);
        for f in good {
            let name = f.name();
            doing(Some(&name));
            let buf = JsFuture::from(f.array_buffer()).await.map_err(|_| format!("{name} could not be read."))?;
            let path = format!("/in/{}", name.chars().map(|c| if c.is_ascii_alphanumeric() || ".-_".contains(c) { c } else { '_' }).collect::<String>());
            let project = if name.to_lowercase().ends_with(".3mf") && f.size() < 100e6 { crate::project::read(&Uint8Array::new(&buf).to_vec()) } else { None };
            ask(vec![("type", "write".into()), ("path", path.as_str().into()), ("data", buf.clone())], Some(buf)).await?;
            let (before, had, said) = with(|a| (a.s.parts().len(), a.s.slots().len(), a.s.notices.len()));
            // A project for this printer is opened with everything it has. One for another printer gives its models and colors, because the person
            // has the printer they have. When something is on the plate already the engine asks which of the two it shall be.
            let home = project.as_ref().and_then(|p| with(|a| a.s.brands.iter().find(|b| b.models.iter().any(|m| m.0 == p.printer)).map(|b| b.id.clone())));
            let home_known = home.is_some();
            let other = project.as_ref().filter(|p| with(|a| a.s.choice.model != p.printer)).map(|p| p.printer.clone());
            // Without threads the engine cannot wait for an answer. Then nothing that is open may be closed without a word: only the models come in.
            let can_ask = with(|a| a.kind == "mt");
            let whole = home.is_some() && if before > 0 { can_ask } else { other.is_none() };
            if let Some(b) = home.filter(|_| whole) { need(&b).await?; }
            let r = call("project.load", json!({"paths": [path], "names": [name], "load_config": whole, "ask_multi": false})).await;
            let _ = ask(vec![("type", "remove".into()), ("path", path.as_str().into())], None).await;
            let r = r?;
            let now = r["objects"].as_array().map_or(0, Vec::len);
            if r["canceled"] == true { continue }
            // what the open project is called tells whether it was taken as one
            let opened = whole && now > 0 && r.get("opened_document").is_some();
            if opened {
                with(|a| { a.files = vec![f]; a.s.notices.truncate(said.min(a.s.notices.len())); });
                adopt().await?;
                continue;
            }
            if now <= before { with(|a| a.s.notices.truncate(said)); return Err(format!("There is no model in {name}, or it is damaged.")); }
            with(|a| a.files.push(f));
            if before > 0 && !can_ask && home_known {
                with_note(Notice::new(Tone::Info, "Only the models were added", format!("{name} is a project with its own settings. To open it with them, empty the plate first."), &[]));
            }
            // a project with several colors brings them along; what is on the plate already keeps its own
            if let Some(p) = other.filter(|p| !p.is_empty() && before == 0) {
                with_note(Notice::new(Tone::Info, "Made for another printer", format!("{name} is a project for {p}. Its models and colors are here, printer and settings stay yours."), &[]));
            }
            let colors = project.map(|p| p.colors).unwrap_or_default();
            if colors.len() > 1 {
                let now = call("presets.state", json!({})).await?["filaments"].as_array().map_or(0, Vec::len);
                for (i, c) in colors.iter().enumerate().take(now).skip(if before == 0 { 0 } else { had }).filter(|(_, c)| !c.is_empty()) {
                    call("presets.filament_color", json!({"slot": i, "color": c})).await?;
                }
            }
        }
        doing(None);
        refresh().await?;
        look(json!({"do": "zoom_to", "name": "all", "room": 0.75}));
        say(&with(|a| a.s.parts().last().map(|p| format!("Opened {}", p["name"].as_str().unwrap_or("the model"))).unwrap_or_default()));
        Ok(())
    });
}

/// After a project was opened with its own settings: the page's choices are the ones the engine has now.
async fn adopt() -> Result<(), String> {
    let st = call("presets.state", json!({})).await?;
    let (model, nozzle) = words::printer_name(st["printer"]["name"].as_str().unwrap_or(""));
    with(|a| {
        if let Some(b) = a.s.brands.iter().find(|b| b.models.iter().any(|m| m.0 == model)) { a.s.choice.brand = b.id.clone(); }
        a.s.choice.model = model;
        a.s.choice.nozzle = words::number(nozzle, 2);
    });
    refresh().await?;
    with(|a| {
        let s = &mut a.s;
        s.choice.quality = s.quality().unwrap_or_else(|| s.choice.quality.clone());
        s.choice.strength = s.strength().unwrap_or("standard").into();
        s.choice.supports = s.supports();
    });
    remember();
    Ok(())
}

/// Notes what the page is working on, so that it can say so when it was ended in the middle of it.
fn doing(what: Option<&str>) {
    if let Ok(Some(st)) = window().local_storage() { let _ = match what { Some(w) => st.set_item(DOING, w), None => st.remove_item(DOING) }; }
}

/// Something failed. When it was the memory, the engine starts again with an empty plate, because what it took it does not give back.
fn went_wrong(title: &str, why: &str) {
    doing(None);
    if why == "stopped" { return }
    if words::out_of_memory(why) { died(why) } else { with(|a| a.s.notices.push(Notice::new(Tone::Bad, title, why, &[]))) }
}

fn slice() {
    if !with(|a| a.s.can_slice()) { return }
    doing(Some(&with(|a| a.s.parts().iter().map(|p| p["name"].as_str().unwrap_or("a model").to_string()).collect::<Vec<_>>().join(", "))));
    with(|a| { a.s.slicing = Some(0.); a.s.stopping = false; a.s.preview = Value::Null; a.said = 0; a.s.notices.retain(|n| n.tone != Tone::Bad); });
    render();
    spawn_local(async {
        if let Err(e) = call("slice.start", json!({"plate": plate()})).await {
            with(|a| a.s.slicing = None);
            went_wrong("It could not be sliced", &e);
            render();
        }
    });
}

async fn after_slice() {
    // without threads the result is here before the command's own answer
    let _ = refresh().await;
    let ok = with(|a| {
        a.s.slicing = None;
        let st = a.s.result["state"].as_str().unwrap_or("").to_string();
        if st == "done" { a.s.result["mark"] = a.s.values["#"]["v"].clone(); } else if st == "error" || st == "empty" {
            return Err(a.s.result["text"].as_str().unwrap_or("").to_string());
        }
        Ok(st == "done")
    });
    doing(None);
    let ok = ok.unwrap_or_else(|e| { went_wrong("It could not be sliced", &e); false });
    if ok {
        show_tab(Tab::Preview);
        let many = with(|a| a.s.slots().len() > 1);
        look(json!({"do": "preview_set", "set": {"view_type": if many { view::BY_MATERIAL } else { view::BY_LINE }}}));
        say(&with(|a| format!("Sliced: {}, {} grams, {} layers", words::clock(a.s.result["time"].as_f64().unwrap_or(0.)), words::number(a.s.result["weight"].as_f64().unwrap_or(0.), 1), a.s.result["layers"])));
    }
    render();
}

fn plate() -> usize {
    with(|a| a.s.plate())
}

fn show_tab(t: Tab) {
    with(|a| a.s.tab = t);
    look(json!({"do": "preview", "on": t == Tab::Preview, "plate": plate()}));
    render();
}

/// Saves with the browser's own dialog where there is one (it can write straight to a card), else as a download.
fn save(project: bool) {
    let (model, bambu) = with(|a| (a.s.parts().first().and_then(|p| p["name"].as_str().map(str::to_string)).unwrap_or_default(), a.s.bambu()));
    let name = if project { file_name(&model, true).replace(".gcode.3mf", ".3mf") } else { file_name(&model, bambu) };
    let packed = project || bambu;
    let w = window();
    let picker: Option<Function> = get(&w, "showSaveFilePicker").dyn_into().ok();
    let promise = picker.and_then(|f| {
        let ending = if packed { ".3mf" } else { ".gcode" };
        let accept = if packed { "model/3mf" } else { "text/x.gcode" };
        f.call1(&w, &js(&json!({"suggestedName": name, "types": [{"description": if project { "Project" } else { "Print file" }, "accept": {accept: [ending]}}]}))).ok()?.dyn_into::<Promise>().ok()
    });
    job("Writing the file", async move {
        let to = match promise { Some(p) => match JsFuture::from(p).await { Ok(h) => Some(h), Err(e) if text(&e, "name") == "AbortError" => return Ok(()), Err(_) => None }, None => None };
        let path = "/out/print";
        if project { call("project.save", json!({"path": "/out/print.3mf"})).await?; ask(vec![("type", "rename".into()), ("path", "/out/print.3mf".into()), ("to", path.into())], None).await?; }
        else if packed { call("project.export_sliced", json!({"path": path, "plate": plate()})).await?; }
        else { call("slice.export_gcode", json!({"path": path, "plate": plate()})).await?; }
        let data = ask(vec![("type", "read".into()), ("path", path.into()), ("remove", true.into())], None).await?;
        let bytes = Uint8Array::new(&data).length() as f64;
        let mut done = false;
        if let Some(h) = to {
            let write = async {
                let s = JsFuture::from(get(&h, "createWritable").dyn_into::<Function>()?.call0(&h)?.dyn_into::<Promise>()?).await?;
                JsFuture::from(get(&s, "write").dyn_into::<Function>()?.call1(&s, &data)?.dyn_into::<Promise>()?).await?;
                JsFuture::from(get(&s, "close").dyn_into::<Function>()?.call0(&s)?.dyn_into::<Promise>()?).await
            };
            match write.await { Ok(_) => done = true, Err(e) => return Err(format!("The file could not be written: {}. Is the card full, taken out or write-protected?", error_text(&e))) }
        }
        if !done {
            let blob = web_sys::Blob::new_with_u8_array_sequence(&Array::of1(&data)).map_err(|e| error_text(&e))?;
            let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(|e| error_text(&e))?;
            let a: web_sys::HtmlAnchorElement = doc().create_element("a").unwrap().unchecked_into();
            a.set_href(&url);
            a.set_download(&name);
            a.click();
            // the browser reads it in its own time
            spawn_local(async move { sleep(60_000).await; let _ = web_sys::Url::revoke_object_url(&url); });
        }
        with_note(Notice::new(Tone::Info, "Saved", if done { format!("{name}, {}", words::megabytes(bytes)) } else { format!("{name}, {}, in the folder for downloads", words::megabytes(bytes)) }, &[]));
        Ok(())
    });
}

fn with_note(n: Notice) {
    say(&n.title);
    with(|a| { a.s.notices.retain(|x| x.title != n.title); a.s.notices.push(n) });
    render();
}

/// One control was used.
fn act(what: &str, value: &str, from: &Element) {
    let (verb, rest) = what.split_once(':').unwrap_or((what, ""));
    let num = |t: &str| t.parse::<usize>().unwrap_or(0);
    match verb {
        "tab" => show_tab(if rest == "preview" && with(|a| a.s.sliced()) { Tab::Preview } else { Tab::Prepare }),
        "open" => if let Some(i) = el("file") { i.unchecked_into::<HtmlElement>().click() },
        "slice" => slice(),
        "save" => save(false),
        "save-project" => save(true),
        "stop" => if with(|a| a.kind == "mt") { { with(|a| a.s.stopping = true); render(); spawn_local(async { let _ = call("slice.cancel", json!({})).await; }) } } else { restart() },
        "printer" => dialog(Some(Dialog::Printer)),
        "about" => dialog(Some(Dialog::About)),
        "close" => dialog(None),
        "answer" => { let id = rest.parse::<i64>().unwrap_or(0); dialog(None); tell("answer", &[("data", js(&json!({"id": id})))]); }
        "close-note" => { with(|a| { if num(rest) < a.s.notices.len() { a.s.notices.remove(num(rest)); } }); render() }
        "query" => { with(|a| a.s.query = value.into()); hits() }
        "take" => {
            let (b, m) = rest.split_once(':').map(|(b, m)| (num(b), num(m))).unwrap_or_default();
            let Some((brand, model, nozzle)) = with(|a| a.s.brands.get(b).and_then(|x| x.models.get(m).map(|y| (x.id.clone(), y.0.clone(), y.1.first().cloned().unwrap_or_default())))) else { return };
            dialog(None);
            job(&format!("Setting up {model}"), set_printer(brand, model, nozzle, None));
        }
        "nozzle" => { let c = with(|a| a.s.choice.clone()); job("Changing the nozzle", set_printer(c.brand.clone(), c.model.clone(), value.into(), Some(c))) }
        "plate" => { let v: i64 = value.parse().unwrap_or(0); job("Changing the plate", async move { call("plate.select", json!({"plate": v})).await?; refresh().await?; look(json!({"do": "zoom_to", "name": "plate"})); Ok(()) }) }
        "bed" => { let v: i64 = value.parse().unwrap_or(0); job("Changing the plate", async move { call("presets.bed_type", json!({"value": v})).await?; refresh().await }) }
        "material" => {
            let i = num(rest);
            job("Looking up materials", async move {
                let l = call("presets.list", json!({"type": "filament"})).await?;
                with(|a| { a.s.materials = l; a.s.busy = None });
                dialog(Some(Dialog::Material(i)));
                Ok(())
            })
        }
        "take-material" => {
            let name = from.get_attribute("data-name").unwrap_or_default();
            let Some(Dialog::Material(i)) = with(|a| a.s.dialog.clone()) else { return };
            dialog(None);
            job("Changing the material", async move { call("presets.select", json!({"type": "filament", "slot": i, "name": name})).await?; refresh().await })
        }
        "color" => { let (i, c) = (num(rest), value.to_uppercase()); job("Changing the color", async move { call("presets.filament_color", json!({"slot": i, "color": c})).await?; refresh().await }) }
        "slot-add" => job("Adding a color", async { call("filaments.add", json!({})).await?; refresh().await }),
        "slot-remove" => { let i = num(rest); job("Removing the material", async move { call("filaments.delete", json!({"index": i})).await?; refresh().await }) }
        "part-slot" => { let (i, e) = (num(rest), num(value)); job("Changing the material", async move { call("object.extruder", json!({"obj": i, "extruder": e})).await?; refresh().await }) }
        "remove" => { let i = num(rest); job("Removing it", async move { call("selection.set", json!({"items": [{"obj": i, "inst": -1, "vol": -1}]})).await?; call("selection.delete", json!({})).await?; with(|a| if i < a.files.len() { a.files.remove(i); }); refresh().await }) }
        "quality" => { let id = rest.to_string(); job("Changing the quality", async move { set_quality(&id).await }) }
        "strength" => { let id = rest.to_string(); job("Changing the strength", async move { set_strength(&id).await }) }
        "supports-slice" => {
            show_tab(Tab::Prepare);
            job("Turning on the supports", set_supports(true));
            spawn_local(async { while with(|a| a.s.busy.is_some()) { sleep(50).await } slice(); });
        }
        "supports" => { let yes = rest == "on" || value == "true"; job("Changing the supports", set_supports(yes)) }
        "laydown" => job("Laying it flat", async { call("orient", json!({"plate": plate()})).await?; call("arrange", json!({"plate": plate()})).await?; refresh().await }),
        "arrange" => job("Arranging", async { call("arrange", json!({"plate": plate()})).await?; refresh().await }),
        "turn" => { let axis = if rest == "x" { 0 } else { 2 }; job("Turning", async move { for i in chosen() { turn(i, axis).await?; } refresh().await }) }
        "copy" => job("Copying", async { let l: Vec<Value> = chosen().into_iter().map(|i| json!({"obj": i, "inst": -1, "vol": -1})).collect(); call("selection.set", json!({"items": l})).await?; call("objects.clone", json!({"copies": 1})).await?; call("arrange", json!({"plate": plate()})).await?; refresh().await }),
        "size" => dialog(Some(Dialog::Size)),
        "resize" => if let Some(v) = words::percent(rest) { dialog(None); job("Changing the size", async move { for i in chosen() { scale(i, v).await?; } refresh().await }) },
        "pick" => { let i = num(rest) as i64; select(if with(|a| a.s.chosen(i as usize)) { None } else { Some(i) }) }
        "shrink" => { let (i, v) = rest.split_once(':').map(|(a, b)| (num(a), b.parse::<f64>().unwrap_or(100.))).unwrap_or_default(); job("Changing the size", async move { scale(i, v).await?; call("arrange", json!({"plate": plate()})).await?; refresh().await }) }
        "line" => {
            // the list answers at once, the picture as soon as it can
            let id = rest.parse::<i64>().unwrap_or(0);
            with(|a| if let Some(r) = a.s.preview["roles"].as_array_mut().and_then(|l| l.iter_mut().find(|r| r["role"] == id)) { r["visible"] = json!(r["visible"] == false); });
            render();
            look(json!({"do": "preview_set", "set": {"toggle_role": id}}))
        }
        "show" => look(json!({"do": "preview_set", "set": {"view_type": if rest == "materials" { view::BY_MATERIAL } else { view::BY_LINE }}})),
        "layer" => {
            // the label follows the hand, the picture follows as fast as it can
            with(|a| if a.s.preview["layer_range"].is_array() { a.s.preview["layer_range"][1] = json!(num(value)); });
            look(json!({"do": "preview_set", "set": {"layer_range": [0, num(value)]}}));
            render();
        }
        "shade" => { with(|a| a.s.choice.shade = if dark() { "light" } else { "dark" }.into()); recolor() }
        "scheme" => { with(|a| a.s.choice.scheme = value.into()); recolor() }
        _ => {}
    }
}

/// selects one part, or none
fn select(obj: Option<i64>) {
    let items: Vec<Value> = obj.into_iter().map(|i| json!({"obj": i, "inst": -1, "vol": -1})).collect();
    spawn_local(async move {
        if call("selection.set", json!({"items": items})).await.is_ok() { look(json!({"do": "redraw"})); render(); }
    });
}
/// the selected parts, or all when none is selected
fn chosen() -> Vec<usize> {
    with(|a| { let n = a.s.parts().len(); let l: Vec<usize> = (0..n).filter(|&i| a.s.chosen(i)).collect(); if l.is_empty() { (0..n).collect() } else { l } })
}
async fn turn(obj: usize, axis: usize) -> Result<(), String> {
    let t = call("object.transform_get", json!({"obj": obj, "inst": 0})).await?;
    let mut r: Vec<f64> = t["rotation"].as_array().map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
    r.resize(3, 0.);
    let r = crate::words::quarter([r[0], r[1], r[2]], axis);
    call("object.transform", json!({"obj": obj, "rotation": r, "all_instances": true, "name": "Turn"})).await.map(|_| ())
}
async fn scale(obj: usize, percent: f64) -> Result<(), String> {
    let t = call("object.transform_get", json!({"obj": obj, "inst": 0})).await?;
    let s: Vec<f64> = t["scale"].as_array().map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
    let s: Vec<f64> = if s.len() == 3 { s.iter().map(|v| v * percent / 100.).collect() } else { vec![percent / 100.; 3] };
    call("object.transform", json!({"obj": obj, "scale": s, "all_instances": true, "name": "Size"})).await.map(|_| ())
}

/// Without threads a running slice cannot be asked to stop: the engine is started again and the models are opened again.
fn restart() {
    let files = with(|a| {
        if let Some(w) = a.worker.take() { w.terminate(); }
        a.waiting.clear();
        a.s.slicing = None;
        a.s.project = Value::Null;
        std::mem::take(&mut a.files)
    });
    spawn_local(async move { start_engine().await; open_files(files); });
}

// ---- the picture -----------------------------------------------------------------------------------------------------------------

fn dark() -> bool {
    match with(|a| a.s.choice.shade.clone()).as_str() {
        "dark" => true,
        "light" => false,
        _ => window().match_media("(prefers-color-scheme: light)").ok().flatten().is_none_or(|m| !m.matches()),
    }
}
fn recolor() {
    let d = dark();
    let c = with(|a| css(&a.s.roles(d)));
    let root: HtmlElement = doc().document_element().unwrap().unchecked_into();
    let _ = root.set_attribute("style", &format!("{c}color-scheme:{}", if d { "dark" } else { "light" }));
    remember();
    spawn_local(async { colors_to_engine().await; look(json!({"do": "redraw"})); });
    render();
}
async fn colors_to_engine() {
    if with(|a| a.worker.is_none()) { return }
    let d = dark();
    let _ = call("app.set", json!({"key": "dark_color_mode", "value": if d { "1" } else { "0" }})).await;
    let _ = call("look.scene", with(|a| a.s.scene(d))).await;
}

/// Replaces an area when it changed; what had the focus keeps it.
fn area(id: &'static str, html: String) {
    if with(|a| a.shown.get(id) == Some(&html)) { return }
    let Some(e) = el(id) else { return };
    let focus = doc().active_element().filter(|f| e.contains(Some(f))).map(|f| f.id());
    let top = e.scroll_top();
    e.set_inner_html(&html);
    e.set_scroll_top(top);
    with(|a| a.shown.insert(id, html));
    if let Some(f) = focus.filter(|f| !f.is_empty()).and_then(|f| el(&f)) { let _ = f.unchecked_into::<HtmlElement>().focus(); }
}

/// The browser can close the dialog by itself (Escape, Back), and only tells so a little later. What is drawn until then must not open it again, and
/// what is opened until then must not be taken for the one that was closed. So before both, this looks at the dialog itself.
fn settle() {
    let Some(d) = el("dialog") else { return };
    if d.unchecked_ref::<web_sys::HtmlDialogElement>().open() || !with(|a| std::mem::take(&mut a.modal)) { return }
    let was = with(|a| { a.shown.remove("dialog"); a.s.dialog.take() });
    if matches!(was, Some(Dialog::Ask(..))) { tell("answer", &[("data", js(&json!({})))]); }   // the engine waits for it
}

fn render() {
    settle();
    let (head, side, over, foot, dlg, scale, label, tab, say_now) = with(|a| {
        let s = &a.s;
        let z = s.layer_heights().len();
        let p = s.slicing.map(|p| (p / 25.) as u32).filter(|&p| p > a.said);
        if let Some(p) = p { a.said = p; }
        let s = &a.s;
        (view::head(s), view::side(s), view::over(s), view::foot(s), view::dialog(s), if s.tab == Tab::Preview && s.sliced() && z > 0 { Some((z - 1, s.layer())) } else { None }, view::layer_text(s), s.tab, p.map(|p| format!("{} percent", p * 25)))
    });
    if let Some(t) = say_now { say(&t) }
    let body: HtmlElement = doc().body().unwrap();
    let _ = body.set_attribute("data-tab", if tab == Tab::Preview { "preview" } else { "prepare" });
    let _ = body.set_attribute("data-done", &with(|a| a.done).to_string());
    let _ = body.set_attribute("data-busy", if with(|a| a.s.busy.is_some()) { "1" } else { "" });
    area("head", head);
    area("side", side);
    area("over", over);
    area("foot", foot);
    let open = !dlg.is_empty();
    area("dialog", dlg);
    if let Some(d) = el("dialog") {
        let d: web_sys::HtmlDialogElement = d.unchecked_into();
        if open && !d.open() { let _ = d.show_modal(); with(|a| a.modal = true); if let Some(q) = el("query") { let _ = q.unchecked_into::<HtmlElement>().focus(); } }
        if !open && d.open() { with(|a| a.modal = false); d.close(); }
    }
    if let (Some(box_), Some(input)) = (el("scale"), el("layer")) {
        let input: HtmlInputElement = input.unchecked_into();
        match scale {
            Some((max, now)) => {
                let _ = box_.remove_attribute("hidden");
                input.set_max(&max.to_string());
                if doc().active_element().is_none_or(|e| e.id() != "layer") || input.value().is_empty() { input.set_value(&now.to_string()); }
                let _ = input.set_attribute("aria-valuetext", &label.1);
                area("layer-text", label.0);
            }
            None => { let _ = box_.set_attribute("hidden", ""); }
        }
    }
}

fn dialog(d: Option<Dialog>) {
    settle();
    with(|a| { a.s.query.clear(); a.s.dialog = d });
    render();
}
fn hits() {
    let h = with(|a| match a.s.dialog { Some(Dialog::Printer) => view::printer_hits(&a.s), Some(Dialog::Size) => view::size_hits(&a.s), _ => view::material_hits(&a.s) });
    if let Some(e) = el("hits") { e.set_inner_html(&h); e.set_scroll_top(0); }
    with(|a| a.shown.remove("dialog"));
    // the area as it is now, so that the next picture does not take the typed word away
    let now = with(|a| view::dialog(&a.s));
    with(|a| a.shown.insert("dialog", now));
}
/// for screen readers
fn say(t: &str) {
    if let Some(e) = el("say") { e.set_text_content(Some(t)); }
}

// ---- the 3D view -----------------------------------------------------------------------------------------------------------------

fn size() -> (u32, u32, f64) {
    let c: HtmlElement = el("view").unwrap().unchecked_into();
    // more points than two per dot cost time and are not seen
    let k = window().device_pixel_ratio().clamp(1., 2.);
    (((c.client_width() as f64) * k).max(1.) as u32, ((c.client_height() as f64) * k).max(1.) as u32, k)
}
fn canvas() {
    if with(|a| std::mem::replace(&mut a.canvas, true)) { return }
    // a canvas can be handed over once: after a restart of the engine there has to be a new one
    let old = el("view").unwrap();
    let new: web_sys::HtmlCanvasElement = old.clone_node().unwrap().unchecked_into();
    let _ = old.parent_node().unwrap().replace_child(&new, &old);
    with(|a| if let Some(o) = &a.sizes { o.disconnect(); o.observe(&new); });
    let (w, h, _) = size();
    let Ok(off) = new.transfer_control_to_offscreen() else { return };
    off.set_width(w);
    off.set_height(h);
    let o = Object::new();
    for (k, v) in [("type", JsValue::from("canvas")), ("canvas", off.clone().into()), ("width", w.into()), ("height", h.into())] { let _ = Reflect::set(&o, &k.into(), &v); }
    if let Some(wk) = with(|a| a.worker.clone()) { let _ = wk.post_message_with_transfer(&o, &Array::of1(&off)); }
}
fn at(e: &PointerEvent) -> (f64, f64) {
    let (_, _, k) = size();
    (e.offset_x() as f64 * k, e.offset_y() as f64 * k)
}
fn pointer(kind: &str, e: PointerEvent) {
    let (x, y) = at(&e);
    let id = e.pointer_id();
    match kind {
        "down" => {
            let _ = e.target().unwrap().unchecked_into::<Element>().set_pointer_capture(id);
            let one = with(|a| {
                a.fingers.retain(|f| f.0 != id);
                a.fingers.push((id, x, y));
                if a.fingers.len() == 1 { a.moved = 0.; }
                let one = a.fingers.len() == 1 && e.button() == 0 && !e.shift_key() && a.s.tab == Tab::Prepare && a.s.busy.is_none() && a.s.slicing.is_none();
                // the engine says whether this takes hold of a selected part; until then nothing moves
                a.drag = if one { None } else { Some(false) };
                a.at = (x, y);
                one
            });
            if one { look(json!({"do": "drag_start", "x": x, "y": y})); }
        }
        "move" => {
            let Some((fingers, dx, dy)) = with(|a| {
                let f = a.fingers.iter_mut().find(|f| f.0 == id)?;
                let (dx, dy) = (x - f.1, y - f.2);
                let before = a.fingers.clone();
                let f = a.fingers.iter_mut().find(|f| f.0 == id)?;
                f.1 = x; f.2 = y;
                a.moved += dx.hypot(dy);
                Some(((before, a.fingers.clone()), dx, dy))
            }) else { return };
            let (before, now) = fingers;
            let far = with(|a| { a.at = (x, y); a.moved > 6. });
            if now.len() == 1 {
                match with(|a| a.drag) {
                    None => return,
                    Some(true) => { if far { look(json!({"do": "drag_move", "x": x, "y": y})); } return }
                    Some(false) => {}
                }
                look(json!({"do": if e.buttons() & 2 != 0 || e.shift_key() { "pan" } else { "orbit" }, "x": dx, "y": dy}));
            } else {
                let gap = |f: &[(i32, f64, f64)]| (f[0].1 - f[1].1).hypot(f[0].2 - f[1].2).max(1.);
                look(json!({"do": "pan", "x": dx / 2., "y": dy / 2.}));
                look(json!({"do": "zoom", "factor": gap(&now) / gap(&before), "x": (now[0].1 + now[1].1) / 2., "y": (now[0].2 + now[1].2) / 2.}));
            }
        }
        _ => {
            let (last, moved, drag, free) = with(|a| {
                let last = a.fingers.len() == 1;
                a.fingers.retain(|f| f.0 != id);
                (last, a.moved, a.drag, a.s.tab == Tab::Prepare && a.s.busy.is_none() && a.s.slicing.is_none())
            });
            if drag == Some(true) || drag.is_none() { look(json!({"do": "drag_end"})); }
            if last && moved < 6. && kind == "up" && free && e.button() == 0 { look(json!({"do": "pick", "x": x, "y": y})); }
        }
    }
}
fn view_key(e: &KeyboardEvent) -> bool {
    let (w, h, _) = size();
    let mid = (w as f64 / 2., h as f64 / 2.);
    match e.key().as_str() {
        k @ ("ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown") => {
            let (x, y) = match k { "ArrowLeft" => (-30, 0), "ArrowRight" => (30, 0), "ArrowUp" => (0, -30), _ => (0, 30) };
            look(json!({"do": if e.shift_key() { "pan" } else { "orbit" }, "x": x, "y": y}))
        }
        "+" | "=" => look(json!({"do": "zoom", "factor": 1.2, "x": mid.0, "y": mid.1})),
        "-" => look(json!({"do": "zoom", "factor": 1. / 1.2, "x": mid.0, "y": mid.1})),
        "Home" => look(json!({"do": "zoom_to", "name": "all", "room": 0.75})),
        _ => return false,
    }
    true
}

// ---- without a network -------------------------------------------------------------------------------------------------------------

/// Has the service worker keep everything this page needs, and notes when it has.
fn keep_offline() {
    let sw = get(&get(&window(), "navigator"), "serviceWorker");
    let c = get(&sw, "controller");
    if c.is_undefined() || c.is_null() { return }
    let (base, kind, packs) = with(|a| (a.base.clone(), a.kind.clone(), a.packs.clone()));
    let mut l: Vec<String> = ["page.js", "page_bg.wasm", "app.css", "worker.js", "sans.woff2", "brands.json", "res/base.pack", "res/OrcaFilamentLibrary.pack"].iter().map(|f| format!("{base}{f}")).collect();
    for f in ["engine.mjs", "engine.wasm"] { l.push(format!("{base}{kind}/{f}")); }
    for p in packs { l.push(format!("{base}res/{}.pack", js_sys::encode_uri_component(&p))); }
    l.extend(["./", "manifest.webmanifest", "icon.svg", "source.html"].map(String::from));
    if let Ok(f) = get(&c, "postMessage").dyn_into::<Function>() { let _ = f.call1(&c, &js(&json!({"keep": l}))); }
}

// ---- start -------------------------------------------------------------------------------------------------------------------------

#[wasm_bindgen]
pub fn start(base: String, kind: String, threads: u32) {
    console_error_panic_hook::set_once();
    let nav = get(&window(), "navigator");
    let saved = window().local_storage().ok().flatten().and_then(|s| s.get_item(KEEP).ok().flatten()).and_then(|t| serde_json::from_str::<Choice>(&t).ok()).unwrap_or_default();
    with(|a| {
        a.base = base;
        a.kind = kind;
        a.s.threads = threads as usize;
        a.s.memory = get(&nav, "deviceMemory").as_f64().unwrap_or(0.);
        a.s.limit = words::heap_limit(a.s.memory);
        a.s.choice = saved;
    });
    if let Some(w) = window().local_storage().ok().flatten().and_then(|s| s.get_item(DOING).ok().flatten()) { doing(None); with(|a| a.s.notices.push(words::ended_last_time(&w))); }
    recolor();
    let d = doc();
    listen(&d, "click", true, |e| if let Some((x, what)) = target(&e, &["BUTTON"]) { act(&what, "", &x) });
    listen(&d, "change", true, |e| {
        if let Some(i) = e.unchecked_ref::<Event>().target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()).filter(|i| i.id() == "file") {
            let l = i.files();
            let v = l.map(|l| (0..l.length()).filter_map(|k| l.get(k)).collect()).unwrap_or_default();
            open_files(v);
            i.set_value("");
        } else if let Some((x, what)) = target(&e, &["INPUT", "SELECT"]) {
            let v = if let Some(i) = x.dyn_ref::<HtmlInputElement>() { if i.type_() == "checkbox" { i.checked().to_string() } else { i.value() } } else { x.unchecked_ref::<HtmlSelectElement>().value() };
            if what != "query" && what != "layer" { act(&what, &v, &x) }
        }
    });
    listen(&d, "input", true, |e| if let Some((x, what)) = target(&e, &["INPUT"]) { if what == "query" || what == "layer" { act(&what, &x.unchecked_ref::<HtmlInputElement>().value(), &x) } });
    listen(&d, "keydown", false, |e| {
        let e: KeyboardEvent = e.unchecked_into();
        let ctrl = e.ctrl_key() || e.meta_key();
        let on_view = doc().active_element().is_some_and(|x| x.id() == "view");
        let done = match e.key().as_str() {
            "o" if ctrl => { act("open", "", &doc().document_element().unwrap()); true }
            "s" if ctrl => { if with(|a| a.s.sliced()) { save(false) } true }
            "Enter" if ctrl => { if with(|a| a.s.sliced()) { save(false) } else { slice() } true }
            // Enter in a search field takes the first of what was found
            "Enter" if doc().active_element().is_some_and(|x| x.id() == "query") => { if let Ok(Some(b)) = doc().query_selector("#hits button") { b.unchecked_into::<HtmlElement>().click(); } true }
            _ if on_view && !ctrl => view_key(&e),
            _ => false,
        };
        if done { e.prevent_default() }
    });
    // the dialog can also be closed by the browser (Escape, Back)
    if let Some(x) = el("dialog") {
        listen(&x, "close", true, |_| render());
    }
    if let Some(stage) = el("stage") {
        for (k, n) in [("pointerdown", "down"), ("pointermove", "move"), ("pointerup", "up"), ("pointercancel", "up")] {
            listen(&stage, k, true, move |e| { let e: PointerEvent = e.unchecked_into(); if n != "down" || e.target().is_some_and(|t| t.unchecked_ref::<Element>().id() == "view") { pointer(n, e) } });
        }
        listen(&stage, "contextmenu", false, |e| e.unchecked_ref::<Event>().prevent_default());
        listen(&stage, "wheel", false, |e| {
            let e: WheelEvent = e.unchecked_into();
            if e.target().is_none_or(|t| t.unchecked_ref::<Element>().id() != "view") { return }
            e.prevent_default();
            let (_, _, k) = size();
            look(json!({"do": "zoom", "factor": (-e.delta_y() / 600.).exp(), "x": e.offset_x() as f64 * k, "y": e.offset_y() as f64 * k}));
        });
        let c = Closure::wrap(Box::new(|| { let (w, h, _) = size(); tell("size", &[("width", w.into()), ("height", h.into())]) }) as Box<dyn FnMut()>);
        if let Ok(o) = web_sys::ResizeObserver::new(c.as_ref().unchecked_ref()) { with(|a| a.sizes = Some(o)); }
        c.forget();
    }
    for k in ["dragover", "dragleave", "drop"] {
        listen(&d, k, false, move |e| {
            let e: web_sys::DragEvent = e.unchecked_into();
            e.prevent_default();
            let _ = doc().body().unwrap().class_list().toggle_with_force("dragging", k == "dragover");
            if k == "drop" { if let Some(l) = e.data_transfer().and_then(|t| t.files()) { open_files((0..l.length()).filter_map(|i| l.get(i)).collect()); } }
        });
    }
    if let Ok(Some(m)) = window().match_media("(prefers-color-scheme: light)") { listen(&m, "change", true, |_| recolor()); }
    let sw = get(&nav, "serviceWorker");
    if let Some(t) = sw.dyn_ref::<web_sys::EventTarget>() { listen(t, "message", true, |e| if get(&get(&e, "data"), "kept").is_truthy() { with(|a| a.s.offline = true); render() }); }
    spawn_local(async {
        let url = with(|a| format!("{}brands.json", a.base));
        let brands = async { let r: web_sys::Response = JsFuture::from(window().fetch_with_str(&url)).await.ok()?.unchecked_into(); JsFuture::from(r.text().ok()?).await.ok()?.as_string() }.await;
        with(|a| a.s.brands = brands.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default());
        if with(|a| a.s.brands.is_empty()) { return never("The page could not be fetched completely", "Check the network and reload.") }
        start_engine().await;
    });
}

/// the control an event belongs to, when it is one of these kinds and can be used
fn target(e: &JsValue, tags: &[&str]) -> Option<(Element, String)> {
    let x = e.unchecked_ref::<Event>().target()?.dyn_into::<Element>().ok()?.closest("[data-do]").ok()??;
    let what = x.get_attribute("data-do")?;
    (tags.contains(&x.tag_name().as_str()) && !x.has_attribute("disabled")).then_some((x, what))
}
