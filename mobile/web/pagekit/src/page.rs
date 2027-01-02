//! Wires the views to the document and to the engine's worker. One rule keeps it simple: nothing borrows the state while it waits or
//! while it calls something that could come back here.
use crate::{
    examples, learn::{self, Guide},
    middle::{self, Def, Kind as What},
    network::{self, Link, Made, Net, Way as To},
    models::{self, Arrival, Browser, Quick, Step, Way},
    panel, settings,
    state::{Along, Choice, Dialog, Mode, Phase, Slot, State, Tab, css, file_name},
    units::{self, Unit},
    view,
    words::{self, Notice, Tone},
};
use station::{direct::Door, web::{Direct, Heard, Permission, Station, permission}, wire::{Filament, Job as Print, News, Order, Pass, Printer, SpoolNumber, Stage, Takes, Trouble}};
use js_sys::{Array, Function, Object, Promise, Reflect, Uint8Array};
use serde_json::{Value, json};
use std::{cell::RefCell, collections::{HashMap, VecDeque}, future::Future, pin::Pin};
use wasm_bindgen::{JsCast, prelude::*};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{Document, Element, Event, File, HtmlElement, HtmlInputElement, HtmlSelectElement, KeyboardEvent, MessageEvent, PointerEvent, WheelEvent, Window, Worker};

#[path = "designing.rs"]
mod designing;
#[path = "gallery.rs"]
mod gallery;
#[path = "making.rs"]
mod making;

type Answer = Result<JsValue, String>;
// other pages may live at the same address (user.github.io), so the names say whose they are
const KEEP: &str = "oneslicer-web.choice";
const DOING: &str = "oneslicer-web.doing";
/// the person's own presets: {path below /data/user: text}
const PRESETS: &str = "oneslicer-web.presets";
/// models that were opened before: the list here, the files in a box of the browser's storage
const RECENT: &str = "oneslicer-web.recent";
const RECENT_BOX: &str = "oneslicer-recent";
/// while a guided example runs: what it changed, so that a page closed in the middle of it gives that back at the next visit
const GUIDE: &str = "oneslicer-web.guide";
/// what lay on the plate of a phone when it was put away: the system may end a page that nobody looks at. When and what here, the project beside
/// the recent models.
const KEPT: &str = "oneslicer-web.kept";
/// the print station or printer this browser may use. Whoever has this can print there, so it is in no message and in no address.
const NETWORK: &str = "oneslicer-web.network";
/// "no": the person has read that the page has a new address
const ADDRESS: &str = "oneslicer-web.address";
const KINDS: [&str; 3] = ["print", "filament", "printer"];
type Job = Pin<Box<dyn Future<Output = Result<(), String>>>>;

// The files of single tools (network, heights, changes, ...) hold what they show and what they do; these are what they may use of the page.
#[derive(Default)]
pub(crate) struct App {
    pub(crate) s: State,
    worker: Option<Worker>,
    /// where the files of this version are
    pub(crate) base: String,
    pub(crate) kind: String,
    next: u32,
    waiting: HashMap<u32, (Function, Function)>,
    loaded: Option<(Function, Function)>,
    /// what each area shows now, so that only what changed is replaced
    shown: HashMap<&'static str, String>,
    /// the models on the plate, to open them again when the engine had to be started again
    pub(crate) files: Vec<File>,
    pub(crate) packs: Vec<String>,
    /// files that only some people need, to keep once they were needed
    more: Vec<String>,
    /// the STEP file that is being read, or was shown coarser than it is
    pub(crate) step: crate::step::Reading,
    /// brands whose build plates are there, and the one that is being fetched
    plates: Vec<String>,
    plate_comes: String,
    canvas: bool,
    sizes: Option<web_sys::ResizeObserver>,
    /// MB the engine has now
    heap: f64,
    fingers: Vec<(i32, f64, f64)>,
    /// things came from the old address since this page was loaded (moving.rs)
    came: bool,
    /// a slider of the preview is held, and the page is drawn again in a moment
    sliding: bool,
    soon: bool,
    moved: f64,
    /// where the pointer is, in the picture
    at: (f64, f64),
    drag: Option<bool>,
    said: u32,
    /// jobs that came to their end, for the tests (data-done)
    done: u32,
    /// without threads: what the command that runs now asked, and who waits for the answer to it
    questions: Vec<Value>,
    waiter: Option<Function>,
    /// Ctrl or Shift was held at the last press
    many: bool,
    /// the engine's table of keyboard shortcuts
    pub(crate) keys: Value,
    /// seconds since the last word from the engine, and whether it was started again because of that
    silent: u32,
    /// without threads: the address the engine looks for while it works
    pub(crate) stays: Option<String>,
    woken: bool,
    restarts: u32,
    /// how many slices there were: what belongs to one of them carries its number
    slices: u64,
    /// the dialog was put on the screen, and nothing here has closed it since
    modal: bool,
    /// what was asked for while something else was being done: it follows, nothing is dropped
    later: VecDeque<(String, Job)>,
    slice_after: bool,
    /// the slice is of all plates, and the plates it is done with
    all: bool,
    fresh: Vec<usize>,
    /// models that came in and wait: for the answer what they are for, or for the engine to be there
    arrived: Vec<(Vec<File>, String)>,
    /// the printer was asked for before the engine was there
    asked: bool,
    /// models that were opened before the engine or the printer was there
    early: Vec<File>,
    /// the plate as it was last put away on a phone, whether that is going on now, and how often something changed
    put_away: String,
    putting: bool,
    changes: u32,
    /// a print file that is made and waits for the tap that shares it
    ready_file: Option<(u64, File)>,
    /// a picture code led here
    invited: bool,
    /// a ZIP file whose models are being chosen: where it lies, where its models are from, and what they are for ("": ask)
    zip: Option<(String, String, String)>,
    /// the site the models come from that are being opened now, and settings that only they get
    from: String,
    own: Value,
    /// the control the guide marks now
    marked: String,
    /// the sheet of a phone is being dragged: where the finger came down, how high it was, where the finger is and since when, and whether it moved
    slide: Option<Slide>,
    slid: bool,
    /// fingers on a small picture: the last tap (time and place), the press that may become a long one, and that it did
    tap: (f64, f64, f64),
    press: u32,
    long: bool,
    /// where the magnifier looks
    glass: Option<(f64, f64)>,
    /// settings are being put on again: questions about them were answered when they were set
    quiet: bool,
    /// only the strength was changed: what other strengths took stays known
    pub(crate) strength_only: bool,
    /// the engine looks what is under the mouse: no second question meanwhile
    pub(crate) looking: bool,
    /// a slider of the settings is held: its area is not drawn anew meanwhile
    pub(crate) held: bool,
    /// the settings are drawn anew even when the text is the same: a control may show what was not taken over
    pub(crate) anew: bool,
    anew_tool: bool,
    /// the field somebody types in and has not left yet: what stands there is theirs, also when the panel is drawn anew
    typing: String,
    /// the part that is pressed next shall get its menu
    menu_next: bool,
    /// the height the cut shall have next, while its slider is held
    cut_next: Option<f64>,
    cutting: bool,
    /// the brush touched the part
    painted: bool,
    /// without threads: the plate as it was before the slice that runs, because stopping it means starting the engine again
    kept: Option<File>,
}

#[derive(Clone, Copy)]
struct Slide {
    from: f64,
    height: f64,
    at: (f64, f64),
    speed: f64,
    moved: bool,
}

thread_local! {
    static APP: RefCell<App> = RefCell::new(App::default());
    static HOLD: RefCell<Vec<Closure<dyn Fn(JsValue)>>> = const { RefCell::new(vec![]) };
}

/// What this browser may print on.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
enum Known {
    Station(Pass),
    Direct(Door, String),
}
/// The open connection. It is apart from the state, because what is dropped here may still say something.
#[derive(Default)]
struct Connection {
    known: Option<Known>,
    station: Option<Station>,
    direct: Option<Direct>,
    file: Option<web_sys::Blob>,
    /// every try has its number: an answer to one that was given up is not heard any more
    round: u32,
}
thread_local! { static NET: RefCell<Connection> = RefCell::new(Connection::default()); }
fn net<R>(f: impl FnOnce(&mut Connection) -> R) -> R {
    NET.with(|n| f(&mut n.borrow_mut()))
}

pub(crate) fn with<R>(f: impl FnOnce(&mut App) -> R) -> R {
    APP.with(|a| f(&mut a.borrow_mut()))
}
pub(crate) fn window() -> Window {
    web_sys::window().unwrap()
}
pub(crate) fn doc() -> Document {
    window().document().unwrap()
}
pub(crate) fn el(id: &str) -> Option<Element> {
    doc().get_element_by_id(id)
}
pub(crate) fn js(v: &Value) -> JsValue {
    js_sys::JSON::parse(&v.to_string()).unwrap_or(JsValue::NULL)
}
pub(crate) fn get(o: &JsValue, k: &str) -> JsValue {
    Reflect::get(o, &k.into()).unwrap_or(JsValue::UNDEFINED)
}
fn text(o: &JsValue, k: &str) -> String {
    get(o, k).as_string().unwrap_or_default()
}
pub(crate) fn error_text(e: &JsValue) -> String {
    e.as_string().or_else(|| get(e, "message").as_string()).unwrap_or_else(|| "unknown error".into())
}
pub(crate) fn listen(target: &web_sys::EventTarget, kind: &str, passive: bool, f: impl FnMut(JsValue) + 'static) {
    // An event in the middle of another one of its kind waits. Nobody did anything when a field is replaced (see `area`).
    let f = std::rc::Rc::new(RefCell::new(f));
    let leaves = matches!(kind, "change" | "focusout");
    let c = Closure::wrap(Box::new(move |e: JsValue| {
        if leaves && REPLACING.get() { return }
        if let Ok(mut now) = f.try_borrow_mut() { return now(e) }
        let f = f.clone();
        spawn_local(async move { if let Ok(mut now) = f.try_borrow_mut() { now(e) } });
    }) as Box<dyn Fn(JsValue)>);
    let o = web_sys::AddEventListenerOptions::new();
    o.set_passive(passive);
    let _ = target.add_event_listener_with_callback_and_add_event_listener_options(kind, c.as_ref().unchecked_ref(), &o);
    HOLD.with(|h| h.borrow_mut().push(c));
}
pub(crate) async fn sleep(ms: i32) {
    let p = Promise::new(&mut |ok, _| { let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(&ok, ms); });
    let _ = JsFuture::from(p).await;
}

// ---- the engine ----------------------------------------------------------------------------------------------------------------

/// Sends the worker a request and waits for its answer.
pub(crate) async fn ask(mut m: Vec<(&str, JsValue)>, give: Option<JsValue>) -> Answer {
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
pub(crate) async fn call(cmd: &str, args: Value) -> Result<Value, String> {
    if with(|a| a.kind == "st") { asked_after(cmd, args).await } else { order(cmd, args).await }
}
/// Without threads the engine cannot wait for an answer: it goes on with what is said by closing the box, and tells what it asked. The same
/// boxes come up then. When somebody says something else, the command is taken back and given once more, together with the answers.
async fn asked_after(cmd: &str, args: Value) -> Result<Value, String> {
    let mut answers: Vec<Value> = vec![];
    loop {
        if !answers.is_empty() { order("host.answers", json!({"answers": answers})).await?; }
        with(|a| a.questions.clear());
        let r = order(cmd, args.clone()).await;
        let asked = with(|a| std::mem::take(&mut a.questions));
        if !answers.is_empty() { order("host.answers", json!({"answers": []})).await?; }
        let mut other = None;
        for q in asked {
            let said = match asks(&q) {
                Some(said) => said,
                None => {
                    let p = Promise::new(&mut |ok, _| with(|a| a.waiter = Some(ok)));
                    render();
                    let said = JsFuture::from(p).await.ok().and_then(|v| v.as_string()).unwrap_or_default();
                    serde_json::from_str(&said).unwrap_or(json!({}))
                }
            };
            let same = said.as_object().is_none_or(|o| o.is_empty()) || said["id"].is_i64() && said["id"] == q["taken"];
            answers.push(said);
            if !same { other = Some(q["began"].clone()); break }
        }
        let Some(began) = other.filter(|_| answers.len() < 30) else { return r };
        order("host.back", json!({"to": began})).await?;
    }
}
/// Shows a question of the engine. `Some`: the page knows the answer itself, or there is nothing to decide.
fn asks(v: &Value) -> Option<Value> {
    // "how large shall it be?" for a shape of the menu
    if v["kind"] == "open_file" { return Some(crate::texture::run::file().unwrap_or(json!({}))) }
    if v["kind"] == "mixed_filament" { settle(); crate::mixing::ask(v.clone()); return None }
    if v["kind"] == "color_decompose" { settle(); return crate::apart::ask(v.clone()) }
    if v["kind"] == "shape_size" { settle(); with(|a| a.s.dialog = Some(Dialog::Extra("shape".into(), v.clone()))); return None }
    // changed values are put on again after another preset is chosen
    if v["kind"] == "unsaved_changes" { return Some(json!({"action": "discard"})) }
    if with(|a| a.quiet) { return Some(json!({})) }
    let buttons: Vec<(i64, String)> = v["buttons"].as_array().into_iter().flatten().map(|b| (b["id"].as_i64().unwrap_or(0), b["label"].as_str().unwrap_or("OK").to_string())).collect();
    // a message with nothing to decide becomes a notice; what the page has no form for gets the usual answer
    if v["kind"] == "message" && buttons.len() < 2 { message(v); return Some(json!({})) }
    if buttons.is_empty() { return Some(json!({})) }
    settle();
    with(|a| a.s.dialog = Some(Dialog::Ask(v["caption"].as_str().filter(|c| !c.is_empty()).unwrap_or("One question").into(), v["message"].as_str().unwrap_or("").into(), buttons, v["main"].as_i64())));
    None
}
/// The answer goes to the engine that waits for it, or to the command that is given once more.
pub(crate) fn answer(said: Value) {
    match with(|a| a.waiter.take()) {
        Some(ok) => { let _ = ok.call1(&JsValue::NULL, &said.to_string().into()); }
        None => if with(|a| a.kind == "mt") { tell("answer", &[("data", js(&said))]) },
    }
}
/// For what does not wait in the engine's line, also while a question is open.
pub(crate) async fn call_beside(cmd: &str, args: Value) -> Result<Value, String> {
    order(cmd, args).await
}
async fn order(cmd: &str, args: Value) -> Result<Value, String> {
    let r = ask(vec![("type", "call".into()), ("cmd", cmd.into()), ("args", js(&args))], None).await?;
    Ok(serde_json::from_str(&r.as_string().unwrap_or_default()).unwrap_or(Value::Null))
}
pub(crate) fn tell(kind: &str, fields: &[(&str, JsValue)]) {
    let o = Object::new();
    let _ = Reflect::set(&o, &"type".into(), &kind.into());
    for (k, v) in fields { let _ = Reflect::set(&o, &(*k).into(), v); }
    if let Some(w) = with(|a| a.worker.clone()) { let _ = w.post_message(&o); }
}
pub(crate) fn look(what: Value) {
    tell("view", &[("what", js(&what))]);
}

fn from_worker(e: MessageEvent) {
    let m = e.data();
    let (event, data) = (text(&m, "event"), text(&m, "data"));
    with(|a| a.silent = 0);
    match event.as_str() {
        "loaded" => { crate::speed::engine_there(); if let Some((ok, _)) = with(|a| a.loaded.take()) { let _ = ok.call1(&JsValue::NULL, &data.into()); } }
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
        "fetched" => {
            let v: Value = serde_json::from_str(&data).unwrap_or(Value::Null);
            with(|a| a.s.fetched = (v[0].as_f64().unwrap_or(0.), v[1].as_f64().unwrap_or(0.)));
            if with(|a| a.s.phase == Phase::Starting) { render() }
        }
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
        "preview" => { took_preview(v); crate::changes::look_up(); crate::code::run::moved(); return render_soon(0) }
        "ask" => if let Some(said) = asks(&v) { answer(said) },
        "cad" => return designing::changed(),
        "camera" => return designing::camera(&v),
        "drag" => return with(|a| { a.painted |= v == true; a.drag = Some(v == true && !a.fingers.is_empty()) }),
        "drag_end" => {
            let tool = with(|a| a.s.tool.clone());
            // a brush is lifted: the part is painted now
            if crate::tools::painting(&tool) { if with(|a| std::mem::take(&mut a.painted)) { job("", refresh()); } return }
            if v["matrix"].is_array() { job("", async move { call("selection.transform_world", json!({"matrix": v["matrix"], "name": v["name"]})).await?; refresh().await }); return }
            if v["gizmo"] == "layers" { return job("", refresh()); }
            if v["gizmo"] == "cut" {
                job("", async move { if v["connector"].is_number() { call("gizmo.cut_connector_move", json!({"index": v["connector"], "pos": v["pos"]})).await?; } tool_info().await });
                return
            }
            let d: Vec<f64> = v.as_array().map(|d| d.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
            if d.iter().all(|x| x.abs() <= 0.01) && matches!(tool.as_str(), "Text shape" | "SVG" | "Brim ears") { job("", refresh()) }
            if v["wipe_tower"].is_number() { job("Moving", async move { call("wipe_tower.move", json!({"plate": v["wipe_tower"], "delta": v["delta"]})).await?; refresh().await }); }
            else if d.iter().any(|x| x.abs() > 0.01) { job("Moving", async move { call("selection.translate", json!({"delta": d})).await?; refresh().await }); }
            return
        }
        "pick" => {
            if v["design"] == true { return designing::touched() }
            if v["flatten"].is_object() { let f = v["flatten"].clone(); job("Laying it on this face", async move { call("object.lay_on_face", json!({"obj": f["obj"], "inst": f["inst"], "normal": f["normal"]})).await?; refresh().await }); return }
            let hit = v["obj"].as_i64().filter(|_| v["hit"] == true);
            let menu = with(|a| std::mem::take(&mut a.menu_next));
            if hit.is_some() || with(|a| a.s.project["selection"].as_array().is_some_and(|l| !l.is_empty())) { select(hit); }
            if menu { crate::part_menu::run::open(None) }
            return
        }
        // without threads nothing can wait for an answer: the engine took the usual one
        "not_asked" => { with(|a| a.questions.push(v)); return }
        "toast" => with(|a| a.s.notices.push(Notice::new(Tone::Info, v["text"].as_str().unwrap_or(""), "", &[]))),
        "slice" => with(|a| match v["state"].as_str() {
            Some("progress") => a.s.slicing = Some(State::progress(&v)),
            Some("warning") | None => {}
            _ => {
                let n = v["plate"].as_u64().unwrap_or(0) as usize;
                a.fresh.push(n);
                a.s.results.insert(n, v.clone());
                if !a.all || n == a.s.plate() { a.s.result = v.clone(); }
            }
        }),
        "progress" => crate::work::on_page::event(&v),
        // something the engine finished beside its commands, and takes over with the next one
        "call_after" => return spawn_local(async {
            let _ = call_beside("core.call_after", json!({})).await;
            look(json!({"do": "redraw"}));
            if with(|a| a.s.tool == crate::texture::TOOL && a.s.busy.is_none()) { job("", tool_info()); }
        }),
        // a press in the picture changed what the box of the tool shows
        "gizmo_changed" => { if with(|a| a.s.tool == crate::texture::TOOL) { job("", tool_info()); } return }
        "compare" => return crate::compare_box::event(&v),
        "sections" => return crate::colors_box::event(&v),
        "slice_finished" => { spawn_local(after_slice()); return }
        _ => return,
    }
    render();
}

/// The engine is gone: say why, start it again, keep the choices.
fn died(why: &str) {
    doing(None);
    if with(|a| a.waiter.is_some()) { answer(json!({})); }   // no engine waits for it any more
    designing::gone();
    making::gone();
    web_sys::console::error_1(&why.into());
    let (waiting, first) = with(|a| {
        if let Some(w) = a.worker.take() { w.terminate(); }
        a.s.slicing = None;
        a.s.busy = None;
        a.s.work = None;
        let n = words::why_it_stopped(why, std::mem::take(&mut a.heap), a.s.limit);
        a.s.notices.push(n);
        a.s.project = Value::Null;
        a.s.result = Value::Null;
        a.s.results.clear();
        a.s.check = Value::Null;
        a.s.tool.clear();
        a.s.scope = None;
        a.s.quick = None;
        a.s.guide = None;
        if a.s.dialog == Some(Dialog::Quick) { a.s.dialog = None; }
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

/// Seconds without a word from the engine while the page waits for it at the start: more than the slowest phone takes for one command there.
const SILENT: u32 = 20;
/// Once in many hundred starts the engine stood still with a command and never answered. Then it is ended and started again, once; nothing is lost by
/// that, because everything that is kept is only read when the engine is ready.
async fn watch_start() {
    let mine = with(|a| { a.silent = 0; a.restarts });
    loop {
        sleep(1000).await;
        let (over, s) = with(|a| { a.silent += u32::from(!a.waiting.is_empty()); (a.s.phase != Phase::Starting || a.restarts != mine, a.silent) });
        if over { return }
        if s < SILENT { continue }
        if with(|a| std::mem::replace(&mut a.woken, true)) {
            let w = with(|a| a.worker.take());
            if let Some(w) = w { w.terminate(); }
            return never("The engine does not start", "It was started twice and did not answer. Close other tabs and reload the page; your settings and what was on the plate are kept.");
        }
        return died(words::NO_ANSWER);
    }
}

async fn start_engine() {
    with(|a| { a.s.phase = Phase::Starting; a.s.inside = 0.; a.packs.clear(); a.plates.clear(); a.plate_comes.clear(); a.canvas = false; a.s.busy = Some("Fetching the slicing engine".into()); });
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
    crate::work::on_page::address();
    if JsFuture::from(p).await.is_err() { return }
    spawn_local(watch_start());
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
    // the person's own presets lie in the browser's storage between visits
    if let Some(t) = stored(PRESETS).filter(|_| !came()) { let _ = ask(vec![("type", "files".into()), ("root", USER.into()), ("files", js(&serde_json::from_str(&t).unwrap_or(json!({}))))], None).await; }
    call("init", json!({"resources": "/res", "data": "/data", "language": "en", "presets_with_printer": true})).await?;
    crate::own_plate::put_back().await;
    // opening a project instead of what is there is asked once; a second question about saving that first is not needed
    call("app.set", json!({"key": "save_project_choise", "value": "no"})).await?;
    // how fine a STEP file becomes is settled before the engine sees it
    call("app.set", json!({"key": "enable_step_mesh_setting", "value": "false"})).await?;
    // no copies of open projects for the case of a crash: they would lie in this page's memory and go with it
    call("prefs.set", json!({"kind": "backup", "value": false})).await?;
    colors_to_engine().await;
    crate::keys::learn().await?;
    let c = with(|a| a.s.choice.clone());
    if with(|a| !a.s.brands.iter().any(|b| b.id == c.brand && b.models.iter().any(|m| m.0 == c.model))) {
        settle();
        // it was asked while the engine was on its way: it may still be open with something typed, or it was closed, and then it stays closed
        with(|a| { a.s.phase = Phase::FirstPrinter; if !a.asked { a.s.dialog = Some(Dialog::Printer); a.s.query.clear(); } });
        return Ok(());
    }
    if with(|a| a.s.mode()) == Mode::Pro { need_pro().await?; }
    // chosen a moment ago, while the engine was on its way: then nothing is there that could be put on again, and the maker's own material is taken
    let old = Some(c.clone()).filter(|c| !c.slots.is_empty());
    if old.is_none() { with(|a| a.s.choice.brand.clear()); }
    let along = if old.is_some() { Along::All } else { Along::Nozzle };
    set_printer(c.brand, c.model, c.nozzle, old, along).await?;
    take_out().await?;
    // the page was closed in the middle of a guided example: its settings go back, its part is gone anyway
    let Some(keep) = stored(GUIDE).filter(|_| with(|a| a.s.guide.is_none())).and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return Ok(()) };
    commands(with(|a| learn::leave(&a.s, &keep)).into_iter().filter(|c| c.0 == "config.set").collect()).await?;
    crate::strengths::back(&keep["strength"]).await?;
    keep_guide(None);
    refresh().await
}

// ---- a phone that ends the page while nobody looks ---------------------------------------------------------------------------------------------

fn at_kept() -> Array {
    Array::of1(&"./recent/kept".into())
}
/// what is on the plate, in one text: when it is the same as last time nothing has to be put away
fn on_plate() -> String {
    with(|a| { let mut p = a.s.project.clone(); if let Some(o) = p.as_object_mut() { for k in ["selection", "can_undo", "can_redo"] { o.remove(k); } } format!("{p}{}", a.s.values["#"]["v"]) })
}
/// Puts the open project into the browser's storage, on a phone only. `now`: the page goes out of sight, and may not come back.
fn put_away(now: bool) {
    let (phone, busy, any, guided, facets) = with(|a| (a.s.phone, a.s.calib.before.is_some() || a.putting || a.s.phase != Phase::Ready || a.s.slicing.is_some() || a.s.busy.is_some(), !a.s.parts().is_empty(), a.s.guide.is_some(), a.s.parts().iter().filter_map(|p| p["facets"].as_f64()).sum::<f64>()));
    if !phone || busy || guided || came() || !now && facets > 200e3 { return }
    let is = if any { on_plate() } else { String::new() };
    if with(|a| a.put_away == is) { return }
    with(|a| { a.putting = true; a.put_away = is; });
    spawn_local(async move {
        let r = async {
            let b = box_of(RECENT_BOX).await?;
            let st = window().local_storage().ok().flatten()?;
            if !any { let _ = st.remove_item(KEPT); return later(&b, "delete", &at_kept()).await.map(|_| ()) }
            let path = "/out/kept-away.3mf";
            call("project.save", json!({"path": path})).await.ok()?;
            let data = ask(vec![("type", "read".into()), ("path", path.into()), ("remove", true.into())], None).await.ok()?;
            let to = at_kept();
            to.push(&web_sys::Response::new_with_opt_buffer_source(Some(data.unchecked_ref())).ok()?.into());
            later(&b, "put", &to).await?;
            st.set_item(KEPT, &json!({"when": js_sys::Date::now(), "model": with(|a| a.s.choice.model.clone())}).to_string()).ok()
        }.await;
        with(|a| { a.putting = false; if r.is_none() { a.put_away.clear(); } });
    });
}
/// The plate of last time is there again.
async fn take_out() -> Result<(), String> {
    if !with(|a| a.s.phone && a.s.parts().is_empty() && a.early.is_empty() && a.arrived.is_empty()) { return Ok(()) }
    let Some(k) = stored(KEPT).and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return Ok(()) };
    // it is tried once: a project that ends the page must not do so for ever
    if let Ok(Some(st)) = window().local_storage() { let _ = st.remove_item(KEPT); }
    let file = async { let r: web_sys::Response = later(&box_of(RECENT_BOX).await?, "match", &at_kept()).await?.dyn_into().ok()?; JsFuture::from(r.array_buffer().ok()?).await.ok() }.await;
    let Some(b) = file else { return Ok(()) };
    let path = "/in/kept.3mf";
    ask(vec![("type", "write".into()), ("path", path.into()), ("data", b.clone())], Some(b)).await?;
    let whole = with(|a| k["model"] == a.s.choice.model.as_str());
    let r = call("project.load", json!({"paths": [path], "load_config": whole, "ask_multi": false})).await;
    let _ = ask(vec![("type", "remove".into()), ("path", path.into())], None).await;
    if r.is_err() { return Ok(()) }
    if whole { adopt().await?; } else { refresh().await?; }
    crate::leaflet::arrived(KEPT_NAME).await;
    look(json!({"do": "zoom_to", "name": "all", "room": 0.75}));
    if !with(|a| a.s.parts().is_empty()) { with_note(Notice::new(Tone::Info, "Your plate is as you left it", format!("From {}. It was kept on this device only.", words::ago(js_sys::Date::now(), k["when"].as_f64().unwrap_or(0.))), &[("empty-plate", "Start with an empty one")])); }
    Ok(())
}

/// What only Pro needs: its pages, the engine's descriptions and lists.
async fn need_pro() -> Result<(), String> {
    if with(|a| !a.s.layout.is_null()) { return Ok(()) }
    let url = with(|a| format!("{}layout.json", a.base));
    let layout = async { let r: web_sys::Response = JsFuture::from(window().fetch_with_str(&url)).await.ok()?.unchecked_into(); if !r.ok() { return None } JsFuture::from(r.text().ok()?).await.ok()?.as_string() }.await;
    let layout: Value = layout.and_then(|t| serde_json::from_str(&t).ok()).ok_or("The list of all settings could not be fetched. Is there a network?")?;
    let (schema, lists) = (call("config.schema", json!({})).await?, call("layout.lists", json!({})).await?);
    with(|a| { a.s.schema = schema; a.s.lists = lists; a.s.layout = layout; });
    Ok(())
}

fn stored(key: &str) -> Option<String> {
    window().local_storage().ok().flatten()?.get_item(key).ok().flatten()
}

/// Fetches a brand's presets once.
pub(crate) async fn need(brand: &str) -> Result<(), String> {
    if with(|a| a.packs.iter().any(|p| p == brand)) { return Ok(()) }
    ask(vec![("type", "pack".into()), ("name", brand.into())], None).await.map_err(|_| "The presets of this brand could not be fetched. Is there a network?".to_string())?;
    with(|a| a.packs.push(brand.into()));
    Ok(())
}

pub(crate) async fn set_printer(brand: String, model: String, nozzle: String, old: Option<Choice>, along: Along) -> Result<(), String> {
    need(&brand).await?;
    let first = old.is_none() && with(|a| a.s.choice.brand.is_empty());
    // what the strength and the extras set belongs to the presets that go; the new print preset gets its own below, in `quality`
    if along != Along::All && !first { crate::strengths::step("take").await?; }
    let kinds: Vec<String> = if first { vec!["PLA".into()] } else { with(|a| a.s.materials().iter().map(|(_, f)| f["type"].as_str().unwrap_or("").to_string()).collect()) };
    call("printer.only", json!({"maker": brand, "model": model})).await?;
    let st = call("presets.state", json!({})).await?;
    let variants = st["printer"]["variants"].as_array().cloned().unwrap_or_default();
    if let Some(v) = variants.iter().find(|v| v["variant"] == nozzle.as_str()).or(variants.first()) {
        if v["selected"] != true { call("presets.select", json!({"type": "printer", "name": v["name"], "force": true})).await?; }
        with(|a| a.s.choice.nozzle = v["variant"].as_str().unwrap_or("").into());
    }
    with(|a| { a.s.choice.brand = brand; a.s.choice.model = model; });
    let c = old.unwrap_or_else(|| with(|a| Choice { bed: 0, slots: vec![], factors: vec![], amounts: vec![], changed: Default::default(), preset: String::new(), own_printer: String::new(), edit: 0, ..a.s.choice.clone() }));
    if along == Along::All && !c.own_printer.is_empty() && listed("printer", &c.own_printer).await? { call("presets.select", json!({"type": "printer", "name": c.own_printer, "force": true})).await?; }
    if first { let _ = call("presets.filament_color", json!({"slot": 0, "color": "#C9CDD2"})).await; }
    if c.bed > 0 { let _ = call("presets.bed_type", json!({"value": c.bed})).await; }
    for (i, slot) in c.slots.iter().enumerate().take(16) {
        if i > 0 && with(|a| a.s.materials().len()) <= i { call("filaments.add", json!({})).await?; refresh().await?; }
        // a material of another printer or an older version is passed over; the maker's own stays
        if listed("filament", &slot.preset).await? { let _ = call("presets.select", json!({"type": "filament", "slot": i, "name": slot.preset})).await; }
        let _ = call("presets.filament_color", json!({"slot": i, "color": slot.color})).await;
    }
    if along == Along::All { crate::purging::put_on(&c).await?; }
    // on another printer the slots keep their kind of material
    if c.slots.is_empty() {
        let st = call("presets.state", json!({})).await?;
        let (on, more) = materials().await?;
        // what is switched on by itself is what the maker suggests
        let usual: Vec<String> = on.iter().filter_map(|m| m["name"].as_str().map(str::to_string)).collect();
        let now = st["filaments"].as_array().cloned().unwrap_or_default();
        for (i, name) in settings::same_kinds(&kinds, &now, &[on, more].concat(), &usual) { call("presets.select", json!({"type": "filament", "slot": i, "name": name})).await?; }
    }
    refresh().await?;
    if c.edit > 0 { edit(c.edit).await?; }
    // the print preset: one chosen by its name, or the one of a quality
    if along == Along::All && !c.preset.is_empty() && listed("print", &c.preset).await? {
        call("presets.select", json!({"type": "print", "name": c.preset, "force": true})).await?;
        refresh().await?;
        put_on(c.carry(along)).await?;
    } else {
        quality(if c.quality.is_empty() { "standard" } else { &c.quality }, &c, along).await?;
    }
    // the settings of a material go along only when it is the same one
    if along == Along::Nozzle && c.slots.get(c.edit).is_some_and(|x| with(|a| a.s.conf["filament"]["preset"] == x.preset.as_str())) { put_on(Choice { changed: c.changed.clone().into_iter().filter(|x| x.0 == "filament").collect(), ..Default::default() }.carry(Along::All)).await?; }
    if along == Along::All { crate::strengths::again(&c.strength).await?; } else { crate::strengths::step("put").await?; }
    with(|a| { a.s.materials = Value::Null; a.s.phase = Phase::Ready; });
    refresh().await?;
    canvas();
    look(json!({"do": "zoom_to", "name": "plate"}));
    keep_offline();
    spawn_local(gallery::load_own());
    spawn_local(async {
        sleep(0).await;
        let early = with(|a| { let l = std::mem::take(&mut a.early); if !l.is_empty() { a.s.notices.retain(|n| !["The engine is on its way", "Choose your printer first"].contains(&n.title.as_str())); } l });
        if !early.is_empty() { open_files(early); }
        // the picture code of a station led here: its address and code are filled in, the tap is the person's
        if with(|a| std::mem::take(&mut a.invited)) { net_know(None); dialog(Some(Dialog::Net)); }
        nozzle_note();
        next_arrival();
    });
    Ok(())
}

/// Older versions of the page began with the first nozzle in the maker's list, often 0.2 mm. Who still has that one is asked, once; nothing is changed silently.
fn nozzle_note() {
    let Some((now, usual)) = with(|a| a.s.unusual_nozzle().map(|u| (a.s.choice.nozzle.clone(), u))) else {
        if with(|a| !std::mem::replace(&mut a.s.choice.nozzle_sure, true)) { remember() }
        return
    };
    with_note(Notice::new(Tone::Warn, &format!("Your printer is set to a {now} mm nozzle"), format!("Most have {usual} mm."), &[(&format!("nozzle-use:{usual}"), &format!("Use {usual} mm")), (&format!("nozzle-use:{now}"), &format!("Keep {now} mm"))]));
}

/// is there a preset with this name that fits?
async fn listed(kind: &str, name: &str) -> Result<bool, String> {
    let has = |l: &[Value]| l.iter().any(|m| m["name"] == name);
    if kind == "filament" { let (on, more) = materials().await?; return Ok(has(&on) || has(&more)) }
    Ok(call("presets.list", json!({"type": kind})).await?.as_array().is_some_and(|l| has(l)))
}
/// The materials that fit the printer: those that are switched on, and all others. Choosing one of these switches it on.
async fn materials() -> Result<(Vec<Value>, Vec<Value>), String> {
    let on = call("presets.list", json!({"type": "filament"})).await?;
    let more = call("presets.list", json!({"type": "filament", "hidden": true})).await?;
    let l = |v: Value| v.as_array().cloned().unwrap_or_default();
    Ok((l(on), l(more)))
}

/// The printer has these filament units from now on: other presets where they need them, the settings a printer we do not know needs, and, with `fill`, as
/// many filaments as slots. Kept for the next visit.
pub(crate) async fn set_unit(with_: &[station::units::Has], fill: bool) -> Result<(), String> {
    use station::units;
    let (brand, model, nozzle) = with(|a| (a.s.choice.brand.clone(), a.s.choice.model.clone(), a.s.choice.nozzle.clone()));
    if let Some(t) = units::trouble(&model, with_) { return Err(t) }
    let other = units::preset(&model, with_);
    if !other.is_empty() && other != model { set_printer(brand, other.into(), nozzle, None, Along::Nozzle).await?; }
    for (kind, key, value) in units::settings(&model, with_) { call("config.set", json!({"type": kind, "key": key, "value": value})).await?; }
    with(|a| { let m = a.s.choice.model.clone(); a.s.choice.units.insert(m, units::write(with_)); });
    refresh().await?;
    if fill { while with(|a| a.s.materials().len()) < units::slots(with_).min(16) { let had = with(|a| a.s.materials().len()); call("filaments.add", json!({})).await?; refresh().await?; if with(|a| a.s.materials().len()) == had { break } } }
    Ok(())
}
/// Slices once the job that asks for it is done.
pub(crate) fn reslice() { with(|a| a.slice_after = true) }

/// Chooses the preset of a quality; strength, supports and what else was changed stay as `c` has them.
async fn quality(id: &str, c: &Choice, along: Along) -> Result<(), String> {
    let Some(q) = with(|a| a.s.qualities().into_iter().find(|q| q.id == id).or_else(|| a.s.qualities().into_iter().next())) else { return Ok(()) };
    crate::strengths::step("take").await?;
    call("presets.discard", json!({"type": "print"})).await?;
    call("presets.select", json!({"type": "print", "name": q.preset, "force": true})).await?;
    crate::strengths::step("put").await?;
    refresh().await?;
    if c.supports { put("print", "support_type", "tree(auto)").await?; put("print", "enable_support", "1").await?; }
    put_on(c.carry(along)).await?;
    refresh().await
}
async fn set_quality(id: &str) -> Result<(), String> {
    let c = with(|a| a.s.choice.clone());
    quality(id, &c, Along::Quality).await
}

/// One value for a setting; where the engine keeps one for each nozzle or kind of nozzle, all get it.
pub(crate) async fn put(kind: &str, key: &str, value: &str) -> Result<(), String> {
    if kind == "print" && with(|a| a.s.scope.is_some()) { return own_put(key, json!(value), -1).await }
    let many = with(|a| a.s.conf[kind]["values"][key].as_array().map(Vec::len));
    let v = many.map_or(json!(value), |n| json!(vec![value; n.max(1)]));
    call("config.set", json!({"type": kind, "key": key, "value": v})).await.map(|_| ())
}
/// The same for the part whose settings are shown.
async fn own_put(key: &str, value: Value, index: i64) -> Result<(), String> {
    let Some((obj, vol)) = with(|a| a.s.scope) else { return Ok(()) };
    let many = with(|a| a.s.conf["part"]["values"][key].as_array().map(Vec::len));
    let value = match (many, index, &value) { (Some(n), -1, Value::String(_)) => json!(vec![value; n.max(1)]), _ => value };
    let mut q = json!({"obj": obj, "vol": vol, "key": key, "value": value});
    if index >= 0 { q["index"] = json!(index); }
    call("objconfig.set", q).await.map(|_| ())
}
async fn own_reset(key: &str) -> Result<(), String> {
    let Some((obj, vol)) = with(|a| a.s.scope) else { return Ok(()) };
    call("objconfig.reset", json!({"obj": obj, "vol": vol, "key": key, "all": key.is_empty()})).await.map(|_| ())
}
/// Settings as they were. Some change others when they are set, so what is not as it should be after the first round gets a second one.
async fn put_on(list: Vec<(String, String, Value)>) -> Result<(), String> {
    if list.is_empty() { return Ok(()) }
    with(|a| a.quiet = true);
    let r = async {
        for _ in 0..2 {
            let mut left = false;
            for kind in ["printer", "filament", "print"] {
                if !list.iter().any(|x| x.0 == kind) { continue }
                let now = call("config.get", json!({"type": kind})).await?;
                for (_, key, v) in list.iter().filter(|x| x.0 == kind && now["values"][&x.1] != x.2 && !now["values"][&x.1].is_null()) {
                    left = true;
                    // a value of an older version that is none any more is passed over
                    if let Err(e) = call("config.set", json!({"type": kind, "key": key, "value": v})).await { if e == "stopped" { return Err(e) } web_sys::console::log_1(&format!("{key}: {e}").into()); }
                }
            }
            if !left { break }
        }
        Ok(())
    }.await;
    with(|a| a.quiet = false);
    r?;
    refresh().await
}
async fn set_supports(yes: bool) -> Result<(), String> {
    // what the parts have for themselves would win
    let drop = with(|a| crate::own::drop(&a.s.strengths.values, ["enable_support", "support_type"].into_iter())); if !drop.is_empty() { call("strength.set", json!({"parts_drop": drop})).await?; }
    if yes { put("print", "support_type", "tree(auto)").await?; }
    put("print", "enable_support", if yes { "1" } else { "0" }).await?;
    refresh().await
}
/// shows the settings of the material in this slot
async fn edit(slot: usize) -> Result<(), String> {
    let Some(name) = with(|a| a.s.slots().get(slot).and_then(|f| f["name"].as_str().map(str::to_string))) else { return Ok(()) };
    crate::strengths::select(json!({"type": "filament", "slot": slot, "name": name})).await?;
    with(|a| a.s.choice.edit = slot);
    refresh().await
}

/// Asks the engine how things are now.
pub(crate) async fn refresh() -> Result<(), String> {
    let mut presets = call("presets.state", json!({})).await?;
    // a mixed color is called that wherever a material is chosen
    let mut mixed = Value::Null;
    if presets["filaments"].as_array().is_some_and(|l| l.iter().any(|f| f["mixed"] == true)) {
        for f in presets["filaments"].as_array_mut().into_iter().flatten().filter(|f| f["mixed"] == true) { f["type"] = json!("mixed"); }
        mixed = call("filaments.state", json!({})).await?["mixed"].clone();
    }
    let prints = call("look.presets", json!({})).await?;
    let values = call("look.values", crate::state::asked()).await?;
    let strengths = crate::strengths::read().await?;
    let (mut conf, mut before) = (json!({}), json!({}));
    for kind in KINDS {
        conf[kind] = call("config.get", json!({"type": kind})).await?;
        // the engine tells the values of the maker's preset; for a preset of the person's own that is not what "back" goes to
        if conf[kind]["dirty"].as_array().is_some_and(|l| !l.is_empty()) && conf[kind]["is_user"] != true { before[kind] = call("look.before", json!({"type": kind, "keys": conf[kind]["dirty"]})).await?; }
    }
    let project = call("project.state", json!({})).await?;
    let sums = crate::purging::sums(presets["filaments"].as_array().map_or(0, Vec::len)).await?;
    let check = if project["objects"].as_array().is_some_and(|o| !o.is_empty()) { call("look.check", json!({"plate": project["current_plate"]})).await? } else { Value::Null };
    // the part whose settings are shown may be gone
    let scope = with(|a| a.s.scope).filter(|(o, v)| { let p = &project["objects"][*o]; p.is_object() && (*v < 0 || p["volumes"][*v as usize].is_object()) });
    if let Some((obj, vol)) = scope {
        let mut p = call("objconfig.get", json!({"obj": obj, "vol": vol})).await?;
        p["dirty"] = p["sys_diff"].clone();
        conf["part"] = p;
    }
    with(|a| {
        let s = &mut a.s;
        s.scope = scope;
        s.mixed = mixed;
        s.purging.sums = sums;
        // time and grams of the strengths are those of this plate with these settings: only another strength leaves them
        if s.values["#"]["v"] != values["#"]["v"] && !a.strength_only { s.strengths.known.clear(); }
        a.strength_only = false; s.strengths.values = strengths;
        s.presets = presets; s.prints = prints; s.values = values; s.project = project; if s.slicing.is_none() { s.show_result(); } s.check = check; s.conf = conf; s.before = before;
        if !s.parts().is_empty() { s.notices.retain(|n| n.title != crate::keys::EMPTIED); }
        s.choice.slots = s.materials().iter().map(|(_, f)| Slot { preset: f["name"].as_str().unwrap_or("").into(), color: f["color"].as_str().unwrap_or("#888888").into() }).collect();
        s.choice.bed = s.presets["printer"]["bed_type"]["value"].as_i64().unwrap_or(0);
        s.choice.edit = s.choice.edit.min(s.materials().len().saturating_sub(1));
        // while the choices are being put on again the engine does not have them all yet
        if s.phase != Phase::Ready { return }
        let named = s.quality();
        s.choice.preset = if named.is_none() { s.prints["selected"].as_str().unwrap_or("").into() } else { String::new() };
        if let Some(q) = named { s.choice.quality = q; }
        s.choice.strength = match s.strengths.values["choice"].as_str() { Some(t) if !t.is_empty() => t.into(), _ => s.strength().unwrap_or_else(|| "own".into()) };
        s.choice.of_strength = s.of_strength();
        s.choice.supports = s.supports();
        s.choice.own_printer = if s.conf["printer"]["is_user"] == true { s.conf["printer"]["preset"].as_str().unwrap_or("").into() } else { String::new() };
        s.choice.changed = s.changed();
        let l = |v: &Value| v.as_array().map(|l| l.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
        (s.choice.factors, s.choice.amounts) = (l(&s.purging.sums["factors"]), l(&s.purging.sums["amounts"]));
    });
    if with(|a| a.s.phase == Phase::Ready) { remember(); crate::easy_box::checked().await?; }
    if with(|a| !a.s.tool.is_empty()) { tool_info().await?; }
    guide_look();
    render();
    maker_plate();
    crate::changes::look_up();
    // a moment after the last change
    if with(|a| a.s.phone) { let n = with(|a| { a.changes += 1; a.changes }); spawn_local(async move { sleep(4000).await; if with(|a| a.changes == n) { put_away(false) } }); }
    Ok(())
}

/// Nothing is on the plate any more: what the page knew about it goes too.
pub(crate) fn clear_plate() {
    with(|a| { a.files.clear(); a.s.results.clear(); a.s.result = Value::Null; a.s.changes = Default::default(); });
}
/// Sets printer, materials and settings as they were then.
pub(crate) async fn restore(c: Choice) -> Result<(), String> {
    set_printer(c.brand.clone(), c.model.clone(), c.nozzle.clone(), Some(c), Along::All).await
}
/// Things came from the page's old address, in another window: what this one still knows is older, and would write over them.
fn came() -> bool {
    with(|a| a.came)
}
/// The design tool is done and its picture is there; and an order for it (speed.rs).
pub(crate) fn design_still() -> bool { designing::still() }
pub(crate) fn design_order(v: Value) { designing::order(v) }
pub(crate) fn remember() {
    if came() { return }
    // the settings of a test print are not the person's: what was there before it is what the next visit begins with
    let c = with(|a| match &a.s.calib.before { Some(b) => serde_json::to_string(&a.s.choice.with_settings_of(b)), None => serde_json::to_string(&a.s.choice) }.unwrap_or_default());
    if let Ok(Some(st)) = window().local_storage() { let _ = st.set_item(KEEP, &c); }
}

// ---- what is done ----------------------------------------------------------------------------------------------------------------

/// Runs one thing at a time, with a word about it, and says so when it did not work. What comes meanwhile waits for its turn.
pub(crate) fn job(what: &str, f: impl Future<Output = Result<(), String>> + 'static) {
    if with(|a| a.s.slicing.is_some()) { return }
    with(|a| a.later.push_back((what.into(), Box::pin(f))));
    if with(|a| a.s.busy.is_none()) { next_job() }
}
fn next_job() {
    let Some((what, f)) = with(|a| a.later.pop_front()) else {
        if with(|a| std::mem::take(&mut a.slice_after)) { slice() }
        // models that came in meanwhile
        else if with(|a| a.s.dialog.is_none() && a.s.quick.is_none() && a.s.phase == Phase::Ready && !a.arrived.is_empty()) { next_arrival() }
        return
    };
    with(|a| a.s.busy = Some(what));
    render();
    spawn_local(async move {
        let r = f.await;
        with(|a| { a.s.busy = None; a.s.work = None; a.done += 1; a.anew = true; a.anew_tool = true; });
        if let Err(e) = r { went_wrong("That did not work", &e); }
        look(json!({"do": "redraw"}));
        render();
        if with(|a| a.s.busy.is_none()) { next_job() }
    });
}

// ---- models from elsewhere ----------------------------------------------------------------------------------------------------------------

/// Models came in from outside: a download, a double-clicked file, a link. `site`: where they are from, "" when nobody knows.
fn arrive(files: Vec<File>, site: String) {
    if files.is_empty() { return }
    // the engine may still be starting or slicing, or the first printer not be chosen: they wait
    if with(|a| a.s.phase != Phase::Ready || a.s.slicing.is_some() || a.s.dialog.is_some() && !matches!(a.s.dialog, Some(Dialog::Arrived(_)))) { return with(|a| a.arrived.push((files, site))) }
    let good = can_open(files);
    if good.is_empty() { with(|a| a.done += 1); return render() }
    let what = with(|a| a.s.choice.arrive.clone());
    if good.iter().any(is_zip) { return unpack(good, site, what) }
    if !what.is_empty() { return take_in(good, site, &what) }
    job("", async move {
        let names = good.iter().map(File::name).collect();
        let about = if good.len() == 1 { about(&good[0]).await } else { Default::default() };
        with(|a| a.arrived.insert(0, (good, site.clone())));
        dialog(Some(Dialog::Arrived(Arrival { names, site, about })));
        Ok(())
    });
}
/// Who made it, where the file says so.
async fn about(f: &File) -> crate::project::About {
    if !f.name().to_lowercase().ends_with(".3mf") || f.size() > models::RECENT_FILE { return Default::default() }
    match JsFuture::from(f.array_buffer()).await { Ok(b) => crate::project::about(&Uint8Array::new(&b).to_vec()), Err(_) => Default::default() }
}

/// One of the browser's own functions that answers later: `nav(&caches, "open", …)`.
pub(crate) async fn later(o: &JsValue, k: &str, args: &Array) -> Option<JsValue> {
    let p: Promise = get(o, k).dyn_into::<Function>().ok()?.apply(o, args).ok()?.dyn_into().ok()?;
    JsFuture::from(p).await.ok()
}
pub(crate) async fn box_of(name: &str) -> Option<JsValue> {
    later(&get(&window(), "caches"), "open", &Array::of1(&name.into())).await
}
fn at_recent(id: u64) -> Array {
    Array::of1(&format!("./recent/{id}").into())
}
/// Remembers a model that was opened, with its file. A browser that keeps nothing has no such list.
async fn remember_model(f: &File) {
    if f.size() > models::RECENT_FILE { return }
    let id = js_sys::Date::now() as u64 * 100 + with(|a| { a.next += 1; a.next as u64 % 100 });
    let Some(b) = box_of(RECENT_BOX).await else { return };
    let Ok(r) = web_sys::Response::new_with_opt_blob(Some(f)) else { return };
    let to = at_recent(id);
    to.push(&r);
    // no room: then it is not kept
    if later(&b, "put", &to).await.is_none() { return }
    let new = models::Recent { id, name: f.name(), site: with(|a| a.from.clone()), when: js_sys::Date::now(), size: f.size(), about: about(f).await };
    let gone = with(|a| models::remember(&mut a.s.recent, new));
    for g in gone { later(&b, "delete", &at_recent(g)).await; }
    keep_recent();
}
fn keep_recent() {
    if came() { return }
    let t = with(|a| serde_json::to_string(&a.s.recent).unwrap_or_default());
    if let Ok(Some(st)) = window().local_storage() { let _ = st.set_item(RECENT, &t); }
}
async fn open_recent(id: u64) {
    let Some(r) = with(|a| a.s.recent.iter().find(|r| r.id == id).cloned()) else { return };
    let file = async {
        let r: web_sys::Response = later(&box_of(RECENT_BOX).await?, "match", &at_recent(id)).await?.dyn_into().ok()?;
        JsFuture::from(r.array_buffer().ok()?).await.ok()
    }.await;
    match file.and_then(|b| File::new_with_u8_array_sequence(&Array::of1(&b), &r.name).ok()) {
        Some(f) => arrive(vec![f], r.site),
        None => { forget(id).await; with_note(Notice::new(Tone::Info, "This file is gone", format!("The browser has cleared {} from its storage. Download it once more.", r.name), &[])) }
    }
}
async fn forget(id: u64) {
    with(|a| a.s.recent.retain(|r| r.id != id));
    keep_recent();
    if let Some(b) = box_of(RECENT_BOX).await { later(&b, "delete", &at_recent(id)).await; }
}
/// The next of those that wait.
fn next_arrival() {
    if let Some((f, site)) = with(|a| if a.arrived.is_empty() { None } else { Some(a.arrived.remove(0)) }) { arrive(f, site) }
}
fn is_zip(f: &File) -> bool {
    f.name().to_lowercase().ends_with(".zip")
}
fn take_in(files: Vec<File>, site: String, what: &str) {
    with(|a| a.from = site);
    if what == "print" { quick(files) } else { open_files(files) }
}

/// Looks into the first ZIP file. One model in it is taken at once, of several the person chooses.
fn unpack(files: Vec<File>, site: String, what: String) {
    job("Looking into the ZIP file", async move {
        let mut plain: Vec<File> = vec![];
        let mut rest = files.into_iter();
        for f in rest.by_ref() {
            if !is_zip(&f) { plain.push(f); continue }
            let name = f.name();
            let buf = JsFuture::from(f.array_buffer()).await.map_err(|_| format!("{name} could not be read."))?;
            let path = "/in/models.zip".to_string();
            ask(vec![("type", "write".into()), ("path", path.as_str().into()), ("data", buf.clone())], Some(buf)).await?;
            let l = call("zip.list", json!({"path": path})).await.map_err(|_| format!("{name} is damaged, or it is no ZIP file."))?;
            let all: Vec<String> = l["entries"].as_array().into_iter().flatten().filter_map(|e| e["path"].as_str().map(str::to_string)).filter(|p| !p.starts_with("__MACOSX/")).collect();
            let list: Vec<(String, bool)> = all.iter().filter(|p| words::file_kind(p).is_some_and(|k| k != "zip")).map(|p| (p.clone(), true)).collect();
            if list.is_empty() { return Err(if all.is_empty() { format!("There is no model in {name}.") } else { format!("The models in {name} are of a kind that this page cannot open, like SVG.") }) }
            with(|a| a.zip = Some((path, site.clone(), what.clone())));
            // the other files wait for their turn
            let others: Vec<File> = plain.drain(..).chain(rest).collect();
            if !others.is_empty() { with(|a| a.arrived.push((others, site))); }
            if list.len() == 1 { return unzip(vec![list[0].0.clone()]).await }
            let n = all.len() - list.len();
            with(|a| a.s.busy = None);
            dialog(Some(Dialog::Zip(name, list, n)));
            return Ok(())
        }
        Ok(())
    });
}
/// Takes these models out of the ZIP file and goes on with them as with any other.
async fn unzip(wanted: Vec<String>) -> Result<(), String> {
    let Some((path, site, what)) = with(|a| a.zip.take()) else { return Ok(()) };
    let l = call("zip.list", json!({"path": path})).await?;
    let entries: Vec<Value> = l["entries"].as_array().into_iter().flatten().filter(|e| wanted.iter().any(|w| e["path"] == w.as_str())).cloned().collect();
    let out = call("zip.extract", json!({"path": path, "entries": entries, "paths_only": true})).await;
    let _ = ask(vec![("type", "remove".into()), ("path", path.as_str().into())], None).await;
    let mut files = vec![];
    for p in out?.as_array().into_iter().flatten().filter_map(Value::as_str) {
        let data = ask(vec![("type", "read".into()), ("path", p.into()), ("remove", true.into())], None).await?;
        files.push(File::new_with_u8_array_sequence(&Array::of1(&data), p.rsplit('/').next().unwrap_or("model.stl")).map_err(|e| error_text(&e))?);
    }
    if files.is_empty() { return Err("The file is damaged: nothing could be taken out of it.".into()) }
    // after this job: it opens a question, or the next job
    spawn_local(async move { sleep(0).await; if what == "open" { open_files(files) } else { arrive(files, site) } });
    Ok(())
}

/// "Get ready to print": on the plate, arranged, sliced; then it says what is left to do. What is on the plate already stays: then it gets a new one.
fn quick(files: Vec<File>) {
    let good = can_open(files);
    if good.is_empty() { with(|a| a.done += 1); return render() }
    let name = if good.len() == 1 { good[0].name() } else { format!("{} and {} more", good[0].name(), good.len() - 1) };
    dialog(Some(Dialog::Quick));
    with(|a| a.s.quick = Some(Quick { name, ..Default::default() }));
    job("", async move {
        let r = async {
            if with(|a| a.s.parts().iter().any(|p| a.s.here(p))) { call("plate.add", json!({})).await?; refresh().await?; }
            let had = with(|a| a.s.parts().len());
            let (made_for, whole) = bring(good, false).await?;
            doing(None);
            refresh().await?;
            // a project for this very printer keeps its own arrangement
            if !whole { call("arrange", json!({"plate": plate(), "distance": 6.0})).await?; refresh().await?; }
            Ok::<_, String>((had, made_for, whole))
        }.await;
        let (had, made_for, whole) = match r { Ok(x) => x, Err(e) => { with(|a| a.s.quick = None); dialog(None); return Err(e) } };
        look(json!({"do": "zoom_to", "name": "plate"}));
        let stop = with(|a| {
            // what the page says beside it is said in the box
            a.s.notices.retain(|n| n.title != "Made for another printer");
            let new: Vec<Value> = a.s.parts().into_iter().skip(if whole { 0 } else { had }).collect();
            let plates = if whole { a.s.plates() } else { 0 };
            let mut q = a.s.quick.take()?;
            (q.made_for, q.plates) = (made_for, plates);
            q.notes = models::say(&models::facts(&a.s, &q, &new, "", ""));
            let stop = q.notes.iter().any(|n| n["tone"] == "stop");
            q.step = if stop { Step::Stopped } else { Step::Slicing };
            a.s.quick = Some(q);
            Some(stop)
        });
        if stop == Some(true) { show_tab(Tab::Prepare); }
        if stop == Some(false) { with(|a| { a.all = false; a.slice_after = true; }); }
        Ok(())
    });
}
/// The slice it waited for is done.
fn quick_done() {
    with(|a| {
        let Some(mut q) = a.s.quick.take() else { return };
        let st = a.s.result["state"].as_str().unwrap_or("").to_string();
        if st == "canceled" || st.is_empty() { return }
        let error = words::for_here(a.s.result["text"].as_str().unwrap_or(""));
        q.notes = models::say(&models::facts(&a.s, &q, &[], &st, &error));
        q.step = if st == "done" { Step::Ready } else { Step::Stopped };
        a.s.quick = Some(q);
    });
    if with(|a| a.s.quick.is_none() && a.s.dialog == Some(Dialog::Quick)) { return dialog(None) }
    render();
    if let Some(b) = doc().query_selector("#dialog .for .main").ok().flatten() { let _ = b.unchecked_into::<HtmlElement>().focus(); }
}

/// A link from a site: a file that the site gives to everybody is fetched, a page is opened beside this one.
fn take_link(link: &str) {
    match models::way(link) {
        Way::Say(t) => with_note(Notice::new(Tone::Info, "Not a link to a model", t, &[])),
        Way::Open(url) => {
            beside(&url);
            with(|a| a.s.link.clear());
            with_note(Notice::new(Tone::Info, "The page is open beside this one", "Download the model there, then bring it here.", &[]));
        }
        Way::Fetch(url, name) => job(&format!("Fetching {name}"), async move {
            let site = models::site_of(&url);
            match fetch(&url, &name).await {
                Some(f) => { with(|a| a.s.link.clear()); spawn_local(async move { sleep(0).await; arrive(vec![f], site.into()) }); }
                None => with_note(Notice::new(Tone::Info, &format!("{site} gives this file only to its own visitors"), "Open the link there and download the file, then bring it here.", &[(&format!("beside:{url}"), "Open the link")])),
            }
            Ok(())
        }),
    }
}
/// Only what the server gives to any page (CORS), without cookies and without telling where the request comes from.
async fn fetch(url: &str, name: &str) -> Option<File> {
    let o = js(&json!({"mode": "cors", "credentials": "omit", "referrerPolicy": "no-referrer"}));
    let r: web_sys::Response = JsFuture::from(window().fetch_with_str_and_init(url, o.unchecked_ref())).await.ok()?.unchecked_into();
    // it may have been sent on to somewhere else
    if !r.ok() || models::site_of(&r.url()).is_empty() { return None }
    // a page instead of a file: the site wants its visitors to sign in
    if r.headers().get("content-type").ok().flatten().is_some_and(|t| t.starts_with("text/html")) { return None }
    let b = JsFuture::from(r.array_buffer().ok()?).await.ok()?;
    File::new_with_u8_array_sequence(&Array::of1(&b), name).ok()
}

/// Opens an address of a site beside this window where the screen has room for it, else as a new tab. The site does not learn where it was opened from.
fn beside(url: &str) {
    let features = room().map_or("noopener,noreferrer".to_string(), |(x, w, h)| format!("noopener,noreferrer,popup,left={x},top=0,width={w},height={h}"));
    let _ = window().open_with_url_and_target_and_features(url, "_blank", &features);
}
/// The free part of the screen beside this window: left edge, width and height.
fn room() -> Option<(i32, i32, i32)> {
    let w = window();
    let n = |o: &JsValue, k: &str| get(o, k).as_f64().unwrap_or(0.) as i32;
    let screen = get(&w, "screen");
    let (from, wide, high) = (n(&screen, "availLeft"), n(&screen, "availWidth"), n(&screen, "availHeight"));
    let (x, width) = (n(&w, "screenX"), n(&w, "outerWidth"));
    let (left, right) = (x - from, from + wide - x - width);
    if right >= 520 { Some((x + width, right, high)) } else if left >= 520 { Some((from, left, high)) } else { None }
}

// ---- printing over the network ----------------------------------------------------------------------------------------------------------------

fn agent() -> String {
    get(&get(&window(), "navigator"), "userAgent").as_string().unwrap_or_default()
}
/// "Print" was pressed: with a station or printer that is known already this connects, else it is explained first.
pub(crate) fn net_start() {
    with(|a| { let n = &mut a.s.net; (n.asking, n.stopping, n.forgetting, n.moving, n.anyway) = (false, false, false, false, false); n.skip = None; if !n.running() { n.job = None; } });
    dialog(Some(Dialog::Net));
    if with(|a| a.s.net.known.is_some() && a.s.net.link == Link::Off && !a.s.net.running()) { net_open() }
    else if with(|a| a.s.net.link == Link::Open) { net_file() }
}
fn net_said(round: u32) -> bool {
    net(|n| n.round == round)
}
fn net_round() -> u32 {
    net(|n| { n.round += 1; n.round })
}
/// Something with the connection did not work.
async fn net_failed(round: u32, t: Trouble) {
    let denied = t.kind == "permission" || permission().await == Permission::Denied;
    if !net_said(round) { return }
    net_drop();
    with(|a| { let n = &mut a.s.net; n.link = Link::Off; n.denied = denied; n.trouble = Some(t); });
    render();
}
/// The first connection: with the code of a station, or straight to a printer.
fn net_pair() {
    let (way, address, code, key, browser) = with(|a| (a.s.net.way, a.s.net.address.trim().to_string(), a.s.net.code.chars().filter(char::is_ascii_digit).collect::<String>(), a.s.net.key.trim().to_string(), a.s.browser));
    let missing = if way == To::Cable { None } else if address.is_empty() { Some(("The address is missing.", "The station and the printer show it, for example 192.168.1.20")) } else if way == To::Station && code.len() != 6 { Some(("The code has 6 digits.", "The station shows it after a tap on Connect the web page.")) } else { None };
    if let Some((t, h)) = missing { with(|a| a.s.net.trouble = Some(Trouble::new("argument", t, h))); return render() }
    let round = net_round();
    with(|a| { let n = &mut a.s.net; (n.link, n.trouble, n.denied) = (Link::Pairing, None, false); });
    render();
    if way == To::Cable {
        spawn_local(async move {
            let r = crate::cable::open().await;
            if !net_said(round) { return }
            match r {
                Ok(()) => { with(|a| { let n = &mut a.s.net; n.link = Link::Open; n.printer = "cable".into(); }); crate::spoolman_box::opened(false); render(); net_file(); }
                Err(t) => net_failed(round, t).await,
            }
        });
        return;
    }
    spawn_local(async move {
        let known = if way == To::Station { Station::pair(&address, &code, &network::label(browser, &agent())).await.map_err(|t| network::older(t, with(|a| a.s.net.place))).map(Known::Station) }
            else { Direct::find(&address, &key).await.map_err(|t| network::silent(t, &window().location().origin().unwrap_or_default())).map(|(d, p)| Known::Direct(d.0, if p.name.is_empty() { address.clone() } else { p.name })) };
        if !net_said(round) { return }
        match known {
            Ok(k) => { net_know(Some(k)); with(|a| { a.s.net.code.clear(); a.s.net.key.clear(); }); net_open() }
            Err(t) => net_failed(round, t).await,
        }
    });
}
/// Remembers what this browser may use, or forgets it.
fn net_know(k: Option<Known>) {
    if let Ok(Some(st)) = window().local_storage() { let _ = match &k { Some(k) => st.set_item(NETWORK, &serde_json::to_string(k).unwrap_or_default()), None => st.remove_item(NETWORK) }; }
    with(|a| {
        let n = &mut a.s.net;
        (n.known, n.way) = match &k { Some(Known::Station(p)) => (Some(p.station.clone()), To::Station), Some(Known::Direct(_, name)) => (Some(name.clone()), To::Direct), None => (None, n.way) };
        if let Some(Known::Station(p)) = &k { n.address = p.address.clone(); }
    });
    net(|n| n.known = k);
}
/// The cable was pulled. What became of the print is said in the printer's own words.
pub(crate) fn cable_gone() {
    net_round();
    with(|a| {
        let n = &mut a.s.net;
        if n.way != To::Cable { return }
        let words = n.printers.first().and_then(|p| p.trouble.first().cloned()).unwrap_or_else(|| "The printer is not connected any more.".into());
        (n.link, n.trouble, n.heats, n.made, n.asking, n.job) = (Link::Off, Some(Trouble::new("lost", words, "")), None, None, false, None);
        n.printers.clear();
    });
    render();
}
/// Lets go of the connection. A print that runs goes on.
fn net_drop() {
    let old = net(|n| { n.file = None; (n.station.take(), n.direct.take()) });
    drop(old);
    crate::spoolman_box::closed();
    with(|a| { let n = &mut a.s.net; n.link = Link::Off; let gone = std::mem::take(&mut n.printers); if gone.iter().any(|p| p.online) { n.last = gone; } n.made = None; n.asking = false; n.skip = None; n.bed = None; n.camera = None; n.queue = None; n.starting = None; n.removing = None; });
}
pub(crate) fn net_open() {
    let Some(known) = net(|n| n.known.clone()) else { return };
    let round = net_round();
    with(|a| { let n = &mut a.s.net; (n.link, n.trouble, n.denied, n.moving) = (Link::Opening, None, false, false); });
    render();
    spawn_local(async move {
        let r = match known {
            Known::Station(pass) => Station::open(&pass, move |h| if net_said(round) { net_heard(h) }).await.map(|(s, w)| {
                net(|n| if n.round == round { n.station = Some(s); });
                if w.prints { spawn_local(async { if let (Some(s), _) = doors() { if let Ok(l) = s.prints().await { l.into_iter().for_each(crate::diary::told) } } }); }
                (w.printers, w.largest, w.queue, w.jobs.into_iter().filter(|j| !j.stage.is_end()).next_back(), w.spools, w.version)
            }),
            Known::Direct(door, _) => {
                let d = Direct(door);
                match d.look().await {
                    Ok(mut p) => {
                        crate::diary::looked(&p);
                        let reports = d.reports().await;
                        p.reports = reports.map(|(number, _)| SpoolNumber { number });
                        net(|n| if n.round == round { n.direct = Some(d); });
                        Ok((vec![p], 0, false, None, reports.is_some(), String::new()))
                    }
                    Err(t) => Err(t),
                }
            }
        };
        if !net_said(round) { return }
        match r {
            Ok((printers, largest, queue, job, spools, version)) => {
                with(|a| {
                    let (last, model) = (a.s.choice.printer.clone(), a.s.choice.model.clone());
                    let n = &mut a.s.net;
                    (n.link, n.printers, n.largest, n.job, n.version) = (Link::Open, printers, largest, job, version);
                    n.choose(&last, &model);
                });
                render();
                net_file();
                if with(|a| a.s.net.way == To::Direct) { net_look(round) }
                if queue { crate::queueing::look(None); }
                crate::spoolman_box::opened(spools);
            }
            Err(t) => net_failed(round, t).await,
        }
    });
}
/// A printer without a station tells nothing by itself: it is asked while somebody looks.
fn net_look(round: u32) {
    spawn_local(async move {
        loop {
            sleep(3000).await;
            if !net_said(round) || with(|a| a.s.dialog != Some(Dialog::Net)) { return }
            let Some(d) = net(|n| n.direct.clone()) else { return };
            let r = d.look().await;
            if !net_said(round) { return }
            if let Ok(p) = &r { crate::diary::looked(p) }
            with(|a| match r { Ok(p) => { let reports = a.s.net.printers.first().and_then(|p| p.reports); a.s.net.printers = vec![Printer { reports, ..p }] } Err(_) => for p in &mut a.s.net.printers { p.online = false; } });
            render();
        }
    });
}
/// What the station says by itself.
fn net_heard(h: Heard) {
    match h {
        Heard::News(News::Printers(l)) => { with(|a| { let model = a.s.choice.model.clone(); let n = &mut a.s.net; n.printers = l; if let Some(d) = &mut n.desk { d.follow(&n.printers) } n.choose("", &model); n.suggest(); n.feed(); }); net_file() }
        Heard::News(News::Job(j)) => net_job(j),
        Heard::News(News::Taken { bytes, .. }) => with(|a| a.s.net.taken = bytes as f64),
        Heard::News(News::Plate(p)) => crate::skipping::plate(p),
        Heard::News(News::Skipped { printer, trouble }) => crate::skipping::word(&printer, trouble),
        Heard::News(News::Queue(q)) => crate::queueing::look(Some(q)),
        Heard::News(News::Mesh { printer, mesh, area, trouble }) => crate::mesh_box::heard(&printer, &mesh, area, trouble),
        Heard::News(News::Camera { printer, sdp, trouble }) => return crate::camera_box::heard(&printer, &sdp, trouble),
        Heard::News(News::Records { printer, records, trouble }) => return crate::desk_box::lies(&printer, records, trouble),
        Heard::News(News::Hand { printer, action, trouble }) => return crate::desk_box::heard(&printer, &action, trouble),
        Heard::News(News::Filled { printer, slot, is }) => return crate::fill_box::heard(&printer, &slot, is),
        Heard::News(News::Print(p)) => return crate::diary::told(p),
        Heard::News(News::Spools(w)) => return crate::spoolman_box::heard(w),
        Heard::News(News::Bye) => {}
        Heard::Gone => {
            // a print that is with the printer goes on without this page
            net_drop();
            with(|a| { let n = &mut a.s.net; n.trouble = Some(Trouble::new("gone", "The connection to the station has ended.", "A print that has begun goes on. Connect again to see it.")); if n.running() { n.job = None; } });
        }
    }
    render();
}
fn net_job(j: Print) {
    let started = matches!(j.stage, Stage::Started | Stage::Stored);
    with(|a| { let n = &mut a.s.net; if n.job.as_ref().is_none_or(|o| o.job == j.job || o.stage.is_end() || o.job == 0) { n.job = Some(j); } });
    if started { with(|a| a.s.saves += 1); guide_look(); }
}
/// Makes the print file for the chosen printer, once: what it needs is read out of it, so that the slots can be chosen.
fn net_file() {
    let want = with(|a| {
        let n = &a.s.net;
        let p = n.chosen()?;
        if n.link != Link::Open || !a.s.sliced() || p.mine && !p.is_free() || a.s.dialog != Some(Dialog::Net) { return None }
        let (project, mark) = (p.takes == Takes::Project, a.s.result["nr"].as_u64().unwrap_or(0));
        if n.made.as_ref().is_some_and(|m| m.project == project && m.mark == mark && m.plate == a.s.plate()) { return None }
        Some((project, mark, a.s.plate()))
    });
    let Some((project, mark, plate)) = want else { return };
    if with(|a| a.s.busy.is_some()) { return }
    let round = net(|n| n.round);
    job("", async move {
        let r = file_of(false, project, true).await;
        if !net_said(round) { return Ok(()) }
        // sliced again meanwhile: this file is of no use any more
        if with(|a| a.s.result["nr"] != mark || a.s.plate() != plate) { spawn_local(async { sleep(50).await; net_file() }); return Ok(()) }
        let (name, data) = match r { Ok(x) => x, Err(e) => { with(|a| a.s.net.trouble = Some(Trouble::new("file", "The print file could not be made.", words::for_here(&e)))); return Ok(()) } };
        let bytes = Uint8Array::new(&data);
        let text = if project { crate::project::slice_info(&bytes.to_vec()) } else { String::from_utf8_lossy(&bytes.slice(0, 65536).to_vec()).into_owned() };
        let used = network::filaments_in(&text);
        let blob = web_sys::Blob::new_with_u8_array_sequence(&Array::of1(&data)).map_err(|e| error_text(&e))?;
        with(|a| {
            let filaments: Vec<Filament> = a.s.materials().iter().map(|(_, f)| Filament { material: f["type"].as_str().unwrap_or("").into(), color: f["color"].as_str().unwrap_or("").into(), slot: None }).collect();
            let used = (0..filaments.len()).map(|i| used.contains(&i)).collect();
            let grams = crate::feeding::grams(&a.s);
            if let Some(u) = a.s.net.made.as_ref().and_then(|m| m.shot.as_ref()) { let _ = web_sys::Url::revoke_object_url(u); }
            a.s.net.takes(Made { name, bytes: f64::from(bytes.length()), project, mark, plate, filaments, used, grams, shot: None });
        });
        net(|n| n.file = Some(blob));
        render();
        // a picture of what is printed, when it is drawn; the print does not wait for it
        let path = "/out/plate.png";
        if call("print.facts", json!({"plate": plate, "picture": path})).await.is_ok_and(|f| f["picture"] == true)
            && let Ok(d) = ask(vec![("type", "read".into()), ("path", path.into()), ("remove", true.into())], None).await
            && let Some(url) = web_sys::Blob::new_with_u8_array_sequence(&Array::of1(&d)).ok().and_then(|b| web_sys::Url::create_object_url_with_blob(&b).ok()) {
            with(|a| if let Some(m) = a.s.net.made.as_mut().filter(|m| m.plate == plate && m.mark == mark) { m.shot = Some(url) });
        }
        Ok(())
    });
}
/// Off it goes. `start`: the person has said that the plate is empty. `later`: into the queue of the station.
fn net_send(start: bool, later: bool) {
    // two quick taps are one order: the first one has put it on its way. And "Yes" only counts while it is asked.
    if with(|a| a.s.net.job.is_some() || start && !a.s.net.asking) { return }
    let made = with(|a| {
        let s = &a.s;
        let (p, m) = (s.net.chosen()?, s.net.made.as_ref()?);
        if !s.sliced() || m.plate != s.plate() || s.result["nr"] != m.mark || !p.online && !later || start && !(p.is_free() && s.net.complete()) { return None }
        let has = |w: &str| p.can.iter().any(|c| c == w);
        let filaments = m.filaments.iter().zip(&s.net.slots).map(|(f, slot)| Filament { slot: slot.clone(), ..f.clone() }).collect();
        Some((s.net.way, Order { printer: p.id.clone(), name: m.name.clone(), size: m.bytes as u64, start, level_bed: has("level_bed").then_some(!s.net.unlevel), timelapse: s.net.timelapse.filter(|_| has("timelapse")), plate: m.project.then_some(m.plate as u32 + 1), filaments, other_model: s.net.other, later, spool: crate::spoolman_box::chosen(s, p, s.presets["printer"]["model"].as_str().unwrap_or(""), &m.used) }))
    });
    let Some(((way, order), file)) = made.zip(net(|n| n.file.clone())) else {
        with(|a| { a.s.net.asking = false; a.s.net.made = None; a.s.net.trouble = Some(Trouble::new("file", "The plate has changed.", "Look at the slots again, then print.")); });
        render();
        return net_file()
    };
    let (round, sent) = (net(|n| n.round), crate::prints_box::sent());
    with(|a| {
        a.s.choice.printer = order.printer.clone();
        let n = &mut a.s.net;
        (n.asking, n.taken, n.trouble) = (false, 0., None);
        n.job = Some(Print { job: 0, printer: order.printer.clone(), name: order.name.clone(), stage: Stage::Taking, percent: None, trouble: None });
    });
    remember();
    render();
    // how far the file is
    if way == To::Station { spawn_local(async move { while net_said(round) && with(|a| a.s.net.job.as_ref().is_some_and(|j| j.stage == Stage::Taking)) { sleep(250).await; render(); } }); }
    spawn_local(async move {
        let r = if way == To::Station {
            let Some(s) = net(|n| n.station.clone()) else { return };
            crate::diary::sending(order.start.then(|| order.name.clone()), sent);
            s.print(order, &file).await
        } else if way == To::Cable {
            let r = crate::cable::send(&order.name, &file).await.map(|()| Print { job: 0, printer: order.printer.clone(), name: order.name.clone(), stage: Stage::Started, percent: None, trouble: None });
            if r.is_ok() { crate::diary::given(order.name.clone(), "", sent); }
            r
        } else {
            let Some(d) = net(|n| n.direct.clone()) else { return };
            // before the print starts, or its first meters would go to the spool before
            let chosen = match order.spool { Some(s) if order.start => d.choose_spool(s.number).await.map(|()| s.number), _ => Ok(None) };
            let r = match chosen { Err(t) => Err(t), Ok(_) => d.print(&order, &file, |share| { with(|a| if let Some(j) = &mut a.s.net.job { j.percent = Some(share * 100.); }); render() }).await };
            if order.start && matches!(&r, Ok(j) if j.stage == Stage::Started) {
                let number = d.reports().await.and_then(|(number, _)| number);
                if net_said(round) { with(|a| if let Some(p) = a.s.net.printers.first_mut() { if p.reports.is_some() { p.reports = Some(SpoolNumber { number }); } }); }
                crate::diary::given(order.name.clone(), if number.is_some() { "moonraker" } else { "" }, sent);
            }
            r
        };
        if !net_said(round) { return }
        match r {
            // the station may have said more about it already, and that may be read and closed
            Ok(j) => if with(|a| a.s.net.job.as_ref().is_some_and(|o| o.stage == Stage::Taking)) { net_job(j) },
            Err(t) => with(|a| if let Some(j) = &mut a.s.net.job { if !j.stage.is_end() { (j.stage, j.trouble) = (Stage::Failed, Some(t)); } }),
        }
        render();
    });
}
/// Pause, go on, stop: only for the print of this browser.
fn net_order(what: &'static str) {
    let Some(p) = with(|a| a.s.net.chosen().map(|p| p.id.clone())) else { return };
    if with(|a| a.s.net.way == To::Cable) { with(|a| a.s.net.stopping = false); crate::cable::order(what); return render() }
    with(|a| { a.s.net.stopping = false; a.s.net.trouble = None; });
    render();
    spawn_local(async move {
        let r = match net(|n| (n.station.clone(), n.direct.clone())) {
            (Some(s), _) => match what { "pause" => s.pause(&p).await, "resume" => s.resume(&p).await, _ => s.stop(&p).await },
            (_, Some(d)) => match what { "pause" => d.pause().await, "resume" => d.resume().await, _ => d.stop().await },
            _ => return,
        };
        if let Err(t) = r { with(|a| a.s.net.trouble = Some(t)); render(); }
    });
}
/// The open connection: to a station, or to a printer itself.
pub(crate) fn doors() -> (Option<Station>, Option<Direct>) {
    net(|n| (n.station.clone(), n.direct.clone()))
}
fn net_act(what: &str) {
    match what {
        "start" => net_start(),
        "pair" => net_pair(),
        "open" | "retry" => if with(|a| a.s.net.known.is_some()) { net_open() } else { with(|a| a.s.net.denied = false); if with(|a| a.s.net.address.is_empty()) { render() } else { net_pair() } },
        "anyway" => { with(|a| a.s.net.anyway = true); render() }
        "cancel" => { net_round(); net_drop(); render() }
        "new" if with(|a| a.s.net.way == To::Cable) => { net_round(); net_drop(); with(|a| { a.s.net.heats = None; a.s.net.hand = None; a.s.net.trouble = None; }); spawn_local(crate::cable::close()); render() }
        "new" => { net_round(); net_drop(); net_know(None); with(|a| a.s.net.trouble = None); render() }
        "move" => { with(|a| { a.s.net.moving = true; a.s.net.trouble = None; }); render() }
        "stay" => { with(|a| a.s.net.moving = false); render() }
        "moved" => {
            let address = with(|a| a.s.net.address.trim().to_string());
            if address.is_empty() { return }
            match net(|n| n.known.clone()) {
                Some(Known::Station(p)) => { net_know(Some(Known::Station(Pass { address, ..p }))); net_open() }
                // it is looked for again at the new place, with the key it had
                Some(Known::Direct(d, _)) => { with(|a| { a.s.net.key = d.key; a.s.net.moving = false; }); net_pair() }
                None => {}
            }
        }
        "bed" => crate::mesh_box::act("open"),
        "ask" => { with(|a| a.s.net.asking = true); render() }
        "not-yet" => { with(|a| a.s.net.asking = false); render() }
        "print" => net_send(true, false),
        "send" => net_send(false, false),
        "wait" => net_send(false, true),
        "done" => { with(|a| a.s.net.job = None); render() }
        "back" => { with(|a| a.s.net.job = None); render(); if with(|a| a.s.net.link == Link::Off) { net_open() } else { net_file() } }
        "cancel-job" => {
            let (id, way) = with(|a| (a.s.net.job.as_ref().map_or(0, |j| j.job), a.s.net.way));
            // before the station has given it a number, letting go of the connection is what ends it
            if id == 0 || way == To::Direct { net_round(); net_drop(); with(|a| if let Some(j) = &mut a.s.net.job { j.stage = Stage::Canceled; }); return render() }
            spawn_local(async move { if let Some(s) = net(|n| n.station.clone()) { if let Err(t) = s.cancel(id).await { with(|a| a.s.net.trouble = Some(t)); render(); } } });
        }
        "pause" | "resume" => net_order(if what == "pause" { "pause" } else { "resume" }),
        "stop" | "stop-no" => { with(|a| a.s.net.stopping = what == "stop"); render() }
        "stop-yes" => net_order("stop"),
        "forget" | "forget-no" => { with(|a| a.s.net.forgetting = what == "forget"); render() }
        "forget-yes" => {
            let s = net(|n| n.station.clone());
            spawn_local(async move { if let Some(s) = s { let _ = s.forget().await; } net_round(); net_drop(); net_know(None); with(|a| a.s.net = Net { able: a.s.net.able, ..Net::default() }); render(); });
        }
        "save" => { dialog(None); save(Save::Print) }
        _ => {}
    }
}

// ---- the examples ------------------------------------------------------------------------------------------------------------------------

/// Is this the moment to bring something onto the plate? If not, it is said why.
fn can_bring(what: &str) -> bool {
    let n = with(|a| if a.s.phase != Phase::Ready { Some(("Choose your printer first", format!("Then {what}."))) } else if a.s.slicing.is_some() { Some(("A plate is being sliced", format!("When it is done, {what}."))) } else { None });
    if let Some((t, x)) = n { with_note(Notice::new(Tone::Info, t, x, &[])); return false }
    true
}
/// A file of the page itself.
pub(crate) async fn own_file(url: &str) -> Option<JsValue> {
    let r: web_sys::Response = JsFuture::from(window().fetch_with_str(url)).await.ok()?.unchecked_into();
    if !r.ok() { return None }
    JsFuture::from(r.array_buffer().ok()?).await.ok()
}
/// The list of useful objects: fetched when the shelf is first opened.
async fn fetch_objects() {
    let url = with(|a| format!("{}objects/index.json", a.base));
    let l = own_file(&url).await.and_then(|b| serde_json::from_slice::<Value>(&Uint8Array::new(&b).to_vec()).ok()).filter(Value::is_array);
    with(|a| { a.s.shelf.failed = l.is_none(); a.s.shelf.entries = l.unwrap_or_default(); });
    render();
}
/// An object from the shelf: sliced and ready to print, or onto the plate.
fn get_object(id: &str, print: bool) {
    let Some((e, file)) = with(|a| learn::object(&a.s, id)) else { return };
    if !can_bring("take it from the shelf") { return }
    let name = e["name"].as_str().unwrap_or("Object").to_string();
    let id = id.to_string();
    job(&format!("Fetching {name}"), async move {
        let made = match crate::sizes::made(&id, &e).await { Ok(m) => m, Err(w) => { with(|a| a.s.sizes.said = w); return Ok(()) } };
        let b = if let Some(m) = made { m } else { own_file(&with(|a| format!("{}{file}", a.base))).await.ok_or("It could not be fetched. Is there a network?")?.into() };
        let f = File::new_with_u8_array_sequence(&Array::of1(&b), &format!("{name}.{}", file.rsplit('.').next().unwrap_or("stl"))).map_err(|e| error_text(&e))?;
        // after this job: the next one, or a dialog
        spawn_local(async move {
            sleep(0).await;
            with(|a| { a.from = "Useful objects".into(); a.own = e["settings"].clone(); });
            if print { quick(vec![f]) } else { open_files(vec![f]) }
        });
        Ok(())
    });
}

/// The settings among them go on together and in two rounds: some change others when they are set, and the engine's questions about that were
/// answered when the example set them.
async fn commands(l: Vec<(String, Value)>) -> Result<(), String> {
    let (set, l): (Vec<_>, Vec<_>) = l.into_iter().partition(|c| c.0 == "config.set");
    put_on(set.into_iter().map(|(_, v)| ("print".to_string(), v["key"].as_str().unwrap_or("").to_string(), v["value"].clone())).collect()).await?;
    for (c, v) in l {
        call(&c, v).await?;
    }
    Ok(())
}
fn keep_guide(keep: Option<&Value>) {
    if let Ok(Some(st)) = window().local_storage() { let _ = match keep { Some(k) => st.set_item(GUIDE, &k.to_string()), None => st.remove_item(GUIDE) }; }
}
/// Puts an example on a plate of its own. `guided`: and leads through it.
fn learn(id: String, guided: bool) {
    if !can_bring("open the example") { return }
    close_tool();
    with(|a| { a.s.choice.invited = true; a.s.scope = None; });
    remember();
    job("Getting the example ready", async move {
        give_back().await?;
        let Some((e, stl)) = learn::one(&id).zip(examples::model(&id)) else { return Ok(()) };
        let name = format!("{}.stl", e["name"].as_str().unwrap_or("Example"));
        let path = format!("/in/{name}");
        let data = Uint8Array::from(&stl[..]).buffer();
        let file = File::new_with_u8_array_sequence(&Array::of1(&data), &name).map_err(|e| error_text(&e))?;
        ask(vec![("type", "write".into()), ("path", path.as_str().into()), ("data", data.clone().into())], Some(data.into())).await?;
        let mut q = with(|a| learn::open(&a.s, &id, &path, guided));
        // the strength from before the example: its own settings come with the next line
        if guided { q["keep"]["strength"] = with(|a| a.s.strengths.values.clone()); }
        let r = commands(q["commands"].as_array().into_iter().flatten().map(|c| (c[0].as_str().unwrap_or("").to_string(), c[1].clone())).collect()).await;
        let _ = ask(vec![("type", "remove".into()), ("path", path.as_str().into())], None).await;
        r?;
        with(|a| a.files.push(file));
        if guided { keep_guide(Some(&q["keep"])); }
        refresh().await?;
        if let Some((i, x)) = with(|a| learn::aside(&a.s)) {
            call("selection.set", json!({"items": [{"obj": i, "inst": -1, "vol": -1}]})).await?;
            call("selection.translate", json!({"delta": [x, 0, 0]})).await?;
            refresh().await?;
        }
        show_tab(Tab::Prepare);
        look(json!({"do": "zoom_to", "name": "all", "room": 0.75}));
        if guided { with(|a| { let start = learn::now(&a.s); a.s.steps_aside(); a.s.guide = Some(Guide { id, step: 0, keep: q["keep"].clone(), start, closing: false }); }); say(&with(|a| learn::spoken(&a.s))); }
        Ok(())
    });
}
/// Ends the guided example that runs, if one does: plate and settings are as they were before it.
async fn give_back() -> Result<(), String> {
    let Some(g) = with(|a| { a.s.scope = None; a.s.guide.take() }) else { return Ok(()) };
    refresh().await?;
    commands(with(|a| learn::leave(&a.s, &g.keep))).await?;
    // after that: a spiral vase, which insists on values of its own, is off by then
    crate::strengths::back(&g.keep["strength"]).await?;
    keep_guide(None);
    let name = learn::one(&g.id).and_then(|e| e["name"].as_str().map(|n| format!("{n}.stl"))).unwrap_or_default();
    with(|a| {
        a.files.retain(|f| f.name() != name);
        // what was made of the other plates still stands
        let had = if g.keep["empty"] == true { 0 } else { g.keep["plates"].as_u64().unwrap_or(1) as usize };
        a.s.results.retain(|n, _| *n < had);
        a.s.result = Value::Null;
        a.s.steps_again(false);
    });
    refresh().await
}
/// One step on or back; the step after the last is the word at the end.
fn guide_step(by: i64) {
    let learned = with(|a| {
        let now = learn::now(&a.s);
        let g = a.s.guide.as_mut()?;
        let n = learn::one(&g.id)?["steps"].as_array()?.len();
        g.step = (g.step as i64 + by).clamp(0, n as i64) as usize;
        (g.start, g.closing) = (now, false);
        (g.step == n && !a.s.choice.learned.contains(&g.id)).then(|| g.id.clone())
    });
    if let Some(id) = learned { with(|a| a.s.choice.learned.push(id)); remember(); }
    say(&with(|a| learn::spoken(&a.s)));
    render();
}
/// Something changed: is the step done that waits for it?
fn guide_look() {
    if with(|a| a.s.guide.as_ref().is_some_and(|g| !g.closing && learn::done(&a.s, g))) { guide_step(1) }
}

/// Those of the files the page can open; for the others it is said why not.
fn can_open(files: Vec<File>) -> Vec<File> {
    with(|a| a.s.notices.retain(|n| n.tone == Tone::Info));
    let mut good = vec![];
    for f in files {
        match words::before_opening(&f.name(), f.size(), with(|a| a.s.limit)) {
            Err(n) => with(|a| a.s.notices.push(n)),
            Ok(n) => { with(|a| a.s.notices.extend(n)); good.push(f) }
        }
    }
    good
}

pub(crate) fn open_files(files: Vec<File>) {
    if files.is_empty() { return }
    if with(|a| a.s.tab == Tab::Design && a.s.phase == Phase::Ready) { return designing::open(files) }
    if making::takes(&files) { return making::picture(files) }
    if with(|a| a.s.phase != Phase::Ready) {
        let starts = with(|a| { a.early.extend(files); a.s.phase == Phase::Starting });
        return with_note(if starts { Notice::new(Tone::Info, "The engine is on its way", "The model opens as soon as it is here.", &[]) } else { Notice::new(Tone::Info, "Choose your printer first", "Then the model opens.", &[]) });
    }
    if files.len() == 1 && files[0].name().to_lowercase().ends_with(".svg") && with(|a| a.s.mode() != Mode::Easy) { let f = files[0].clone(); return job("Adding the drawing", crate::svg::run::open(f, "part".into())) }
    let good = can_open(files);
    if good.is_empty() { with(|a| a.done += 1); return render() }
    if good.iter().any(is_zip) { return unpack(good, String::new(), "open".into()) }
    let what = if good.len() == 1 { format!("Opening {}", good[0].name()) } else { format!("Opening {} files", good.len()) };
    job(&what, async move {
        show_tab(Tab::Prepare);
        bring(good, true).await?;
        doing(None);
        refresh().await?;
        look(json!({"do": "zoom_to", "name": "all", "room": 0.75}));
        say(&with(|a| a.s.parts().last().map(|p| format!("Opened {}", p["name"].as_str().unwrap_or("the model"))).unwrap_or_default()));
        Ok(())
    });
}

/// Puts models on the plate that is shown. `ask_first`: a project may take the place of what is open, when the person says so. Tells the printer a
/// project was made for, when it is another one, and whether it was opened whole.
async fn bring(good: Vec<File>, ask_first: bool) -> Result<(String, bool), String> {
    let (mut made_for, mut all) = (String::new(), false);
    let own = with(|a| a.own.take());
    for f in good {
        let name = f.name();
        doing(Some(&name));
        let buf = JsFuture::from(f.array_buffer()).await.map_err(|_| format!("{name} could not be read."))?;
        // a STEP file is made into meshes first, by a program of its own
        let buf = if crate::step::is(&name) { match crate::step::meshes(&name, buf, &f).await? { Some(b) => b, None => { crate::changes::look_up(); continue } } } else { buf };
        let path = format!("/in/{}", name.chars().map(|c| if c.is_alphanumeric() || " .-_()+,&".contains(c) { c } else { '_' }).collect::<String>());
        let project = if name.to_lowercase().ends_with(".3mf") && f.size() < 100e6 { crate::project::read(&Uint8Array::new(&buf).to_vec()) } else { None };
        ask(vec![("type", "write".into()), ("path", path.as_str().into()), ("data", buf.clone())], Some(buf)).await?;
        let (before, had, said) = with(|a| (a.s.parts().len(), a.s.slots().len(), a.s.notices.len()));
        crate::leaflet::fresh().await;
        // A project for this printer is opened with everything it has. One for another printer gives its models and colors, because the person
        // has the printer they have. When something is on the plate already the engine asks which of the two it shall be.
        let home = project.as_ref().and_then(|p| with(|a| a.s.brands.iter().find(|b| b.models.iter().any(|m| m.0 == p.printer)).map(|b| b.id.clone())));
        let other = project.as_ref().filter(|p| with(|a| a.s.choice.model != p.printer)).map(|p| p.printer.clone());
        let whole = home.is_some() && if before > 0 { ask_first } else { other.is_none() };
        if let Some(b) = home.filter(|_| whole) { need(&b).await?; }
        let r = call("project.load", json!({"paths": [path], "names": [name], "load_config": whole, "ask_multi": false})).await;
        let _ = ask(vec![("type", "remove".into()), ("path", path.as_str().into())], None).await;
        let r = r?;
        let now = r["objects"].as_array().map_or(0, Vec::len);
        if r["canceled"] == true { continue }
        made_for = other.clone().unwrap_or_default();
        // what the open project is called tells whether it was taken as one
        let opened = whole && now > 0 && r.get("opened_document").is_some();
        if opened {
            with(|a| { a.files = vec![f]; a.s.notices.truncate(said.min(a.s.notices.len())); });
            adopt().await?;
            if let Some(f) = with(|a| a.files.first().cloned()) { remember_model(&f).await; }
            crate::leaflet::arrived(&name).await;
            all = true;
            continue;
        }
        if now <= before { with(|a| a.s.notices.truncate(said)); return Err(format!("There is no model in {name}, or it is damaged.")); }
        // what this model needs to come out right is set for it alone
        for obj in before..now { for (key, value) in own.as_object().into_iter().flatten() { call("objconfig.set", json!({"obj": obj, "vol": -1, "key": key, "value": value})).await?; } }
        remember_model(&f).await;
        with(|a| a.files.push(f));
        // a project with several colors brings them along; what is on the plate already keeps its own
        if let Some(p) = other.filter(|p| !p.is_empty() && before == 0) {
            with_note(Notice::new(Tone::Info, "Made for another printer", format!("{name} is a project for {p}. Its models and colors are here, printer and settings stay yours."), &[]));
        }
        if before == 0 && project.is_some() { crate::leaflet::arrived(&name).await; }
        let colors = project.map(|p| p.colors).unwrap_or_default();
        if colors.len() > 1 {
            let now = call("presets.state", json!({})).await?["filaments"].as_array().map_or(0, Vec::len);
            for (i, c) in colors.iter().enumerate().take(now).skip(if before == 0 { 0 } else { had }).filter(|(_, c)| !c.is_empty()) {
                call("presets.filament_color", json!({"slot": i, "color": c})).await?;
            }
        }
    }
    with(|a| a.from.clear());
    Ok((made_for, all))
}

/// After a project was opened with its own settings: the page's choices are the ones the engine has now.
pub(crate) async fn adopt() -> Result<(), String> {
    with(|a| { a.s.results.clear(); a.s.result = Value::Null; });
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
    });
    remember();
    Ok(())
}

/// Notes what the page is working on, so that it can say so when it was ended in the middle of it.
fn doing(what: Option<&str>) {
    if came() { return }
    if let Ok(Some(st)) = window().local_storage() { let _ = match what { Some(w) => st.set_item(DOING, w), None => st.remove_item(DOING) }; }
}

/// Something failed. When it was the memory, the engine starts again with an empty plate, because what it took it does not give back.
fn went_wrong(title: &str, why: &str) {
    doing(None);
    if why == "stopped" { return }
    if words::out_of_memory(why) { died(why) } else { with(|a| a.s.notices.push(Notice::new(Tone::Bad, title, words::for_here(why), if why.contains("too close") { &[("arrange", "Arrange")] } else { &[] }))) }
}

pub(crate) fn slice_this() {
    with(|a| a.all = false);
    slice();
}
/// what the page itself has put away, to open it again
pub(crate) const KEPT_NAME: &str = "kept.3mf";
/// the engine has threads: it hears while it slices, and can be stopped
pub(crate) fn threads() -> bool { with(|a| a.kind == "mt") }
fn slice() {
    if with(|a| a.s.busy.is_some()) { return with(|a| a.slice_after = true) }
    close_tool();
    // turned, cut and painted parts are more than the files they came from, and so are notes and pictures
    if with(|a| a.kind != "mt" && (a.s.mode() != Mode::Easy || a.s.leaflet.about_parts) && a.kept.is_none() && a.s.can_slice()) {
        return job("Getting ready", async {
            // when this does not work there is no slice either: it would only be tried again and again
            with(|a| a.slice_after = false);
            let path = "/out/kept.3mf";
            call("project.save", json!({"path": path})).await?;
            let data = ask(vec![("type", "read".into()), ("path", path.into()), ("remove", true.into())], None).await?;
            let f = File::new_with_u8_array_sequence(&Array::of1(&data), KEPT_NAME).map_err(|e| error_text(&e))?;
            with(|a| { a.kept = Some(f); a.slice_after = true; });
            Ok(())
        })
    }
    let all = with(|a| a.all && a.s.used_plates().len() > 1);
    if !with(|a| a.s.can_slice() || all && a.s.phase == Phase::Ready && a.s.slicing.is_none()) { return }
    doing(Some(&with(|a| a.s.parts().iter().map(|p| p["name"].as_str().unwrap_or("a model").to_string()).collect::<Vec<_>>().join(", "))));
    with(|a| { a.s.slicing = Some(0.); a.s.stopping = false; a.s.preview = Value::Null; a.said = 0; a.fresh.clear(); a.all = all; a.s.notices.retain(|n| n.tone != Tone::Bad); });
    render();
    spawn_local(async move {
        if let Err(e) = call("slice.start", json!({"plate": if all { -1 } else { plate() as i64 }})).await {
            with(|a| { a.s.slicing = None; a.s.quick = None; });
            went_wrong("It could not be sliced", &e);
            render();
        }
    });
}

/// what a press on the note about a finished plate does
const SEE: &str = "tab:preview";
async fn after_slice() {
    with(|a| a.kept = None);
    // without threads the result is here before the command's own answer
    let _ = refresh().await;
    let (all, wrong, done) = with(|a| {
        let (all, fresh, mark) = (std::mem::take(&mut a.all), std::mem::take(&mut a.fresh), a.s.values["#"]["v"].clone());
        a.s.slicing = None;
        let used: Vec<usize> = a.s.used_plates().iter().map(|p| p.0).collect();
        let (mut wrong, mut done) = (vec![], vec![]);
        a.slices += 1;
        let nr = a.slices;
        for n in fresh {
            let Some(r) = a.s.results.get_mut(&n) else { continue };
            match r["state"].as_str() {
                Some("done") => { r["mark"] = mark.clone(); r["nr"] = nr.into(); done.push(n) }
                // a plate with nothing on it is no fault when all are sliced
                Some("empty") if all && !used.contains(&n) => {}
                Some("error" | "empty") => wrong.push((n, r["text"].as_str().unwrap_or("").to_string())),
                _ => {}
            }
        }
        a.s.result = a.s.results.get(&a.s.plate()).cloned().unwrap_or(Value::Null);
        (all, wrong, done)
    });
    doing(None);
    let waits = with(|a| a.s.quick.is_some());
    for (n, e) in wrong { if waits { continue } went_wrong(&if all { format!("Plate {} could not be sliced", n + 1) } else { "It could not be sliced".into() }, &e); }
    // the plate that is shown, or else the first that worked
    if let Some(&n) = done.first().filter(|_| !done.contains(&plate())) { let _ = call("plate.select", json!({"plate": n})).await; let _ = refresh().await; }
    if !done.is_empty() {
        // who makes or designs something meanwhile stays with it
        if with(|a| matches!(a.s.tab, Tab::Design | Tab::Make)) {
            let (time, grams) = with(|a| (words::clock(a.s.result["time"].as_f64().unwrap_or(0.)), words::number(a.s.result["weight"].as_f64().unwrap_or(0.), 1)));
            with(|a| { a.s.notices.retain(|n| !n.fixes.iter().any(|f| f.0 == SEE)); a.s.notices.push(Notice::new(Tone::Info, "The plate is sliced", &format!("{time}, {grams} g"), &[(SEE, "Look at it")])); });
        } else { show_tab(Tab::Preview) }
        let many = with(|a| a.s.slots().len() > 1);
        look(json!({"do": "preview_set", "set": {"view_type": if many { view::BY_MATERIAL } else { view::BY_LINE }}}));
        say(&with(|a| format!("Sliced: {}, {} grams, {} layers", words::clock(a.s.result["time"].as_f64().unwrap_or(0.)), words::number(a.s.result["weight"].as_f64().unwrap_or(0.), 1), a.s.result["layers"])));
    }
    if !done.is_empty() { with(|a| a.s.slices += 1); }
    // what this strength takes stands on its card from now on
    if done.contains(&plate()) { with(|a| { let t = a.s.told(); if let (false, Some(id)) = (t["changed"] == true, a.s.strength()) { let f = a.s.result["cost_facts"].clone(); a.s.sliced_with(&id, &f); } }); render(); }
    guide_look();
    if waits { quick_done(); } else if with(|a| a.s.dialog.is_none()) { next_arrival(); }
    render();
}

fn plate() -> usize {
    with(|a| a.s.plate())
}

pub(crate) fn show_tab(t: Tab) {
    if t == Tab::Preview { close_tool(); with(|a| a.s.notices.retain(|n| !n.fixes.iter().any(|f| f.0 == SEE))); }
    let was = with(|a| { a.s.now = js_sys::Date::now(); if a.s.phone && !a.s.lying && a.s.tab != t { a.s.sheet = 0; } std::mem::replace(&mut a.s.tab, t) });
    look(json!({"do": "preview", "on": t == Tab::Preview, "plate": plate()}));
    render();
    // the other panel begins at its top
    if let Some(e) = el("side").filter(|_| was != t) { e.set_scroll_top(0); with(|a| a.marked.clear()); mark(); }
}

#[derive(Clone, Copy, PartialEq)]
enum Save {
    Print,
    /// the print files of all plates in one, as Bambu Lab printers read it
    All,
    Project,
}
/// The browser's own dialog for saving, where there is one: it can write straight to a card. It has to be asked for while the press still counts.
fn where_to(name: &str, what: &str, kind: &str) -> Option<Promise> {
    let w = window();
    let ending = &name[name.rfind('.').unwrap_or(0)..];
    get(&w, "showSaveFilePicker").dyn_into::<Function>().ok()?.call1(&w, &js(&json!({"suggestedName": name, "types": [{"description": what, "accept": {kind: [ending]}}]}))).ok()?.dyn_into().ok()
}
/// The place the person chose (none inside: it becomes a download); nothing at all when they changed their mind.
async fn answered(p: Option<Promise>) -> Option<Option<JsValue>> {
    let Some(p) = p else { return Some(None) };
    match JsFuture::from(p).await { Ok(h) => Some(Some(h)), Err(e) if text(&e, "name") == "AbortError" => None, Err(_) => Some(None) }
}
/// Writes the file to the chosen place or downloads it, and says so.
async fn hand_out(to: Option<JsValue>, data: &JsValue, name: &str) -> Result<(), String> {
    let bytes = Uint8Array::new(data).length() as f64;
    let done = to.is_some();
    if let Some(h) = to {
        let write = async {
            let s = JsFuture::from(get(&h, "createWritable").dyn_into::<Function>()?.call0(&h)?.dyn_into::<Promise>()?).await?;
            JsFuture::from(get(&s, "write").dyn_into::<Function>()?.call1(&s, data)?.dyn_into::<Promise>()?).await?;
            JsFuture::from(get(&s, "close").dyn_into::<Function>()?.call0(&s)?.dyn_into::<Promise>()?).await
        };
        write.await.map_err(|e| format!("The file could not be written: {}. Is the card full, taken out or write-protected?", error_text(&e)))?;
    } else { download(data, name)?; }
    with_note(Notice::new(Tone::Info, "Saved", if done { format!("{name}, {}", words::megabytes(bytes)) } else { format!("{name}, {}{}", words::megabytes(bytes), with(|a| a.s.browser).kept()) }, &[]));
    Ok(())
}
/// What would spoil the print is asked about before a place for the file is chosen or a menu opens; then `go`. Back: nothing happens, and nothing is said.
fn if_it_may_leave(all: bool, go: impl FnOnce() + 'static) {
    if !all && !with(|a| a.s.result["check"]["stop"] == true) { return go() }
    job("", async move {
        if call("print_file.may_leave", json!({"plate": if all { -1 } else { plate() as i64 }})).await? == true { spawn_local(async move { sleep(20).await; go() }); }
        Ok(())
    });
}
/// Saves the print file or the project.
fn save(what: Save) { if what == Save::Project { save_now(what) } else { if_it_may_leave(what == Save::All, move || save_now(what)) } }
fn save_now(what: Save) {
    let project = what == Save::Project;
    let bambu = with(|a| a.s.bambu());
    let name = if project { file_name(&with(|a| a.s.parts().first().and_then(|p| p["name"].as_str().map(str::to_string)).unwrap_or_default()), true).replace(".gcode.3mf", ".3mf") } else { print_name(what == Save::All, bambu) };
    let packed = project || bambu;
    let sent = crate::prints_box::sent();
    let promise = where_to(&name, if project { "Project" } else { "Print file" }, if packed { "model/3mf" } else { "text/x.gcode" });
    job("Writing the file", async move {
        let Some(to) = answered(promise).await else { return Ok(()) };
        let data = if project {
            let path = "/out/print.3mf";
            call("project.save", json!({"path": path})).await?;
            ask(vec![("type", "read".into()), ("path", path.into()), ("remove", true.into())], None).await?
        } else { print_file(what == Save::All).await?.1 };
        hand_out(to, &data, &name).await?;
        if !project { with(|a| a.s.saves += 1); crate::prints_box::saved(name, sent); guide_look(); }
        // on a card nobody tells the printer which spool is which
        if what == Save::Print && with(|a| crate::feeding::for_card(&a.s)) { with_note(Notice::new(Tone::Info, "This print takes several filaments", "Hang each spool where the print expects it.", &[("feed:card", "Where the spools belong")])); }
        Ok(())
    });
}

/// Hands the print file to the system's own menu. That wants a tap, and making a large file can take longer than a tap counts: then it asks for one more.
fn share() { if_it_may_leave(false, share_now) }
fn share_now() {
    let nav = get(&window(), "navigator");
    let go = move |nr: u64, f: File| {
        let what = js(&json!({}));
        let _ = Reflect::set(&what, &"files".into(), &Array::of1(&f));
        let p = get(&nav, "share").dyn_into::<Function>().ok().and_then(|s| s.call1(&nav, &what).ok()).and_then(|p| p.dyn_into::<Promise>().ok());
        spawn_local(async move {
            let Some(p) = p else { return };
            match JsFuture::from(p).await {
                Ok(_) => { with(|a| { a.ready_file = None; a.s.saves += 1; a.s.notices.retain(|n| n.title != "The file is ready"); }); guide_look(); render(); }
                Err(e) if text(&e, "name") == "AbortError" => {}
                Err(e) if text(&e, "name") == "NotAllowedError" => { with(|a| a.ready_file = Some((nr, f))); with_note(Notice::new(Tone::Info, "The file is ready", "", &[("share", "Share it")])); }
                Err(_) => with_note(Notice::new(Tone::Warn, "The system did not take the file", "Save it instead.", &[("save", "Save")])),
            }
        });
    };
    // the file that waits for its tap is that of the slice it was made from
    let nr = with(|a| a.s.result["nr"].as_u64().unwrap_or(0));
    if let Some((_, f)) = with(|a| a.ready_file.take().filter(|f| a.s.sliced() && f.0 == nr)) { return go(nr, f) }
    if !with(|a| a.s.sliced()) { return }
    job("Making the print file", async move {
        let (name, data) = print_file(false).await?;
        go(nr, File::new_with_u8_array_sequence(&Array::of1(&data), &name).map_err(|e| error_text(&e))?);
        Ok(())
    });
}
/// The print file of the plate that is shown, or of all plates in one: name and bytes.
async fn print_file(all: bool) -> Result<(String, JsValue), String> {
    file_of(all, with(|a| a.s.bambu()), false).await
}
/// `asked`: what the check found is said where the file goes to, so the engine does not ask, too.
async fn file_of(all: bool, project: bool, asked: bool) -> Result<(String, JsValue), String> {
    let path = "/out/print";
    if project { call("project.export_sliced", json!({"path": path, "plate": plate(), "all": all, "pictures": false, "asked": asked})).await?; } else { call("slice.export_gcode", json!({"path": path, "plate": plate(), "asked": asked})).await?; }
    Ok((print_name(all, project), ask(vec![("type", "read".into()), ("path", path.into()), ("remove", true.into())], None).await?))
}
/// Named after what lies on the plate that is saved; all plates after the first part of them.
fn print_name(all: bool, project: bool) -> String {
    let model = with(|a| a.s.parts().iter().find(|p| all || a.s.here(p)).and_then(|p| p["name"].as_str().map(str::to_string)).unwrap_or_default());
    if all { file_name(&format!("{} all plates", file_name(&model, false).trim_end_matches(".gcode")), project) } else { file_name(&model, project) }
}

pub(crate) fn download(data: &JsValue, name: &str) -> Result<(), String> {
    download_blob(&web_sys::Blob::new_with_u8_array_sequence(&Array::of1(data)).map_err(|e| error_text(&e))?, name)
}
pub(crate) fn download_blob(blob: &web_sys::Blob, name: &str) -> Result<(), String> {
    let url = web_sys::Url::create_object_url_with_blob(blob).map_err(|e| error_text(&e))?;
    let a: web_sys::HtmlAnchorElement = doc().create_element("a").unwrap().unchecked_into();
    a.set_href(&url);
    a.set_download(name);
    a.click();
    // the browser reads it in its own time
    spawn_local(async move { sleep(60_000).await; let _ = web_sys::Url::revoke_object_url(&url); });
    Ok(())
}

pub(crate) fn with_note(n: Notice) {
    say(&n.title);
    with(|a| { a.s.notices.retain(|x| x.title != n.title); a.s.notices.push(n) });
    render();
    // there it stands at the top of the page
    if with(|a| a.s.tab == Tab::Models) { if let Some(e) = el("models") { e.set_scroll_top(0); } }
}

/// One control was used.
pub(crate) fn act(what: &str, value: &str, from: &Element) {
    if designing::act(what, value, from) || making::act(what, value, from) { return }
    let (verb, rest) = what.split_once(':').unwrap_or((what, ""));
    let num = |t: &str| t.parse::<usize>().unwrap_or(0);
    if matches!(verb, "save" | "save-all" | "share") && crate::stock_box::held(what) { return }
    match verb {
        "x" => crate::extra::run::act(rest, value, true),
        "tab" if rest == "models" => show_tab(Tab::Models),
        "tab" if rest == "design" => show_tab(Tab::Design),
        "words" => {
            with(|a| a.s.words = value.into());
            for (i, x) in crate::take::SITES.iter().enumerate() {
                if let Some(e) = el(&format!("site-{i}")) { let _ = e.set_attribute("href", &x.find(value)); }
                if let Some(e) = el(&format!("site-says-{i}")) { e.set_text_content(Some(&models::card_says(i, value))); }
            }
        }
        "link-text" => with(|a| a.s.link = value.into()),
        "link" => take_link(&with(|a| a.s.link.clone())),
        "net" => net_act(rest),
        "skip" => crate::skipping::act(rest),
        "queue" => crate::queueing::act(rest),
        "queue-at" | "queue-printer" => crate::queueing::choose(verb, value),
        "feed" => crate::feeding::act(rest, value),
        "net-address" => with(|a| a.s.net.address = value.into()),
        "net-code" => with(|a| a.s.net.code = value.into()),
        "net-key" => with(|a| a.s.net.key = value.into()),
        "net-way" => { with(|a| { a.s.net.wired = crate::cable::able(); a.s.net.way = match rest { "direct" => To::Direct, "cable" => To::Cable, _ => To::Station }; a.s.net.trouble = None; }); render() }
        "net-printer" => { with(|a| { let n = &mut a.s.net; if let Some(p) = n.printers.get(num(rest)) { n.printer = p.id.clone(); n.slots.clear(); n.touch = Default::default(); n.timelapse = None; (n.other, n.stopping) = (false, false); n.suggest(); } }); render(); net_file() }
        "net-level" => { with(|a| a.s.net.unlevel = value != "true"); render() }
        "net-timelapse" => { with(|a| a.s.net.timelapse = Some(value == "true")); render() }
        "net-other" => { with(|a| a.s.net.other = value == "true"); render() }
        "net-spoilt" => { with(|a| a.s.net.spoilt = value == "true"); render() }
        "quick-print" => { dialog(None); with(|a| a.s.quick = None); net_start() }
        "fold" => {
            let get = with(|a| { let x = &mut a.s.shelf; let f = if rest == "objects" { &mut x.objects } else { &mut x.guides }; *f = !*f; x.objects && x.entries.is_null() && !x.failed });
            render();
            if get { spawn_local(fetch_objects()) }
        }
        "objects-again" => { with(|a| a.s.shelf.failed = false); render(); spawn_local(fetch_objects()) }
        "sizes" => crate::sizes::act(rest, value),
        "shelf" => { with(|a| a.s.shelf.group = rest.into()); render() }
        "shelf-search" => {
            with(|a| a.s.shelf.search = value.into());
            if let Some(e) = el("shelf-hits") { e.set_inner_html(&with(|a| learn::hits(&a.s))); }
            // the page as it is now, so that the next picture does not take the typed word away
            with(|a| { let now = models::page(&a.s); a.shown.insert("models", now); });
        }
        "surprise" => gallery::surprise(),
        "fav" => gallery::favorite(rest),
        "own-ask" => gallery::ask_own(),
        "own-save" => gallery::save_own(),
        "own-cancel" => { with(|a| a.s.shelf.candidates = Value::Null); render() }
        "own-add" => gallery::add_own(),
        "own-share" => gallery::share_own(rest),
        "own-remove" => gallery::remove_own(rest),
        "get" => { gallery::used(rest.split_once(':').map_or("", |x| x.1)); let (how, id) = rest.split_once(':').unwrap_or_default(); get_object(id, how == "print") }
        "learn" | "learn-plain" => learn(rest.into(), verb == "learn"),
        "guide" => match rest {
            "next" => guide_step(1),
            "back" => guide_step(-1),
            "leave" => job("Putting everything back", async { give_back().await?; show_tab(Tab::Prepare); look(json!({"do": "zoom_to", "name": "plate"})); Ok(()) }),
            "keep" => { with(|a| { a.s.guide = None; a.s.steps_again(true); }); keep_guide(None); render() }
            _ => { with(|a| if let Some(g) = &mut a.s.guide { g.closing = rest == "close"; }); render(); }
        },
        "invite" => { with(|a| a.s.shelf.guides = true); show_tab(Tab::Models); if let Some(e) = el("models") { e.set_scroll_top(0); } }
        "empty-plate" => { with(|a| a.s.notices.retain(|n| !n.fixes.iter().any(|f| f.0 == what))); job("", async { call("objects.delete_all", json!({})).await?; with(|a| { a.files.clear(); a.s.results.clear(); a.s.result = Value::Null; }); refresh().await }) }
        "share" => share(),
        "invite-no" => { with(|a| a.s.choice.invited = true); remember(); render() }
        "beside" => { beside(rest); with(|a| a.s.notices.retain(|n| !n.fixes.iter().any(|f| f.0 == what))); render() }
        "open-download" => open_download(),
        "recent" => { let id = rest.parse().unwrap_or(0); spawn_local(open_recent(id)) }
        "recent-del" => { let id = rest.parse().unwrap_or(0); spawn_local(async move { forget(id).await; render() }) }
        "recent-clear" => { with(|a| a.s.recent.clear()); keep_recent(); render(); spawn_local(async { later(&get(&window(), "caches"), "delete", &Array::of1(&RECENT_BOX.into())).await; }) }
        "arrive" => { with(|a| a.s.choice.arrive = rest.into()); remember(); render() }
        "for" => {
            let always = el("always").is_some_and(|e| e.unchecked_into::<HtmlInputElement>().checked());
            let Some((files, site)) = with(|a| if a.arrived.is_empty() { None } else { Some(a.arrived.remove(0)) }) else { return dialog(None) };
            if always { with(|a| a.s.choice.arrive = rest.into()); remember(); }
            dialog(None);
            take_in(files, site, rest);
        }
        "zip" | "zip-all" => {
            with(|a| if let Some(Dialog::Zip(_, l, _)) = &mut a.s.dialog { let on = value == "true"; for (i, x) in l.iter_mut().enumerate() { if verb == "zip-all" || i == num(rest) { x.1 = on; } } });
            render();
        }
        "zip-go" => {
            let Some(Dialog::Zip(_, l, _)) = with(|a| a.s.dialog.clone()) else { return };
            dialog(None);
            job("Taking the models out of the ZIP file", unzip(l.into_iter().filter(|x| x.1).map(|x| x.0).collect()));
        }
        "quick-save" => { dialog(None); with(|a| a.s.quick = None); save(Save::Print) }
        "quick-plate" => { dialog(None); with(|a| a.s.quick = None); show_tab(Tab::Prepare) }
        "quick-stop" => { with(|a| a.s.quick = None); dialog(None); act("stop", "", from) }
        "quick-supports" => { with(|a| if let Some(q) = &mut a.s.quick { q.step = Step::Slicing; q.notes.clear(); }); job("", set_supports(true)); slice_this() }
        "install" => spawn_local(async {
            let p = get(&window(), "installer");
            let asked = get(&p, "prompt").dyn_into::<Function>().ok().and_then(|f| f.call0(&p).ok()).and_then(|r| r.dyn_into::<Promise>().ok());
            if let Some(r) = asked { let _ = JsFuture::from(r).await; }
            // the browser gives this only once; whatever the answer was, it is not asked again
            with(|a| { a.s.can_install = false; a.s.choice.install = "asked".into(); });
            remember();
            render();
        }),
        "install-no" => { with(|a| a.s.choice.install = "no".into()); remember(); render() }
        "tab" => show_tab(if rest == "preview" && with(|a| a.s.sliced() || a.s.old_picture()) { Tab::Preview } else { Tab::Prepare }),
        "sheet" => { if !with(|a| std::mem::take(&mut a.slid)) { let n = with(|a| u8::from(a.s.sheet == 0)); sheet(n) } }
        "modes" => dialog(Some(Dialog::Modes)),
        "mode" => {
            if with(|a| a.s.dialog == Some(Dialog::Modes)) { dialog(None); }
            if with(|a| a.s.tool == crate::colors_box::TOOL) { crate::colors_box::act("done"); } else if rest == "easy" { close_tool(); crate::inside::run::whole(); }
            with(|a| a.s.scope = None);
            with(|a| { a.s.choice.mode = rest.into(); a.s.search.clear(); a.s.only_changed = false; a.s.open.clear(); });
            remember();
            if rest == "pro" { job("", need_pro()) } else if rest == "easy" { job("", async { crate::easy_box::checked().await?; render(); Ok(()) }) } else { render() }
        }
        "undo" | "redo" => { let c = if verb == "undo" { "project.undo" } else { "project.redo" }; job("", async move { call(c, json!({})).await?; retool().await?; refresh().await }) }
        "tool" => open_tool(rest),
        "give" => {
            let (field, axis) = rest.split_once(':').map(|(f, a)| (f.to_string(), num(a))).unwrap_or_default();
            let fixed = field == "drop" || field.starts_with("reset");
            let length = ["position", "size"].contains(&field.as_str());
            let unit = with(|a| a.s.unit());
            let v = if fixed { Some(0.) } else if length { units::read(value, unit).filter(|v| v.abs() < 1e5 && (*v > 0. || field != "size")) } else { value.trim().replace(',', ".").replace('\u{2212}', "-").parse::<f64>().ok().filter(|v| v.is_finite() && v.abs() < 1e5 && (*v > 0. || !["size", "scale"].contains(&field.as_str()))) };
            let Some(v) = v else { if length && unit == Unit::Inch { return not_taken(value, if field == "position" { "Place" } else { "Size" }, "a length like 1 1/2, 1.5 or 38 mm") } return not_taken(value, if field == "position" { "Place" } else if field.contains("rotation") { "Angle" } else { "Size" }, if field == "size" || field == "scale" { "a number larger than 0" } else { "a number" }) };
            let q = json!({"field": field, "axis": axis, "value": v, "coords": if field == "scale" { "object" } else { "world" }, "uniform": with(|a| a.s.uniform)});
            job("", async move { call("gizmo.input", q).await?; refresh().await })
        }
        "turn-by" => { let (axis, by) = rest.split_once(':').map(|(a, d)| (num(a), num(d))).unwrap_or_default(); job("", async move { call("gizmo.input", json!({"field": "rotation", "axis": axis, "value": by, "coords": "world"})).await?; refresh().await }) }
        "uniform" => { with(|a| a.s.uniform = value == "true"); render() }
        "center" => job("", async { for i in chosen() { call("object.center", json!({"obj": i})).await?; } refresh().await }),
        "scale-fit" => job("", async { call("object.scale_to_fit", json!({})).await?; refresh().await }),
        "mirror" => { let k = num(rest); job("Mirroring", async move {
            for i in chosen() {
                let t = call("object.transform_get", json!({"obj": i, "inst": 0})).await?;
                let mut m: Vec<f64> = t["mirror"].as_array().map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
                m.resize(3, 1.);
                m[k] = -m[k];
                call("object.transform", json!({"obj": i, "mirror": m, "all_instances": true, "name": "Mirror"})).await?;
            }
            refresh().await
        }) }
        // the slider tells mm, the field what the person measures in
        "cut-z" => match if from.id() == "cut-z" { value.parse::<f64>().ok() } else { units::read(value, with(|a| a.s.unit())) } {
            Some(z) => job("", async move { let c = call("gizmo.cut_set", json!({"z": z})).await?; with(|a| a.s.info["cut"] = c); Ok(()) }),
            None => not_taken(value, "Height of the cut", if with(|a| a.s.unit()) == Unit::Inch { "a length like 1 1/2, 1.5 or 38 mm" } else { "a number" }),
        },
        "heights" => crate::heights::act(rest, value),
        "ownp" => crate::own_plate::act(rest, value),
        "table" => crate::table::act(rest, value),
        "mix" => crate::mixing::act(rest, value),
        "apart" => crate::apart::act(rest, value),
        "hold" => crate::placeholders::act(rest, value),
        "hold-find" => crate::placeholders::act("find", value),
        "bundle" => crate::bundle::act(rest, value),
        "leaflet" => crate::leaflet::act(rest, value),
        "purging" => crate::purging::act(rest, value),
        "doctor" => crate::doctor_box::act(rest),
        "cost" => crate::costs::act(rest, value),
        "stock" => crate::stock_box::act(rest, value),
        "speed" => crate::speed::act(rest),
        "address" => {
            if rest == "take" { let _ = window().open_with_url_and_target_and_features(&format!("./move.html{}", crate::place::query()), "_blank", "noopener"); }
            else if rest == "again" { let _ = window().location().reload(); }
            else { if let Ok(Some(st)) = window().local_storage() { let _ = st.set_item(ADDRESS, "no"); } with(|a| a.s.new_address = false); render() }
        }
        "compare" => crate::compare_box::act(rest),
        "prints" => crate::prints_box::act(rest, value),
        "shelves" => crate::spoolman_box::act(rest),
        "cable" => crate::cable::act(rest),
        "camera" => crate::camera_box::act(rest),
        "fill" => crate::fill_box::act(rest),
        "desk" => crate::desk_box::act(rest, value),
        "plane" => crate::mesh_box::act(rest),
        "plane-turn" => crate::mesh_box::turn(value),
        "changes" => crate::changes::act(rest),
        "step" => crate::step::act(rest),
        "work-cancel" => crate::work::on_page::cancel(),
        "calib" => crate::calib::act(rest, value),
        "cut-reset" => job("", async { let c = call("gizmo.cut_set", json!({"reset": true})).await?; with(|a| a.s.info["cut"] = c); Ok(()) }),
        "cut-opt" => { with(|a| { if !a.s.cut.is_object() { a.s.cut = json!({}); } a.s.cut[rest] = json!(value == "true"); }); render() }
        "cut-go" => job("Cutting", async {
            let q = with(|a| if a.s.cut.is_object() { a.s.cut.clone() } else { json!({}) });
            call("gizmo.cut_perform", q).await?;
            with(|a| { a.s.tool.clear(); a.s.info = Value::Null; a.files.clear(); });
            call("gizmo.set", json!({"name": ""})).await?;
            refresh().await
        }),
        "pins" => {
            let what = rest.to_string();
            job("", async move { let c = if what == "clear" { call("gizmo.cut_connectors_clear", json!({})).await? } else { call("gizmo.cut_connectors_edit", json!({"edit": what == "on"})).await? }; if c.is_object() { with(|a| a.s.info["cut"] = c); } tool_info().await })
        }
        "pin" | "pin-size" | "pin-depth" => {
            let (key, v) = match verb { "pin" => ("type", json!(rest.split(':').nth(1).map(num).unwrap_or(0))), k => (&k[4..], json!(value.parse::<f64>().unwrap_or(2.5))) };
            let q = json!({key: v});
            job("", async move { call("gizmo.cut_connector_params", q).await?; tool_info().await })
        }
        "paint-mode" | "brush" | "paint-color" | "paint-radius" | "paint-angle" | "paint-height" | "paint-overhangs" => {
            let f = value.parse::<f64>().unwrap_or(1.);
            let q = match verb { "paint-mode" => json!({"mode": num(rest)}), "brush" => json!({"tool": rest}), "paint-color" => json!({"mode": 0, "extruder": num(rest)}), "paint-radius" => json!({"radius": f}), "paint-angle" => json!({"smart_fill_angle": f}), "paint-height" => json!({"height": f}), _ => json!({"overhangs_only": value == "true"}) };
            job("", async move { let p = call("paint.set", q).await?; with(|a| a.s.info["paint"] = p); Ok(()) })
        }
        "paint-clear" => job("", async { call("paint.erase_all", json!({})).await?; refresh().await }),
        "split" => { let parts = rest == "parts"; job("Splitting", async move {
            // from the last to the first: the numbers of the others stay
            for i in chosen().into_iter().rev() { call("object.split", json!({"obj": i, "to_parts": parts})).await?; }
            with(|a| a.files.clear());
            refresh().await
        }) }
        "delete" => { let l = chosen(); if with(|a| !(0..a.s.parts().len()).any(|i| a.s.chosen(i))) { return with_note(Notice::new(Tone::Info, "Nothing is chosen", "Press a part on the plate or in the list first.", &[])) } job("Removing it", async move { call("selection.delete", json!({})).await?; with(|a| for i in l.iter().rev() { if *i < a.files.len() { a.files.remove(*i); } }); retool().await?; refresh().await }) }
        "plate-go" => { let v = num(rest); job("", async move {
            call("plate.select", json!({"plate": v})).await?;
            refresh().await?;
            // in the preview its own print is shown, when there is one
            if with(|a| a.s.tab) == Tab::Preview { show_tab(if with(|a| a.s.sliced()) { Tab::Preview } else { Tab::Prepare }); }
            look(json!({"do": "zoom_to", "name": "plate"}));
            Ok(())
        }) }
        "plate-add" => job("", async { call("plate.add", json!({})).await?; refresh().await?; look(json!({"do": "zoom_to", "name": "plate"})); Ok(()) }),
        "plate-del" => job("", async { call("plate.delete", json!({"plate": plate()})).await?; with(|a| { a.s.results.clear(); a.s.result = Value::Null; }); refresh().await?; look(json!({"do": "zoom_to", "name": "plate"})); Ok(()) }),
        "own" => {
            let Some((o, v)) = rest.split_once(':').and_then(|(o, v)| Some((o.parse().ok()?, v.parse().ok()?))) else { return };
            with(|a| { a.s.scope = Some((o, v)); a.s.open.clear(); a.s.search.clear(); a.s.only_changed = false; });
            let pro = with(|a| a.s.mode()) == Mode::Pro;
            job("", async move { if pro { need_pro().await?; } call("selection.set", json!({"items": [{"obj": o, "inst": -1, "vol": -1}]})).await?; if with(|a| !a.s.tool.is_empty()) { retool().await?; } refresh().await?; if let Some(e) = el("side") { e.set_scroll_top(0); } Ok(()) })
        }
        "own-back" => { with(|a| { a.s.scope = None; a.s.parts_shown = true; a.s.open.clear(); a.s.search.clear(); a.s.only_changed = false; }); render() }
        "own-reset" => job("", async { own_reset("").await?; refresh().await }),
        "name-part" => { let i = num(rest); dialog(Some(Dialog::Name(i))); with(|a| a.s.query = a.s.project["objects"][i]["name"].as_str().unwrap_or("").into()); render(); if let Some(q) = el("query") { q.unchecked_into::<HtmlInputElement>().select(); } }
        "name-save" => {
            let Some(Dialog::Name(i)) = with(|a| a.s.dialog.clone()) else { return };
            let n = with(|a| a.s.query.trim().to_string());
            dialog(None);
            if !n.is_empty() { job("", async move { call("object.rename", json!({"obj": i, "name": n})).await?; refresh().await }) }
        }
        "group" => { with(|a| { a.s.choice.group = rest.into(); a.s.open.clear(); a.s.search.clear(); a.s.only_changed = false; }); remember(); top_of_settings() }
        "kind" => { with(|a| { a.s.parts_shown = rest == "parts"; if rest != "parts" && rest != "all" { a.s.choice.kind = rest.into(); } a.s.open.clear(); }); remember(); top_of_settings() }
        "page" => { if let Some((t, p)) = rest.split_once(':') { with(|a| { a.s.choice.pages.insert(t.into(), p.into()); a.s.open.clear(); }); remember(); top_of_settings() } }
        "nozzle-of" => { with(|a| a.s.nozzle = num(value)); render() }
        "edit" => {
            let i = num(value);
            if lost(&["filament"], what, value) { return }
            job("", edit(i));
        }
        "open-set" => { with(|a| a.s.open = if a.s.open == rest { String::new() } else { rest.into() }); render() }
        "search" => {
            // a search is over all of them
            if with(|a| std::mem::take(&mut a.s.only_changed)) { if let Some(e) = el("only-changed") { let _ = e.set_attribute("aria-pressed", "false"); } }
            with(|a| a.s.search = value.into());
            settings_only()
        }
        "only-changed" => { with(|a| { a.s.only_changed = !a.s.only_changed; a.s.search.clear(); a.s.open.clear() }); top_of_settings() }
        "show-changed" => {
            // Intermediate when it has all of them, else Pro
            let all = with(|a| a.s.changes("printer").is_empty() && ["print", "filament"].iter().all(|k| a.s.changes(k).iter().all(|c| middle::GROUPS.iter().flat_map(|g| g.defs).any(|d| d.keys_on(a.s.bed()).contains(&c.as_str()) || middle::holds(d.key()).is_some_and(|h| h.0 == c)))));
            with(|a| { a.s.choice.mode = if all { "middle" } else { "pro" }.into(); a.s.search.clear(); a.s.open.clear(); a.s.only_changed = true; a.s.parts_shown = false; });
            remember();
            if all { render() } else { job("", need_pro()) }
        }
        "all-back" => dialog(Some(Dialog::AllBack)),
        "all-back-yes" => { dialog(None); with(|a| a.s.only_changed = false); job("Back to the presets", async { crate::strengths::forget().await?; for kind in ["printer", "filament", "print"] { call("presets.discard", json!({"type": kind})).await?; } refresh().await }) }
        "set" => if let Some(d) = middle::def(rest) {
            if d.kind == What::Switch { return put_def(d, if value == "true" { 1. } else { 0. }) }
            let v = value.trim().replace(',', ".").trim_end_matches(d.unit).trim().parse::<f64>().ok().filter(|v| (d.from..=d.to).contains(v));
            match v { Some(v) => put_def(d, v), None => not_taken(value, d.name, &format!("a number from {} to {} {}", middle::fixed(d.from, d.decimals), middle::fixed(d.to, d.decimals), d.unit)) }
        },
        "pick-set" => if let Some((d, i)) = rest.split_once(':').and_then(|(k, i)| Some((middle::def(k)?, num(i)))) { put_def(d, i as f64) },
        "drag" => if let (Some(d), Ok(v)) = (middle::def(rest), value.parse()) { with(|a| a.held = false); put_def(d, v) },
        "back" => if let Some(d) = middle::def(rest) {
            job("", async move {
                let mut keys = with(|a| d.keys_on(a.s.bed()));
                keys.extend(middle::holds(d.key()).map(|h| h.0));
                // the maker's values, as the button says; a preset without a maker has only what was saved
                if with(|a| a.s.scope.is_some()) { for k in keys { own_reset(k).await?; } return refresh().await }
                for k in keys { if call("config.reset", json!({"type": d.home, "key": k, "to": "system"})).await.is_err() { call("config.reset", json!({"type": d.home, "key": k, "to": "saved"})).await?; } }
                refresh().await
            })
        },
        "raw" | "use" => if let Some((t, i, r)) = raw(rest) {
            if verb == "use" { let v = if value == "true" && !r.instead.is_empty() { r.instead.clone() } else if value == "true" { with(|a| a.s.schema[&r.key]["default"].as_str().map(str::to_string)).filter(|v| v != "nil").unwrap_or_else(|| usual(&r)) } else { "nil".into() }; return put_raw(t, r, v) }
            let limit = |k: &str| with(|a| a.s.schema[&r.key][k].as_f64()).filter(|v| v.abs() < 1e6);
            let (from, to) = (limit("min"), limit("max"));
            let v = settings::typed(&r, value);
            let inside = r.kind != settings::Kind::Number || v.as_deref().is_some_and(|v| v.ends_with('%') && r.unit != "%" || v.trim_end_matches('%').parse::<f64>().is_ok_and(|v| from.is_none_or(|f| v >= f) && to.is_none_or(|t| v <= t)));
            match v.filter(|_| inside) {
                Some(v) => { let _ = i; put_raw(t, r, v) }
                None => { let n = |v: f64| words::number(v, 3); not_taken(value, &r.name, &match (from, to) { (Some(f), Some(t)) => format!("a number from {} to {} {}", n(f), n(t), r.unit), (Some(f), None) => format!("a number of at least {} {}", n(f), r.unit), (None, Some(t)) => format!("a number up to {} {}", n(t), r.unit), _ => "a number".into() }) }
            }
        },
        "raw-back" => if let Some((t, _, r)) = raw(rest) { job("", async move { if with(|a| a.s.scope.is_some()) { own_reset(&r.key).await?; return refresh().await } let key = if r.index >= 0 { format!("{}#{}", r.key, r.index) } else { r.key }; call("config.reset", json!({"type": t, "key": key, "to": "saved"})).await?; refresh().await }) },
        "code" => if let Some((t, i, _)) = raw(rest) { with(|a| a.s.holders = Default::default()); dialog(Some(Dialog::Code(t, i))) },
        "code-save" => if let (Some((t, _, r)), Some(e)) = (raw(rest), el("query")) { let v = e.unchecked_into::<web_sys::HtmlTextAreaElement>().value(); dialog(None); put_raw(t, r, v) },
        "preset" => { if lost(&["print"], what, value) { return } use_preset(rest, value.into(), vec![]) }
        "changes-take" => if let Some((_, w, v)) = changes() { let l = with(|a| a.s.choice.carry(Along::Preset)); if w.starts_with("preset") { use_preset("print", v, l) } },
        "changes-drop" => if let Some((kind, w, v)) = changes() { job("", async move { if kind == "print" { crate::strengths::forget().await?; } call("presets.discard", json!({"type": kind})).await?; refresh().await?; act(&w, &v, &doc().document_element().unwrap()); Ok(()) }) },
        "changes-save" => if let Some((kind, ..)) = changes() { act(&format!("save-preset:{kind}"), "", from) },
        "save-preset" => {
            let kind = rest.to_string();
            job("", async move {
                let n = call("presets.suggest_name", json!({"type": kind})).await?.as_str().unwrap_or("").to_string();
                let said = call("presets.validate_name", json!({"type": kind, "name": n})).await?;
                dialog(Some(Dialog::Save(kind)));
                with(|a| a.s.name = (n, said["level"].as_str().unwrap_or("").into(), said["info"].as_str().unwrap_or("").into()));
                Ok(())
            })
        }
        "preset-name" => {
            let Some(Dialog::Save(kind)) = with(|a| a.s.dialog.clone()) else { return };
            let n = value.trim().to_string();
            with(|a| a.s.name.0 = n.clone());
            spawn_local(async move {
                let said = call("presets.validate_name", json!({"type": kind, "name": n})).await.unwrap_or(Value::Null);
                // only the answer about what stands there now counts
                if with(|a| a.s.name.0 == n) { with(|a| { a.s.name.1 = said["level"].as_str().unwrap_or("").into(); a.s.name.2 = said["info"].as_str().unwrap_or("").into(); }); hits(); }
            });
        }
        "preset-save" => {
            let Some(Dialog::Save(kind)) = with(|a| a.s.dialog.clone()) else { return };
            let n = with(|a| a.s.name.0.trim().to_string());
            if n.is_empty() { return }
            job("Saving the preset", async move {
                if !with(|a| matches!(a.s.dialog, Some(Dialog::Save(_)))) { return Ok(()) }   // pressed twice
                // Enter can be faster than the answer about the last letter
                let said = call("presets.validate_name", json!({"type": kind, "name": n})).await?;
                if said["level"] == "error" { with(|a| { a.s.name.1 = "error".into(); a.s.name.2 = said["info"].as_str().unwrap_or("").into(); }); hits(); return Ok(()) }
                dialog(None);
                call("presets.save", json!({"type": kind, "name": n})).await?;
                let kept = keep_presets().await?;
                refresh().await?;
                with_note(if kept { Notice::new(Tone::Info, "Saved as a preset", format!("{n} is kept in this browser. Under \u{201c}My presets\u{201d} it can be saved as a file."), &[]) }
                    else { Notice::new(Tone::Warn, "Saved until the page is closed", format!("This browser does not let the page keep {n}. Save it as a file to have it again."), &[("own-presets", "My presets")]) });
                Ok(())
            })
        }
        "own-presets" => job("", async { keep_presets().await?; dialog(Some(Dialog::Own)); Ok(()) }),
        "own-open" => if let Some(i) = el("presets") { i.unchecked_into::<HtmlElement>().click() },
        "own-use" => if let Some((kind, name, _)) = own(rest) {
            if kind == "print" { if lost(&["print"], &format!("preset:{kind}"), &name) { return } } else if lost(&[&kind], what, value) { return }
            dialog(None);
            use_preset(&kind, name, vec![]);
        },
        "own-file" => if let Some((_, name, path)) = own(rest) { job("Writing the file", async move { let data = ask(vec![("type", "read".into()), ("path", format!("{USER}/{path}").into())], None).await?; download(&data, &format!("{name}.json"))?; Ok(()) }) },
        "own-del" => if let Some((kind, name, _)) = own(rest) { dialog(None); job("Deleting the preset", delete_preset(kind, name)) },
        "open" => if let Some(i) = el("file") { i.unchecked_into::<HtmlElement>().click() },
        "slice" => slice_this(),
        "slice-all" => { with(|a| a.all = true); slice() }
        "save" => if with(|a| a.s.sliced()) { save(Save::Print) },
        "save-all" => save(Save::All),
        "save-project" => save(Save::Project),
        "stop" => if with(|a| a.kind == "mt") { { with(|a| a.s.stopping = true); render(); spawn_local(async { let _ = call("slice.cancel", json!({})).await; }) } } else { restart() },
        "printer" => dialog(Some(Dialog::Printer)),
        "printer-fold" => { with(|a| a.s.choice.machine_open = !a.s.choice.machine_open); remember(); render() }
        "about" => dialog(Some(Dialog::About)),
        "keys" => crate::keys::act(rest),
        // the window that measures has nothing else to show: the page itself comes instead
        "close" if crate::speed::measuring() => { let _ = window().location().set_href("./"); }
        "close" => {
            if matches!(with(|a| a.s.dialog.clone()), Some(Dialog::Extra(k, _)) if k == "shape" || k == "mix") { answer(json!({"ok": false})); }
            if let Some(Dialog::Extra(k, v)) = with(|a| a.s.dialog.clone()) { if k == "apart" { crate::apart::closed(&v) } else { crate::texture::run::closed(&k) } }
            match with(|a| a.s.dialog.clone()) { Some(Dialog::Arrived(_)) => with(|a| { a.arrived.remove(0); }), Some(Dialog::Quick) => with(|a| a.s.quick = None), Some(Dialog::Zip(..)) => with(|a| a.zip = None), _ => {} }
            dialog(None);
            spawn_local(async { sleep(0).await; if with(|a| a.s.busy.is_none()) { next_arrival() } });
        }
        "answer" => { let id = rest.parse::<i64>().unwrap_or(0); dialog(None); answer(json!({"id": id})) }
        // closed without an answer: it stays as it is, and is not asked again
        "close-note" => { with(|a| { if num(rest) < a.s.notices.len() { let n = a.s.notices.remove(num(rest)); if n.fixes.iter().any(|f| f.0.starts_with("nozzle-use:")) { a.s.choice.nozzle_sure = true; } } }); remember(); render() }
        "query" => { with(|a| a.s.query = value.into()); hits() }
        "maker" => {
            with(|a| a.s.query = rest.into());
            if let Some(q) = el("query") { q.unchecked_into::<HtmlInputElement>().set_value(rest); }
            hits();
        }
        "to-objects" => { with(|a| a.s.shelf.objects = false); show_tab(Tab::Models); act("fold:objects", "", from); if let Some(e) = el("models") { e.set_scroll_top(0); } }
        "take" => {
            let (b, m) = rest.split_once(':').map(|(b, m)| (num(b), num(m))).unwrap_or_default();
            let Some((brand, model, nozzle)) = with(|a| a.s.brands.get(b).and_then(|x| x.models.get(m).map(|y| (x.id.clone(), y.0.clone(), y.1.first().cloned().unwrap_or_default())))) else { return };
            if lost(&["printer", "filament", "print"], what, value) { return }
            dialog(None);
            with(|a| { a.s.choice.nozzle_sure = true; a.s.notices.retain(|n| !n.fixes.iter().any(|f| f.0.starts_with("nozzle-use:"))) });
            if with(|a| a.s.phase == Phase::Starting) { with(|a| { let c = &mut a.s.choice; (c.brand, c.model, c.nozzle) = (brand, model, nozzle); }); remember(); return render() }
            job(&format!("Setting up {model}"), set_printer(brand, model, nozzle, None, Along::Nozzle));
        }
        "nozzle-use" => {
            if with(|a| a.s.choice.nozzle != rest) && lost(&["printer"], what, value) { return }
            let c = with(|a| { a.s.notices.retain(|n| !n.fixes.iter().any(|f| f.0.starts_with("nozzle-use:"))); a.s.choice.nozzle_sure = true; a.s.choice.clone() });
            remember();
            if c.nozzle == rest { return render() }
            job("Changing the nozzle", set_printer(c.brand.clone(), c.model.clone(), rest.into(), Some(c), Along::Nozzle))
        }
        "nozzle" if value == "+" => { with(|a| a.anew = true); render(); crate::own_plate::act("another", "") }
        "nozzle" => { with(|a| { a.s.choice.nozzle_sure = true; a.s.notices.retain(|n| !n.fixes.iter().any(|f| f.0.starts_with("nozzle-use:"))) }); if lost(&["printer"], what, value) { return } let c = with(|a| a.s.choice.clone()); job("Changing the nozzle", set_printer(c.brand.clone(), c.model.clone(), value.into(), Some(c), Along::Nozzle)) }
        "plate" => { let v: i64 = value.parse().unwrap_or(0); job("Changing the plate", async move { call("plate.select", json!({"plate": v})).await?; refresh().await?; look(json!({"do": "zoom_to", "name": "plate"})); Ok(()) }) }
        "bed" => { let v: i64 = value.parse().unwrap_or(0); job("Changing the plate", async move { call("presets.bed_type", json!({"value": v})).await?; refresh().await }) }
        "material" => {
            let i = num(rest);
            job("Looking up materials", async move {
                let (on, more) = materials().await?;
                with(|a| { a.s.materials = Value::Array(on); a.s.more = Value::Array(more); a.s.brand_open.clear(); a.s.busy = None });
                dialog(Some(Dialog::Material(i)));
                Ok(())
            })
        }
        "brand" => {
            with(|a| a.s.brand_open = if from.get_attribute("aria-expanded").as_deref() == Some("true") { "-".into() } else { rest.into() });
            let (id, top) = (from.id(), el("hits").map_or(0, |e| e.scroll_top()));
            hits();
            if let Some(e) = el("hits") { e.set_scroll_top(top); }
            if let Some(e) = el(&id) { let _ = e.unchecked_into::<HtmlElement>().focus(); }
        }
        "take-material" => {
            let (i, name) = match rest.split_once(':') { Some((i, n)) => (num(i), n.to_string()), None => { let Some(Dialog::Material(i)) = with(|a| a.s.dialog.clone()) else { return }; (i, from.get_attribute("data-name").unwrap_or_default()) } };
            if lost(&["filament"], &format!("take-material:{i}:{name}"), "") { return }
            dialog(None);
            job("Changing the material", async move { crate::strengths::select(json!({"type": "filament", "slot": i, "name": name})).await?; if with(|a| a.s.conf["filament"]["preset"] != name.as_str()) { with(|a| a.s.choice.edit = i); } refresh().await })
        }
        "color" => { let (i, c) = (num(rest), value.to_uppercase()); job("Changing the color", async move { call("presets.filament_color", json!({"slot": i, "color": c})).await?; refresh().await }) }
        "slot-add" => job("Adding a color", async { call("filaments.add", json!({})).await?; refresh().await }),
        "slot-remove" => { let i = num(rest); job("Removing the material", async move { call("filaments.delete", json!({"index": i})).await?; refresh().await }) }
        "part-slot" => { let (i, v, e) = (num(rest.split(':').next().unwrap_or("")), rest.split(':').nth(1).and_then(|v| v.parse::<i64>().ok()).unwrap_or(-1), num(value)); job("Changing the material", async move { call("object.extruder", json!({"obj": i, "vol": v, "extruder": e})).await?; refresh().await }) }
        "remove" => { let i = num(rest); job("Removing it", async move { call("selection.set", json!({"items": [{"obj": i, "inst": -1, "vol": -1}]})).await?; call("selection.delete", json!({})).await?; with(|a| if i < a.files.len() { a.files.remove(i); }); retool().await?; refresh().await }) }
        "quality" => { let id = rest.to_string(); job("Changing the quality", async move { with(|a| a.s.remember_step("Quality")); set_quality(&id).await }) }
        "easy-fix" if rest == "supports:on" => act("supports:on", "", from), "easy-fix" if rest == "arrange" => act("arrange", "", from), "easy-fix" if rest.starts_with("check-set:") => act(rest, "", from),
        "colors" => crate::colors_box::done(rest, value),
        v if v.starts_with("easy-") => crate::easy_box::act(v, rest),
        "strength" => crate::strengths::press(json!({"strength": rest}), false),
        "extra" => crate::strengths::press(json!({"extra": rest, "on": value == "true"}), false),
        "come" => crate::strengths::way(rest),
        "strengths-open" => { with(|a| { a.s.strengths.open = !a.s.strengths.open; a.s.strengths.wrong = None; }); render() }
        "strengths-turn" | "strengths-line" => { let i = num(rest); let l = with(|a| a.s.told()["lines"][i].clone()); crate::strengths::press(json!({"line": l["key"], "of": l["of"], "i": i, "to": if verb == "strengths-line" { value } else if value == "true" { "on" } else { "off" }}), false) }
        "strengths-find" => { let i = num(rest); with(|a| crate::strengths::find(&mut a.s, i)); remember(); if with(|a| a.s.mode() == Mode::Pro) { job("", need_pro()) } else { top_of_settings() } }
        "strengths-replace" => if let Some(Dialog::Replace(act)) = with(|a| a.s.dialog.clone()) { dialog(None); crate::strengths::press(serde_json::from_str(&act).unwrap_or(Value::Null), true) },
        "supports-slice" => {
            show_tab(Tab::Prepare);
            job("Turning on the supports", set_supports(true));
            slice_this();
        }
        // the setting that helps against what the check of the print file found
        "check-set" => if let Some((k, v)) = rest.split_once(':') {
            let (k, v) = (k.to_string(), v.to_string());
            show_tab(Tab::Prepare);
            job("", async move { call("config.set", json!({"type": "print", "key": k, "value": v})).await?; refresh().await });
            slice_this();
        },
        "supports" => { let yes = rest == "on" || value == "true"; job("Changing the supports", async move { with(|a| a.s.remember_step("Supports")); set_supports(yes).await }) }
        "laydown" => job("Laying it flat", async { call("orient", json!({"plate": plate()})).await?; call("arrange", json!({"plate": plate()})).await?; refresh().await }),
        // the button over the plate asks for the choices; "Arrange" in a warning does it at once, as in the app
        "arrange" if from.id() == "tool-arrange" && with(|a| a.s.guide.is_none() && crate::arrange_box::asks(&a.s)) => crate::arrange_box::run::open(),
        "arrange" => job("Arranging", async { call("arrange", json!({"plate": plate()})).await?; crate::stock_box::spare().await?; refresh().await }),
        "turn" => { let axis = if rest == "x" { 0 } else { 2 }; job("Turning", async move { for i in chosen() { turn(i, axis).await?; } refresh().await }) }
        "copy" => job("Copying", async { let l: Vec<Value> = chosen().into_iter().map(|i| json!({"obj": i, "inst": -1, "vol": -1})).collect(); call("selection.set", json!({"items": l})).await?; call("objects.clone", json!({"copies": 1})).await?; call("arrange", json!({"plate": plate()})).await?; refresh().await }),
        "size" => dialog(Some(Dialog::Size)),
        "resize" => if let Some(v) = words::percent(rest) { dialog(None); job("Changing the size", async move { for i in chosen() { scale(i, v).await?; } refresh().await }) },
        "pick" => { let i = num(rest) as i64; select(if with(|a| a.s.chosen(i as usize) && !a.many) { None } else { Some(i) }) }
        "shrink" => { let (i, v) = rest.split_once(':').map(|(a, b)| (num(a), b.parse::<f64>().unwrap_or(100.))).unwrap_or_default(); job("Changing the size", async move { scale(i, v).await?; call("arrange", json!({"plate": plate()})).await?; refresh().await }) }
        "line" => {
            // the list answers at once, the picture as soon as it can
            let id = rest.parse::<i64>().unwrap_or(0);
            with(|a| if let Some(r) = a.s.preview["roles"].as_array_mut().and_then(|l| l.iter_mut().find(|r| r["role"] == id)) { r["visible"] = json!(r["visible"] == false); });
            render();
            look(json!({"do": "preview_set", "set": {"toggle_role": id}}))
        }
        "view-type" => look(json!({"do": "preview_set", "set": {"view_type": num(value)}})),
        "mark" => {
            let id = rest.parse::<i64>().unwrap_or(0);
            with(|a| if let Some(r) = a.s.preview["options"].as_array_mut().and_then(|l| l.iter_mut().find(|r| r["option"] == id)) { r["visible"] = json!(r["visible"] != true); });
            render();
            look(json!({"do": "preview_set", "set": {"toggle_option": id}}))
        }
        "move" => {
            with(|a| if a.s.preview["view_range"].is_array() { a.s.preview["view_range"][1] = json!(num(value)); });
            let from = with(|a| a.s.preview["full_range"][0].clone());
            look(json!({"do": "preview_set", "set": {"view_range": [from, num(value)]}}));
            draw_moves(with(|a| view::moves(&a.s)));
            render_soon(SLIDING);
        }
        "show" => look(json!({"do": "preview_set", "set": {"view_type": if rest == "materials" { view::BY_MATERIAL } else { view::BY_LINE }}})),
        "layer" | "low" => {
            // the label follows the hand, the picture follows as fast as it can; neither end passes the other
            let v = num(value);
            let range = with(|a| {
                let r = &mut a.s.preview["layer_range"];
                if !r.is_array() { return json!([0, v]) }
                let (low, top) = (r[0].as_u64().unwrap_or(0) as usize, r[1].as_u64().unwrap_or(0) as usize);
                *r = if verb == "layer" { json!([low.min(v), v]) } else { json!([v, top.max(v)]) };
                r.clone()
            });
            look(json!({"do": "preview_set", "set": {"layer_range": range}}));
            area("layer-text", with(|a| view::layer_text(&a.s).0));
            render_soon(SLIDING);
        }
        "unit" => { with(|a| { a.s.choice.inches = Some(rest == "in"); a.anew = true; a.anew_tool = true; }); remember(); render(); making::units_changed(); if with(|a| a.s.dialog.is_some()) { with(|a| a.shown.remove("dialog")); render() } }
        "look" => crate::look_box::acted(rest, value),
        "look-live" => crate::look_box::live(rest, value, true),
        "shaded" => { with(|a| { a.s.choice.shade = rest.into(); a.s.look.night = None; }); recolor() }
        "lighter" => { with(|a| a.s.choice.lighter = value.parse().unwrap_or(0)); remember(); lighter(); render() }
        _ => {}
    }
}

/// The browser's own dialog, right at the folder of the downloads where it can do that.
fn open_download() {
    let w = window();
    let Ok(f) = get(&w, "showOpenFilePicker").dyn_into::<Function>() else { return pick_file() };
    let kinds = json!([{"description": "Models", "accept": {"model/stl": [".stl"], "model/3mf": [".3mf"], "model/obj": [".obj"], "application/x-amf": [".amf"], "application/zip": [".zip"]}}]);
    let Some(p) = f.call1(&w, &js(&json!({"startIn": "downloads", "multiple": true, "types": kinds}))).ok().and_then(|p| p.dyn_into::<Promise>().ok()) else { return pick_file() };
    spawn_local(async move {
        match JsFuture::from(p).await {
            Ok(l) => arrive(files_of(&l.unchecked_into()).await, String::new()),
            // closed without a choice
            Err(e) if text(&e, "name") == "AbortError" => {}
            Err(_) => pick_file(),
        }
    });
}
fn pick_file() {
    if let Some(i) = el("download") { i.unchecked_into::<HtmlElement>().click() }
}
/// the files behind what the browser calls handles
async fn files_of(l: &Array) -> Vec<File> {
    let mut out = vec![];
    for h in l.iter() {
        let p = get(&h, "getFile").dyn_into::<Function>().ok().and_then(|f| f.call0(&h).ok()).and_then(|p| p.dyn_into::<Promise>().ok());
        if let Some(p) = p { if let Ok(f) = JsFuture::from(p).await { out.push(f.unchecked_into()); } }
    }
    out
}

/// A row of Pro by its place: "print:12".
fn raw(at: &str) -> Option<(String, usize, settings::Row)> {
    let (t, i) = at.split_once(':')?;
    let i = i.parse::<usize>().ok()?;
    let r = with(|a| a.s.rows(t)).into_iter().nth(i)?;
    Some((t.to_string(), i, r))
}
/// what a material gets when it shall have a value of its own and the engine has no usual one
fn usual(r: &settings::Row) -> String {
    match r.kind { settings::Kind::Choice => r.options.first().map(|o| o.1.clone()).unwrap_or_default(), _ => "0".into() }
}
fn put_raw(kind: String, r: settings::Row, v: String) {
    if settings::same(&v, &r.value) && r.none != Some(true) { with(|a| a.anew = true); return render() }
    job("", async move {
        if with(|a| a.s.scope.is_some()) { own_put(&r.key, json!(v), r.index).await?; return refresh().await }
        let mut q = json!({"type": kind, "key": r.key, "value": v});
        if r.index >= 0 { q["index"] = json!(r.index); }
        call("config.set", q).await?;
        refresh().await
    })
}
fn put_def(d: &'static Def, v: f64) {
    if d.key() == "curr_bed_type" {
        let Some(t) = with(|a| panel::option(&a.s, d, v as usize)).and_then(|t| t.parse::<i64>().ok()) else { return };
        return job("", async move { call("presets.bed_type", json!({"value": t})).await?; refresh().await })
    }
    job("", async move {
        let t = d.write(v);
        for k in with(|a| d.keys_on(a.s.bed())) { put(d.home, k, &t).await?; }
        if let Some((k, v)) = middle::holds(d.key()) { put(d.home, k, v).await?; }
        refresh().await
    })
}
pub(crate) fn not_taken(value: &str, name: &str, wants: &str) {
    with(|a| { a.anew = true; a.anew_tool = true; });
    with_note(Notice::new(Tone::Warn, &format!("{name}: not taken over"), format!("\u{201c}{}\u{201d} does not fit. It takes {}.", value.trim(), wants.trim()), &[]));
}
/// While a slider is held: its pictures and its number follow, the engine hears of it at the end.
fn drag(key: &str, value: &str) {
    let (Some(d), Ok(v)) = (middle::def(key), value.parse::<f64>()) else { return };
    let (small, big, text, at) = with(|a| { a.held = true; panel::draft(&a.s, d, v) });
    if let Some(e) = el(&format!("pic-{key}")) { e.set_inner_html(&small); }
    if let Some(e) = el(&format!("big-{key}")) { e.set_inner_html(&big); }
    if let Some(e) = el(&format!("now-{key}")) { e.unchecked_into::<HtmlInputElement>().set_value(&text); }
    if let Some(e) = el(&format!("scale-{key}")) { let _ = e.set_attribute("style", &format!("--at:{at:.2}")); }
    if let Some(e) = el(&format!("drag-{key}")) { let _ = e.set_attribute("aria-valuetext", format!("{text} {}", d.unit).trim()); }
}
/// What stands in a field, a list or a text.
fn words_of(x: &Element) -> String {
    if let Some(i) = x.dyn_ref::<HtmlInputElement>() { return i.value() }
    if let Some(s) = x.dyn_ref::<HtmlSelectElement>() { return s.value() }
    get(x, "value").as_string().unwrap_or_default()
}
/// A slider in the box of a tool: its number follows the hand, and so does the cut.
fn slide(x: &Element, value: &str) {
    if x.get_attribute("data-do").is_some_and(|d| d.starts_with("x:")) { return }
    let (v, unit) = (value.parse().unwrap_or(0.), with(|a| a.s.unit()));
    if x.has_attribute("data-length") { if let Some(e) = el(&format!("{}-text", x.id())) { e.set_text_content(Some(&units::said(v, unit, 2))); } }
    else if let Some(e) = el(&format!("{}-text", x.id())) { let t = e.text_content().unwrap_or_default(); let unit = t.split_once(' ').map_or("", |t| t.1); e.set_text_content(Some(&format!("{} {unit}", words::number(value.parse().unwrap_or(0.), 2)))); }
    if x.id() != "cut-z" { return }
    if let Some(e) = el("cut-z-now") { e.unchecked_into::<HtmlInputElement>().set_value(&with(|a| crate::tools::length(&a.s, v))); }
    if with(|a| { a.cut_next = value.parse().ok(); std::mem::replace(&mut a.cutting, true) }) { return }
    spawn_local(async {
        // only the last height counts, however fast the hand is
        while let Some(z) = with(|a| a.cut_next.take()) { let _ = call("gizmo.cut_set", json!({"z": z})).await; look(json!({"do": "redraw"})); }
        with(|a| a.cutting = false);
    });
}
fn top_of_settings() {
    render();
    // the list starts below what stays at the top
    if let (Some(side), Some(list), Some(bar)) = (el("side"), el("settings"), doc().query_selector(".process").ok().flatten()) {
        let (s, l, b) = (side.get_bounding_client_rect(), list.get_bounding_client_rect(), bar.get_bounding_client_rect());
        let above = l.top() - s.top() - b.height();
        if above < 0. { side.set_scroll_top(side.scroll_top() + above as i32); }
    }
}
/// Only the list below the search is drawn: the field itself stays, so that typing with any keyboard goes on.
fn settings_only() {
    if let (Some(e), h) = (el("settings"), with(|a| panel::list(&a.s))) { e.set_inner_html(&h); }
    let h = with(|a| view::side(&a.s));
    with(|a| a.shown.insert("side", h));
}

// ---- presets of the person's own -----------------------------------------------------------------------------------------------------

/// where the engine keeps them
const USER: &str = "/data/user/default";

/// Would this lose changed settings? Then it asks first, and says true. In the easy mode only what Easy does not set counts.
/// What was changed by hand: the values of a strength come back with the next preset, so nobody is asked about them.
fn by_hand(a: &App, kind: &str) -> Vec<String> { let mine = a.s.of_strength(); a.s.changes(kind).into_iter().filter(|k| !mine.contains(k)).collect() }
pub(crate) fn lost(kinds: &[&str], what: &str, value: &str) -> bool {
    let hit = with(|a| kinds.iter().find(|k| if **k == "print" { by_hand(a, "print").iter().any(|c| !crate::state::EASY_KEYS.contains(&c.as_str())) || (a.s.mode() != Mode::Easy && !by_hand(a, "print").is_empty()) } else { !a.s.changes(k).is_empty() }).map(|k| k.to_string()));
    let Some(kind) = hit else { return false };
    with(|a| a.anew = true);
    dialog(Some(Dialog::Changes(kind, what.into(), value.into())));
    true
}
fn changes() -> Option<(String, String, String)> {
    let Some(Dialog::Changes(k, w, v)) = with(|a| a.s.dialog.clone()) else { return None };
    dialog(None);
    Some((k, w, v))
}
fn use_preset(kind: &str, name: String, along: Vec<(String, String, Value)>) {
    let (kind, slot) = (kind.to_string(), with(|a| a.s.choice.edit));
    job("Changing the preset", async move {
        let mut q = json!({"type": kind, "name": name, "force": true});
        if kind == "filament" { q["slot"] = json!(slot); }
        crate::strengths::select(q).await?;
        refresh().await?;
        put_on(along).await
    })
}
/// (kind, name, path below USER) of one in the list
fn own(at: &str) -> Option<(String, String, String)> {
    let i = at.parse::<usize>().ok()?;
    with(|a| { let p = &a.s.own[i]; Some((p["kind"].as_str()?.into(), p["name"].as_str()?.into(), p["path"].as_str()?.into())) })
}
/// Copies the engine's files of them into the browser's storage, and makes the list. Says whether the browser took them: some let a page keep
/// nothing, and there is a limit of about 5 MB.
pub(crate) async fn keep_presets() -> Result<bool, String> {
    let t = ask(vec![("type", "tree".into()), ("root", USER.into())], None).await?;
    let files: Value = serde_json::from_str(&js_sys::JSON::stringify(&t).ok().and_then(|t| t.as_string()).unwrap_or_default()).unwrap_or(json!({}));
    let mut l = settings::own(&files);
    for kind in KINDS {
        if !l.iter().any(|p| p["kind"] == kind) { continue }
        let fit = call("presets.list", json!({"type": kind})).await?;
        for p in l.iter_mut().filter(|p| p["kind"] == kind) { p["fits"] = json!(fit.as_array().is_some_and(|f| f.iter().any(|f| f["name"] == p["name"]))); }
    }
    with(|a| a.s.own = Value::Array(l));
    if came() { return Ok(false) }
    Ok(window().local_storage().ok().flatten().is_some_and(|s| s.set_item(PRESETS, &files.to_string()).is_ok()))
}
/// The engine deletes the preset that is in use. Another one is taken for that moment, then everything is put on again.
async fn delete_preset(kind: String, name: String) -> Result<(), String> {
    let c = with(|a| a.s.choice.clone());
    let used = with(|a| a.s.conf[&kind]["preset"] == name.as_str());
    if !used { crate::strengths::select(json!({"type": kind, "name": name, "force": true})).await?; }
    call("presets.delete", json!({"type": kind})).await?;
    if !used { set_printer(c.brand.clone(), c.model.clone(), c.nozzle.clone(), Some(c), Along::All).await?; }
    keep_presets().await?;
    refresh().await?;
    with_note(Notice::new(Tone::Info, "Deleted", name, &[]));
    Ok(())
}
/// Opens a tool, or closes the one that is open.
fn open_tool(name: &str) {
    let name = if with(|a| a.s.tool == name) { String::new() } else { name.to_string() };
    with(|a| { a.s.tool = name.clone(); a.s.info = Value::Null; a.s.heights_by_hand = None; });
    if !name.is_empty() && !crate::extra::free(&name) && with(|a| a.s.parts().is_empty()) { with(|a| a.s.tool.clear()); return }
    if name == crate::inside::TOOL { crate::inside::run::open(); }
    job("", async move {
        // measuring from one part to another needs both; the page has no way to choose two, so all of this plate are chosen
        if matches!(name.as_str(), "Measure" | "Assemble") {
            let items: Vec<Value> = with(|a| (0..a.s.parts().len()).filter(|&i| a.s.here(&a.s.parts()[i])).map(|i| json!({"obj": i, "inst": -1, "vol": -1})).collect());
            if items.len() > 1 { call("selection.set", json!({"items": items})).await?; }
        }
        // a tool is for something: the only part there is, or the first one here
        if !name.is_empty() && !crate::extra::free(&name) && with(|a| !(0..a.s.parts().len()).any(|i| a.s.chosen(i))) {
            let i = with(|a| a.s.parts().iter().position(|p| a.s.here(p)).unwrap_or(0));
            call("selection.set", json!({"items": [{"obj": i, "inst": -1, "vol": -1}]})).await?;
        } else if crate::tools::painting(&name) || name == "Cut" || name == crate::heights::TOOL {
            // these are for one part
            let i = chosen()[0];
            if chosen().len() > 1 { call("selection.set", json!({"items": [{"obj": i, "inst": -1, "vol": -1}]})).await?; }
        }
        retool().await?;
        refresh().await
    })
}
fn close_tool() {
    if with(|a| std::mem::take(&mut a.s.tool)).is_empty() { return }
    with(|a| a.s.info = Value::Null);
    spawn_local(async { let _ = call("gizmo.set", json!({"name": ""})).await; look(json!({"do": "redraw"})); });
}
/// Tells the engine which tool is open: again when something else was chosen, because it works on what is chosen then.
pub(crate) async fn retool_open() -> Result<(), String> {
    if with(|a| a.s.tool.is_empty()) { Ok(()) } else { retool().await }
}
async fn retool() -> Result<(), String> {
    let (t, brush, open) = with(|a| (a.s.tool.clone(), a.s.info["paint"]["tool"].clone(), !a.s.info.is_null()));
    // opening these again would write or draw once more on what is chosen now
    if open && matches!(t.as_str(), "Text shape" | "SVG") { return Ok(()) }
    crate::extra::run::ready_for(&t).await?;
    call("gizmo.set", json!({"name": if t == "Mirror" || t == crate::inside::TOOL { "" } else if t == crate::colors_box::TOOL { "Color painting" } else { &t }})).await?;
    // it begins with the plain brush each time
    if crate::tools::painting(&t) && brush.is_string() { call("paint.set", json!({"tool": brush})).await?; }
    Ok(())
}
/// What the box of the tool shows.
pub(crate) async fn tool_info() -> Result<(), String> {
    let t = with(|a| a.s.tool.clone());
    let i = match t.as_str() {
        "Move" | "Rotate" | "Scale" => json!({"world": call("gizmo.info", json!({"coords": "world"})).await?, "own": call("gizmo.info", json!({"coords": "object"})).await?}),
        "Cut" => json!({"cut": call("gizmo.cut_info", json!({})).await?}),
        crate::heights::TOOL => crate::heights::info().await?,
        crate::inside::TOOL | crate::colors_box::TOOL => Value::Null,
        crate::texture::TOOL => crate::texture::run::info().await?,
        t if crate::tools::painting(t) => json!({"paint": call("paint.state", json!({})).await?}),
        t => crate::extra::run::info(t).await?.unwrap_or_else(|| json!({})),
    };
    with(|a| if a.s.tool == t { a.s.info = i });
    look(json!({"do": "redraw"}));
    Ok(())
}

/// selects one part, or none
fn select(obj: Option<i64>) {
    // one more with Ctrl or Shift, or one less; a brush, the knife and the layers are for one part
    let many = with(|a| a.many && !crate::tools::painting(&a.s.tool) && a.s.tool != "Cut" && a.s.tool != crate::heights::TOOL);
    if many && obj.is_none() { return }
    let items: Vec<Value> = obj.into_iter().map(|i| json!({"obj": i, "inst": -1, "vol": -1})).collect();
    job("", async move {
        call("selection.set", json!({"items": items, "add": many})).await?;
        if with(|a| !a.s.tool.is_empty()) { retool().await?; tool_info().await?; }
        Ok(())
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
        a.s.scope = None;
        let files = std::mem::take(&mut a.files);
        a.kept.take().map_or(files, |f| vec![f])
    });
    spawn_local(async move { start_engine().await; open_files(files); });
}

// ---- the picture -----------------------------------------------------------------------------------------------------------------

pub(crate) fn dark() -> bool {
    match with(|a| a.s.choice.shade.clone()).as_str() {
        "dark" => true,
        "light" => false,
        "clock" => { let (a, b) = with(|a| (a.s.choice.looks.dawn, a.s.choice.looks.dusk)); !crate::look_box::light_at(js_sys::Date::new_0().get_hours(), a, b) }
        _ => window().match_media("(prefers-color-scheme: light)").ok().flatten().is_none_or(|m| !m.matches()),
    }
}
/// The colors of the page, as they were chosen.
fn colors() {
    let d = dark();
    let c = with(|a| { a.s.look.dark = d; format!("{}{}", css(&a.s.roles(d)), crate::look_box::form(&a.s.choice.look(d))) });
    let root: HtmlElement = doc().document_element().unwrap().unchecked_into();
    let _ = root.set_attribute("style", &format!("{c}color-scheme:{}", if d { "dark" } else { "light" }));
}
/// For a page beside this one (move.html): it only looks at what was chosen.
pub(crate) fn paint() {
    with(|a| a.s.choice = kept_choice());
    colors();
}
fn kept_choice() -> Choice {
    stored(KEEP).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}
pub(crate) fn recolor() {
    colors();
    remember();
    spawn_local(async { colors_to_engine().await; look(json!({"do": "redraw"})); });
    render();
}
/// Only the colors, while something is still held: the picture follows, the box stays as it is.
pub(crate) fn recolor_now() {
    colors();
    spawn_local(async { colors_to_engine().await; look(json!({"do": "redraw"})); });
}
/// The printer's own build plate: its shape, and what is printed on it. The files come when the page can be used already, and only for the brand that
/// is chosen. When they don't come the plain grid stays; the next change of a setting or the next visit tries again.
fn maker_plate() {
    let Some(brand) = with(|a| {
        let b = &a.s.choice.brand;
        let wanted = a.s.phase == Phase::Ready && a.packs.contains(b) && !a.plates.contains(b) && a.plate_comes != *b && a.s.brands.iter().any(|x| x.id == *b && x.plate > 0.);
        wanted.then(|| b.clone())
    }) else { return };
    with(|a| a.plate_comes = brand.clone());
    spawn_local(async move {
        // the labels of all plates come with the first one
        let mut came = true;
        for name in [with(|a| a.plates.is_empty()).then(|| "plates".to_string()), Some(format!("{brand}.plate"))].into_iter().flatten() { came = came && ask(vec![("type", "pack".into()), ("name", name.into())], None).await.is_ok(); }
        with(|a| { if a.plate_comes == brand { a.plate_comes.clear(); } if came { a.plates.push(brand); } });
        if !came { return }
        // told its colors once more, the engine looks for the files of the plate again
        colors_to_engine().await;
        look(json!({"do": "redraw"}));
        keep_offline();
    });
}
async fn colors_to_engine() {
    if with(|a| a.worker.is_none()) { return }
    let d = dark();
    let _ = call("app.set", json!({"key": "dark_color_mode", "value": if d { "1" } else { "0" }})).await;
    let _ = call("look.scene", with(|a| a.s.scene(d))).await;
}

thread_local! {
    /// A part of the page is replaced right now: the browser says "change" and "focusout" for the field that goes, as if somebody had left it. Half a number
    /// was set that way, when something else came to its end while it was typed.
    static REPLACING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
/// Replaces an area when it changed; what had the focus keeps it, also with something typed that was not taken over yet.
fn area(id: &'static str, html: String) {
    let anew = match id { "side" => with(|a| !a.held && std::mem::take(&mut a.anew)), "tool" => with(|a| std::mem::take(&mut a.anew_tool)), _ => false };
    if id == "side" && with(|a| a.held) { return }
    if !anew && with(|a| a.shown.get(id) == Some(&html)) { return }
    let Some(mut e) = el(id) else { return };
    let top = e.scroll_top();
    // of the panel mostly only the list of settings changes: the rest stays where it is
    let mut part = html.as_str();
    let was = with(|a| a.shown.get(id).cloned()).unwrap_or_default();
    if let ([a, b, c], [x, _, z]) = (&html.split(panel::LIST).collect::<Vec<_>>()[..], &was.split(panel::LIST).collect::<Vec<_>>()[..]) {
        if a == x && c == z && !anew { if let Some(l) = el("settings") { e = l; part = b; } }
    }
    let focus = doc().active_element().filter(|f| e.contains(Some(f)));
    let typed = focus.as_ref().and_then(|f| f.dyn_ref::<HtmlInputElement>()).filter(|i| ["text", "search"].contains(&i.type_().as_str()) && i.value() != i.default_value()).map(|i| (i.value(), i.selection_start().ok().flatten(), i.selection_end().ok().flatten()));
    let focus = focus.map(|f| f.id());
    // rows that were moved to the side stay where they are
    const ROWS: &str = ".tools, .rail, .chips";
    let rows = |e: &Element| -> Vec<Element> { e.query_selector_all(ROWS).map(|l| (0..l.length()).filter_map(|i| l.get(i)?.dyn_into().ok()).collect()).unwrap_or_default() };
    let moved: Vec<(String, i32)> = rows(&e).iter().map(|r| (r.class_name(), r.scroll_left())).filter(|r| r.1 > 0).collect();
    // a box that says something new stays where it was scrolled to, and so does a table in it; another box begins at its top
    let title = || el("dialog-title").and_then(|t| t.text_content());
    let inner = |q: &str| if id == "dialog" { e.query_selector(q).ok().flatten() } else { None };
    let before = (title(), [".for", ".grid"].map(|q| inner(q).map(|x| (x.scroll_left(), x.scroll_top()))));
    let sheet = e.query_selector(":popover-open").ok().flatten().map(|s| s.id());   // an open "More" stays open
    let mine = focus.as_ref().is_some_and(|f| with(|a| !f.is_empty() && a.typing == *f));
    REPLACING.set(true);
    e.set_inner_html(part);
    REPLACING.set(false);
    if id == "dialog" && before.0 == title() { for (q, at) in [".for", ".grid"].iter().zip(before.1) { if let (Some(x), Some((left, top))) = (inner(q), at) { x.set_scroll_left(left); x.set_scroll_top(top); } } }
    if let Some(s) = sheet.and_then(|s| el(&s)) { let _ = s.unchecked_into::<HtmlElement>().show_popover(); }
    if !moved.is_empty() { for r in rows(&e) { if let Some(m) = moved.iter().find(|m| m.0 == r.class_name()) { r.set_scroll_left(m.1); } } }
    if let Some(e) = el(id) { e.set_scroll_top(top); }
    with(|a| a.shown.insert(id, html));
    let Some(f) = focus.filter(|f| !f.is_empty()).and_then(|f| el(&f)) else { return };
    let o = web_sys::FocusOptions::new();
    o.set_prevent_scroll(true);
    let _ = f.unchecked_ref::<HtmlElement>().focus_with_options(&o);
    if let (Some((v, a, b)), Some(i)) = (typed.filter(|_| !anew || mine), f.dyn_ref::<HtmlInputElement>()) { i.set_value(&v); let _ = i.set_selection_range(a.unwrap_or(0), b.unwrap_or(0)); }
}

/// The browser can close the dialog by itself (Escape, Back), and only tells so a little later. What is drawn until then must not open it again, and
/// what is opened until then must not be taken for the one that was closed. So before both, this looks at the dialog itself.
fn settle() {
    let Some(d) = el("dialog") else { return };
    if d.unchecked_ref::<web_sys::HtmlDialogElement>().open() || !with(|a| std::mem::take(&mut a.modal)) { return }
    let was = with(|a| { a.shown.remove("dialog"); a.s.dialog.take() });
    match was { Some(Dialog::Arrived(_)) => with(|a| { a.arrived.remove(0); }), Some(Dialog::Quick) => with(|a| a.s.quick = None), Some(Dialog::Zip(..)) => with(|a| a.zip = None), _ => {} }
    if matches!(was, Some(Dialog::Ask(..))) { answer(json!({})); }   // the engine waits for it
    if let Some(Dialog::Extra(k, v)) = &was { if k == "apart" { crate::apart::closed(v) } else { crate::texture::run::closed(k) } }
    if matches!(&was, Some(Dialog::Extra(k, _)) if k == "shape" || k == "mix") { answer(json!({"ok": false})); }
}

/// While a slider of the preview is pulled its own number follows at once, everything else that depends on it this many ms later at most.
const SLIDING: i32 = 100;
/// Draws the page a little later, once, however often it is asked for meanwhile.
fn render_soon(ms: i32) {
    if with(|a| std::mem::replace(&mut a.soon, true)) { return }
    spawn_local(async move { sleep(ms).await; if with(|a| a.soon) { render() } });
}
/// What the engine tells of the preview. While a hand pulls a slider, the slider is where the hand is, not where the engine was a moment ago.
fn took_preview(mut v: Value) {
    with(|a| {
        if a.sliding && a.s.preview["layers"] == v["layers"] { for k in ["layer_range", "view_range"] { if a.s.preview[k].is_array() && v[k].is_array() { v[k] = a.s.preview[k].take(); } } }
        a.s.preview = v;
    });
}
fn lighter() {
    look(json!({"do": "preview_set", "set": {"light": with(|a| a.s.choice.lighter)}}));
}
/// A finger or the mouse button is down on the picture or on a slider of the preview: the engine draws light pictures as long as something moves.
fn hold(on: bool) {
    look(json!({"do": "hold", "on": on}));
}

pub(crate) fn render() {
    with(|a| a.soon = false);
    settle();
    designing::follow();
    making::follow();
    crate::texture::run::follow();
    let (head, side, over, foot, dlg, scale, label, tab, say_now, tool, moves) = with(|a| {
        let s = &a.s;
        let z = s.layer_heights().len();
        let p = s.slicing.map(|p| (p / 25.) as u32).filter(|&p| p > a.said);
        if let Some(p) = p { a.said = p; }
        let s = &a.s;
        (view::head(s), view::side(s), view::over(s), view::foot(s), view::dialog(s), if s.tab == Tab::Preview && z > 0 { Some((z - 1, s.layer(), (s.mode() != Mode::Easy).then(|| s.preview["layer_range"][0].as_u64().unwrap_or(0) as usize))) } else { None }, view::layer_text(s), s.tab, p.map(|p| format!("{} percent", p * 25)),
            crate::tools::toolbox(s), if s.tab == Tab::Preview && s.mode() != Mode::Easy { view::moves(s) } else { None })
    });
    if let Some(t) = say_now { say(&t) }
    let body: HtmlElement = doc().body().unwrap();
    let _ = body.set_attribute("data-tab", match tab { Tab::Preview => "preview", Tab::Prepare => "prepare", Tab::Models => "models", Tab::Design => "design", Tab::Make => "make" });
    // what lies below the Models page is not for the keys
    for id in ["side", "stage", "tool"] { if let Some(e) = el(id) { let _ = if tab == Tab::Models { e.set_attribute("inert", "") } else { e.remove_attribute("inert") }; } }
    area("models", with(|a| models::page(&a.s)));
    area("marks", with(|a| if a.s.tab == Tab::Design { crate::design::scene(&a.s) } else { String::new() }));
    area("guide", with(|a| crate::design::card(&a.s).unwrap_or_else(|| learn::card(&a.s))));
    let _ = body.set_attribute("data-mode", match with(|a| a.s.mode()) { Mode::Easy => "easy", Mode::Middle => "middle", Mode::Pro => "pro" });
    let _ = body.set_attribute("data-done", &with(|a| a.done).to_string());
    let _ = body.set_attribute("data-busy", if with(|a| a.s.busy.is_some()) { "1" } else { "" });
    area("head", head);
    area("side", side);
    area("over", over);
    let _ = if tool.is_empty() { body.remove_attribute("data-tool") } else { body.set_attribute("data-tool", "") };
    area("tool", tool);
    area("foot", foot);
    draw_moves(moves);
    // the box was closed: nothing more is compared
    if with(|a| a.s.tries.running && !a.s.tries.stopping && !matches!(a.s.dialog, Some(Dialog::ReadyBy | Dialog::Stock(crate::stock_box::What::Compare)))) { crate::compare_box::act("closed") }
    // nobody looks at the printer any more: the connection is let go, unless a file is on its way through it
    if with(|a| !matches!(a.s.dialog, Some(Dialog::Net | Dialog::Stock(crate::stock_box::What::Spoolman))) && !a.s.shelves.busy && a.s.net.way != To::Cable && a.s.net.link != Link::Off && !a.s.net.running()) { net_round(); net_drop(); }
    let open = !dlg.is_empty();
    area("dialog", dlg);
    if with(|a| a.s.net.camera.is_some() && a.s.dialog != Some(Dialog::Net)) { crate::camera_box::close() }
    if with(|a| a.s.net.desk.is_some() && a.s.dialog != Some(Dialog::Net)) { with(|a| a.s.net.desk = None) }
    if with(|a| a.s.net.fill.is_some() && a.s.dialog != Some(Dialog::Net)) { with(|a| a.s.net.fill = None) }
    crate::camera_box::place();
    if open && with(|a| a.s.dialog == Some(Dialog::Stock(crate::stock_box::What::Prints))) { crate::prints_box::show_pictures() }
    if let Some(d) = el("dialog") { let _ = d.set_attribute("data-box", with(|a| match &a.s.dialog { Some(Dialog::Cost) => "cost", Some(Dialog::Look) => "looks", Some(Dialog::LookOwn) => "builder", Some(Dialog::WhatFor) => "uses", Some(Dialog::ReadyBy) => "by", Some(Dialog::Table) => "table", Some(Dialog::Stock(crate::stock_box::What::Spools | crate::stock_box::What::Prints)) => "stock", Some(Dialog::Stock(crate::stock_box::What::Compare)) => "tries", _ => "" })); }
    if let Some(d) = el("dialog") {
        let d: web_sys::HtmlDialogElement = d.unchecked_into();
        if open && !d.open() { let _ = d.show_modal(); with(|a| a.modal = true); if let Some(q) = el("query").or_else(|| doc().query_selector("#dialog .for .main").ok().flatten()) { let _ = q.unchecked_into::<HtmlElement>().focus(); }
            // a long list opens where the one in use is
            if let (Some(l), Ok(Some(now))) = (el("hits"), doc().query_selector("#hits [aria-current]")) { l.set_scroll_top((now.get_bounding_client_rect().top() - l.get_bounding_client_rect().top()) as i32 - 90); } }
        if !open && d.open() { with(|a| a.modal = false); d.close(); }
    }
    lay();
    mark();
    if let (Some(box_), Some(input)) = (el("scale"), el("layer")) {
        let input: HtmlInputElement = input.unchecked_into();
        match scale {
            Some((max, now, low)) => {
                let _ = box_.remove_attribute("hidden");
                input.set_max(&max.to_string());
                if doc().active_element().is_none_or(|e| e.id() != "layer") || input.value().is_empty() { input.set_value(&now.to_string()); }
                let _ = input.set_attribute("aria-valuetext", &label.1);
                area("layer-text", label.0);
                area("ticks", with(|a| crate::changes::marks(&a.s)));
                if let Some(e) = el("low") {
                    let e: HtmlInputElement = e.unchecked_into();
                    match low {
                        Some(v) => { let _ = e.remove_attribute("hidden"); e.set_max(&max.to_string()); if doc().active_element().is_none_or(|x| x.id() != "low") || (v as f64) < e.value_as_number() { e.set_value(&v.to_string()); } let _ = e.set_attribute("aria-valuetext", &format!("Layer {}", v + 1)); }
                        None => { let _ = e.set_attribute("hidden", ""); }
                    }
                }
            }
            None => { let _ = box_.set_attribute("hidden", ""); }
        }
    }
}

// ---- a small screen ----------------------------------------------------------------------------------------------------------------------

const PHONE: &str = "(max-width: 760px), (max-width: 960px) and (max-height: 460px)";
const LYING: &str = "(max-width: 960px) and (max-height: 460px)";
fn is(query: &str) -> bool {
    window().match_media(query).ok().flatten().is_some_and(|m| m.matches())
}
/// How large the screen is decides how the page is built. Turned to its side the panel stands open beside the picture; upright the picture comes first.
fn screen() {
    let (phone, lying) = (is(PHONE), is(LYING));
    with(|a| a.s.mac = agent().contains("Macintosh"));
    let new = with(|a| { let s = &mut a.s; let new = (s.phone, s.lying) != (phone, lying); if new { (s.phone, s.lying) = (phone, lying); s.sheet = u8::from(lying); } new });
    if new { render(); } else { lay(); }
}
/// The three heights of the sheet, for the room there is. The full one leaves the bar at the top.
fn heights() -> [f64; 3] {
    let all = doc().query_selector("main").ok().flatten().map_or(600., |e| f64::from(e.client_height()));
    let guide = el("guide").map_or(0., |e| e.get_bounding_client_rect().height());
    let top = el("head").map_or(52., |e| e.get_bounding_client_rect().bottom());
    let full = (all - guide - top - 30.).max(120.);
    [0., (all * 0.46).round().min(full), full.round()]
}
fn css_var(name: &str, v: Option<f64>) {
    let st = doc().body().unwrap().style();
    let _ = match v { Some(v) => st.set_property(name, &format!("{v:.0}px")), None => st.remove_property(name).map(|_| ()) };
}
/// A row that goes on beyond the edge fades out there, so that it can be seen that it does.
fn fades() {
    let Ok(l) = doc().query_selector_all(".tools, .rail, .chips") else { return };
    for e in (0..l.length()).filter_map(|i| l.get(i)?.dyn_into::<HtmlElement>().ok()) {
        let (x, more) = (e.scroll_left(), e.scroll_width() - e.client_width());
        let st = e.style();
        let _ = st.set_property("--fade-left", if x > 4 { "30px" } else { "0px" });
        let _ = st.set_property("--fade-right", if x < more - 4 { "30px" } else { "0px" });
    }
}
/// Puts sheet, tool and picture in their places: the picture ends where they begin, so that the part is never behind them.
fn lay() {
    let body: HtmlElement = doc().body().unwrap();
    let (phone, lying, n, sliding, never) = with(|a| (a.s.phone, a.s.lying, a.s.sheet, a.slide.is_some_and(|s| s.moved), matches!(a.s.phase, Phase::Never(..))));
    let n = if never { 2 } else { n };
    let _ = if phone { body.set_attribute("data-phone", if lying { "lying" } else { "upright" }) } else { body.remove_attribute("data-phone") };
    let _ = body.set_attribute("data-sheet", &n.to_string());
    if phone { fades(); }
    if !phone || lying { for v in ["--sheet", "--low", "--guide"] { css_var(v, None); } return }
    if sliding { return }
    let h = heights();
    let tool = if body.has_attribute("data-tool") { el("tool").map(|e| e.get_bounding_client_rect().height()) } else { None };
    css_var("--guide", el("guide").map(|e| e.get_bounding_client_rect().height()));
    let low = tool.unwrap_or(h[n as usize].min(h[1]));
    // it grows over the picture first, and then the picture gets out of its way; the other way around the picture is there before it is seen
    let was = body.style().get_property_value("--low").ok().and_then(|v| v.trim_end_matches("px").parse::<f64>().ok()).unwrap_or(0.);
    let _ = body.class_list().toggle_with_force("grows", low > was);
    css_var("--sheet", Some(if tool.is_some() { 0. } else { h[n as usize] }));
    css_var("--low", Some(low));
}
fn sheet(n: u8) {
    with(|a| a.s.sheet = n);
    if n == 0 { if let Some(e) = doc().active_element().filter(|e| el("side").is_some_and(|s| s.contains(Some(e)))) { let _ = e.unchecked_into::<HtmlElement>().blur(); } }
    render();
}
/// A finger on the grip or on the line that says what lies on the plate.
fn slide_sheet(kind: &str, e: &PointerEvent) {
    let y = f64::from(e.client_y());
    let now = js_sys::Date::now();
    match kind {
        "down" => {
            if !with(|a| a.s.phone && !a.s.lying) { return }
            let Some(x) = e.target().and_then(|t| t.dyn_into::<Element>().ok()).and_then(|t| t.closest("#grip, #info").ok().flatten()) else { return };
            let _ = x.set_pointer_capture(e.pointer_id());
            let h = heights()[with(|a| a.s.sheet) as usize];
            with(|a| { a.slid = false; a.slide = Some(Slide { from: y, height: h, at: (y, now), speed: 0., moved: false }); });
        }
        "move" => {
            let Some((s, begins)) = with(|a| {
                let s = a.slide.as_mut()?;
                let begins = !s.moved && (y - s.from).abs() > 6.;
                s.moved |= begins;
                if now > s.at.1 { s.speed = 0.6 * (s.at.0 - y) / (now - s.at.1) + 0.4 * s.speed; s.at = (y, now); }
                Some((*s, begins))
            }) else { return };
            if !s.moved { return }
            if begins { let _ = doc().body().unwrap().class_list().add_1("sliding"); }
            css_var("--sheet", Some((s.height + s.from - y).clamp(0., heights()[2])));
        }
        _ => {
            let Some(s) = with(|a| a.slide.take()) else { return };
            if !s.moved { return }
            let _ = doc().body().unwrap().class_list().remove_1("sliding");
            // where it would come to rest: a quick move of the thumb goes one further
            let h = heights();
            let to = s.height + s.from - y + s.speed * 160.;
            let n = (0..3).min_by(|a, b| (h[*a] - to).abs().total_cmp(&(h[*b] - to).abs())).unwrap_or(0) as u8;
            // the click that follows is part of this
            with(|a| a.slid = true);
            spawn_local(async { sleep(60).await; with(|a| a.slid = false) });
            sheet(n);
        }
    }
}
/// The glass beside a finger that holds a handle or paints: what is under the finger, twice as large.
fn glass(at: Option<(f64, f64)>) {
    let was = with(|a| std::mem::replace(&mut a.glass, at));
    let Some(g) = el("glass") else { return };
    if at.is_none() { let _ = g.set_attribute("hidden", ""); return }
    if was.is_some() { return }
    spawn_local(async {
        while let Some((x, y)) = with(|a| a.glass) {
            let (Some(g), Some(v)) = (el("glass"), el("view")) else { return };
            let (g, v): (web_sys::HtmlCanvasElement, web_sys::HtmlCanvasElement) = (g.unchecked_into(), v.unchecked_into());
            const SIDE: f64 = 116.;
            let (_, _, k) = size();
            let _ = g.remove_attribute("hidden");
            let (cx, cy, w) = (x / k, y / k, f64::from(v.client_width()));
            // above the finger, or beside it where there is no room
            let above = cy - SIDE - 34.;
            let (left, top) = if above > 56. { ((cx - SIDE / 2.).clamp(6., w - SIDE - 6.), above) } else { (if cx > w / 2. { cx - SIDE - 48. } else { cx + 48. }, (cy - SIDE / 2.).max(56.)) };
            let _ = g.unchecked_ref::<HtmlElement>().style().set_property("transform", &format!("translate({left:.0}px, {top:.0}px)"));
            if let Some(c) = g.get_context("2d").ok().flatten().and_then(|c| c.dyn_into::<web_sys::CanvasRenderingContext2d>().ok()) {
                let part = SIDE / 2. * k;
                let _ = c.draw_image_with_html_canvas_element_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(&v, x - part / 2., y - part / 2., part, part, 0., 0., f64::from(g.width()), f64::from(g.height()));
            }
            sleep(33).await;
        }
    });
}

/// Marks the control the guide speaks of: the first of its places that can be seen.
fn mark() {
    let seen = |e: &Element| e.get_bounding_client_rect().width() > 0.;
    let hit = with(|a| crate::design::marks_of_step(&a.s).unwrap_or_else(|| learn::marks(&a.s))).into_iter().find_map(|q| doc().query_selector(&q).ok().flatten().filter(seen).map(|e| (q, e)));
    // it is in the closed sheet: what opens that is marked
    let hit = hit.map(|(q, e)| if with(|a| a.s.phone && !a.s.lying && a.s.sheet == 0) && el("side").is_some_and(|s| s.contains(Some(&e))) { ("#info".to_string(), el("info").unwrap_or(e)) } else { (q, e) });
    if let Ok(l) = doc().query_selector_all(".marked") {
        for e in (0..l.length()).filter_map(|i| l.get(i)?.dyn_into::<Element>().ok()) { if hit.as_ref().is_none_or(|h| h.1 != e) { let _ = e.class_list().remove_1("marked"); } }
    }
    let Some((q, e)) = hit else { return with(|a| a.marked.clear()) };
    let _ = e.class_list().add_1("marked");
    // once it is brought into sight; after that the panel stays where the person moves it
    let key = with(|a| a.s.guide.as_ref().map_or_else(|| format!("{} {q}", crate::design::step(&a.s)), |g| format!("{} {} {q}", g.id, g.step)));
    if with(|a| std::mem::replace(&mut a.marked, key.clone())) != key { if let Some(p) = ["side", "models"].iter().filter_map(|p| el(p)).find(|p| p.contains(Some(&e))) {
        let (r, b) = (e.get_bounding_client_rect(), p.get_bounding_client_rect());
        if r.top() < b.top() + 60. || r.bottom() > b.bottom() - 20. { p.set_scroll_top(p.scroll_top() + (r.top() - b.top() - (b.height() - r.height()) / 2.) as i32); }
    } else if let Ok(Some(row)) = e.closest(".tools") {
        // a tool beyond the edge of a small screen
        let (r, b) = (e.get_bounding_client_rect(), row.get_bounding_client_rect());
        if r.left() < b.left() || r.right() > b.right() { row.set_scroll_left(row.scroll_left() + (r.left() - b.left() - (b.width() - r.width()) / 2.) as i32); }
    } }
}

fn draw_moves(m: Option<(i64, i64, i64, String)>) {
    let (Some(b), Some(i)) = (el("moves"), el("move")) else { return };
    let Some((from, to, at, text)) = m else { let _ = b.set_attribute("hidden", ""); return };
    let i: HtmlInputElement = i.unchecked_into();
    let _ = b.remove_attribute("hidden");
    i.set_min(&from.to_string());
    i.set_max(&to.to_string());
    if doc().active_element().is_none_or(|e| e.id() != "move") || i.value_as_number() > to as f64 { i.set_value(&at.to_string()); }
    let _ = i.set_attribute("aria-valuetext", &text);
    area("move-text", words::escape(&text));
}

/// The dialog as it is now, after a part of it was drawn alone: so that the next drawing does not take the typed word away.
pub(crate) fn drawn_dialog() { with(|a| { let now = view::dialog(&a.s); a.shown.insert("dialog", now); }) }
pub(crate) fn dialog(d: Option<Dialog>) {
    settle();
    if d != Some(Dialog::Leaflet) { crate::leaflet::forget(); }
    with(|a| { a.s.query.clear(); a.s.dialog = d });
    render();
}
/// The box is drawn again although it says the same: what was typed there and not taken over goes.
pub(crate) fn dialog_anew() {
    with(|a| a.shown.remove("dialog"));
}
pub(crate) fn hits() {
    if matches!(with(|a| a.s.dialog.clone()), Some(Dialog::Name(_))) { return }
    let h = with(|a| match a.s.dialog { Some(Dialog::Printer) => view::printer_hits(&a.s), Some(Dialog::Size) => view::size_hits(&a.s), Some(Dialog::Save(_)) => view::name_said(&a.s), Some(Dialog::Name(_)) => String::new(), Some(Dialog::Code(..)) => crate::placeholders::list(&a.s), _ => view::material_hits(&a.s) });
    if let Some(e) = el("hits") { e.set_inner_html(&h); e.set_scroll_top(0); }
    with(|a| a.shown.remove("dialog"));
    // the area as it is now, so that the next picture does not take the typed word away
    let now = with(|a| view::dialog(&a.s));
    with(|a| a.shown.insert("dialog", now));
}
/// for screen readers
pub(crate) fn say(t: &str) {
    if let Some(e) = el("say") { e.set_text_content(Some(t)); }
}

// ---- the 3D view -----------------------------------------------------------------------------------------------------------------

pub(crate) fn size() -> (u32, u32, f64) {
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
    for (k, v) in [("type", JsValue::from("canvas")), ("canvas", off.clone().into()), ("width", w.into()), ("height", h.into()), ("phone", with(|a| a.s.phone).into())] { let _ = Reflect::set(&o, &k.into(), &v); }
    if let Some(wk) = with(|a| a.worker.clone()) { let _ = wk.post_message_with_transfer(&o, &Array::of1(&off)); }
    lighter();
}
fn at(e: &PointerEvent) -> (f64, f64) {
    let (_, _, k) = size();
    (e.offset_x() as f64 * k, e.offset_y() as f64 * k)
}
/// May a press on the picture reach what is in it? The design tool answers also while the slicer works.
fn may_touch(s: &State) -> bool {
    s.tab == Tab::Design || s.tab == Tab::Prepare && s.busy.is_none() && s.slicing.is_none()
}
fn pointer(kind: &str, e: PointerEvent) {
    let (x, y) = at(&e);
    let id = e.pointer_id();
    // a finger on a phone: one turns the view, also when it comes down on a part, for the part fills much of a small picture
    let hand = e.pointer_type() == "touch" && with(|a| a.s.phone);
    let coloring = with(|a| a.s.tool == crate::colors_box::TOOL && a.s.tab == Tab::Prepare);
    if coloring && (kind == "down" || kind == "move" && e.pointer_type() != "touch" && e.buttons() == 0) { crate::colors_box::over(x, y); }
    match kind {
        "down" => {
            // a finger that stays: it chooses on a phone, and moves a piece of a cut to the other side everywhere
            if hand || e.pointer_type() == "touch" && with(|a| matches!(a.s.tool.as_str(), "Cut" | "Brim ears")) { press_begins(x, y); }
            let _ = e.target().unwrap().unchecked_into::<Element>().set_pointer_capture(id);
            let (one, begins) = with(|a| {
                a.fingers.retain(|f| f.0 != id);
                a.fingers.push((id, x, y));
                if a.fingers.len() == 1 { a.moved = 0.; a.painted = false; }
                let begins = a.fingers.len() == 1;
                let one = a.fingers.len() == 1 && e.button() == 0 && !e.shift_key() && may_touch(&a.s) && (!hand || !a.s.tool.is_empty() || a.s.tab == Tab::Design);
                // the engine says whether this takes hold of a selected part; until then nothing moves
                a.drag = if one { None } else { Some(false) };
                a.at = (x, y);
                (one, begins)
            });
            if begins { hold(true); }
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
            if coloring && with(|a| a.moved > 12. && a.moved - dx.hypot(dy) <= 12.) { crate::colors_box::away(); }
            let far = with(|a| { a.at = (x, y); a.moved > 6. || crate::tools::painting(&a.s.tool) });
            if now.len() == 1 {
                match with(|a| a.drag) {
                    None => return,
                    Some(true) => { if far { look(json!({"do": "drag_move", "x": x, "y": y})); if hand && with(|a| a.s.tab != Tab::Design) { glass(Some((x, y))); } } return }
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
                (last, a.moved, a.drag, may_touch(&a.s))
            });
            if last { hold(false); }
            if hand { glass(None); }
            if drag == Some(true) || drag.is_none() { look(json!({"do": "drag_end"})); }
            if hand && last && kind == "up" && with(|a| a.s.tool.is_empty() && !matches!(a.s.tab, Tab::Design | Tab::Make)) { return tapped(x, y, moved, free, e.time_stamp()) }
            // the other button: a piece of a cut changes sides; in Pro a part shows its menu
            if last && moved < 6. && kind == "up" && free && e.button() == 2 {
                let (tool, pins, pro) = with(|a| (a.s.tool.clone(), a.s.info["cut"]["editing"] == true, a.s.mode() == Mode::Pro));
                if tool == "Cut" && !pins { crate::groove::run::toggle(x, y) }
                else if tool == "Brim ears" { crate::brim::run::tap(x, y, true) }
                else if tool.is_empty() && pro && with(|a| a.s.tab == Tab::Prepare) { with(|a| a.menu_next = true); look(json!({"do": "pick", "x": x, "y": y})); }
            }
            if last && moved < if hand { 12. } else { 6. } && kind == "up" && free && e.button() == 0 {
                let (tool, pins) = with(|a| (a.s.tool.clone(), a.s.info["cut"]["editing"] == true));
                if coloring { crate::colors_box::tap(x, y) }
                else if tool == "Cut" { if pins { job("", async move { call("gizmo.cut_connector_tap", json!({"x": x, "y": y})).await?; tool_info().await }); } }
                // a short press on the bar of the layer heights is meant for the bar
                else if !crate::extra::run::tap(&tool, x, y) && !crate::tools::painting(&tool) && !(tool == crate::heights::TOOL && drag == Some(true)) { look(json!({"do": "pick", "x": x, "y": y})); }
            }
        }
    }
}
/// A finger that stays where it came down chooses the part under it, at once and with a short buzz where the phone has one.
fn press_begins(x: f64, y: f64) {
    let n = with(|a| { a.press += 1; a.long = false; a.press });
    spawn_local(async move {
        sleep(450).await;
        let free = with(|a| a.press == n && a.fingers.len() == 1 && a.moved < 12. && (a.s.tool.is_empty() || a.s.tool == "Brim ears" || a.s.tool == "Cut" && a.s.info["cut"]["editing"] != true) && a.s.tab == Tab::Prepare && a.s.busy.is_none() && a.s.slicing.is_none());
        if !free { return }
        with(|a| a.long = true);
        let nav = get(&window(), "navigator");
        if let Ok(f) = get(&nav, "vibrate").dyn_into::<Function>() { let _ = f.call1(&nav, &12.into()); }
        if with(|a| a.s.tool == "Cut") { return crate::groove::run::toggle(x, y) }
        if with(|a| a.s.tool == "Brim ears") { return crate::brim::run::tap(x, y, true) }
        look(json!({"do": "pick", "x": x, "y": y}));
    });
}
/// A short tap chooses, a second one right after it shows everything.
/// `now`: when it happened, not when the page gets to it: on a slow device two quick taps are heard late.
fn tapped(x: f64, y: f64, moved: f64, free: bool, now: f64) {
    with(|a| a.press += 1);
    if moved >= 12. || with(|a| std::mem::take(&mut a.long)) { return }
    let (t, tx, ty) = with(|a| std::mem::replace(&mut a.tap, (now, x, y)));
    if now - t < 320. && (x - tx).hypot(y - ty) < 80. {
        with(|a| a.tap = (0., 0., 0.));
        return look(json!({"do": "zoom_to", "name": if with(|a| a.s.parts().is_empty()) { "plate" } else { "all" }, "room": 0.75}));
    }
    if !free { return }
    spawn_local(async move { sleep(330).await; if with(|a| a.tap.0 == now) { look(json!({"do": "pick", "x": x, "y": y})); } });
}
pub(crate) fn middle() -> (f64, f64) {
    let (w, h, _) = size();
    (w as f64 / 2., h as f64 / 2.)
}
fn view_key(e: &KeyboardEvent) -> bool {
    let mid = middle();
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

/// Where a file of this version of the page is.
pub(crate) fn address_of(name: &str) -> String {
    with(|a| format!("{}{name}", a.base))
}
/// These were needed once: they are kept for a visit without a network too.
pub(crate) fn keep_also(files: &[&str]) {
    with(|a| for f in files { if !a.more.iter().any(|m| m == f) { a.more.push(f.to_string()); } });
    keep_offline();
}
/// Has the service worker keep everything this page needs, and notes when it has.
pub(crate) fn keep_offline() {
    let sw = get(&get(&window(), "navigator"), "serviceWorker");
    let c = get(&sw, "controller");
    if c.is_undefined() || c.is_null() { return }
    let (base, kind, packs) = with(|a| (a.base.clone(), a.kind.clone(), a.packs.clone()));
    let mut l: Vec<String> = ["page.js", "page_bg.wasm", "app.css", "worker.js", "sans.woff2", "brands.json", "fonts.json", "layout.json", "res/base.pack", "res/OrcaFilamentLibrary.pack"].iter().map(|f| format!("{base}{f}")).collect();
    for f in ["engine.mjs", "engine.wasm"] { l.push(format!("{base}{kind}/{f}")); }
    for f in with(|a| a.more.clone()) { l.push(format!("{base}{f}")); }
    for p in packs { l.push(format!("{base}res/{}.pack", js_sys::encode_uri_component(&p))); }
    for (i, p) in with(|a| a.plates.clone()).into_iter().enumerate() { if i == 0 { l.push(format!("{base}res/plates.pack")); } l.push(format!("{base}res/{}.plate.pack", js_sys::encode_uri_component(&p))); }
    l.extend(["./", "manifest.webmanifest", "source.html"].map(String::from));
    if let Ok(i) = doc().query_selector_all("link[rel=icon]") { l.extend((0..i.length()).filter_map(|k| i.get(k)?.dyn_into::<Element>().ok()?.get_attribute("href"))); }
    if let Ok(f) = get(&c, "postMessage").dyn_into::<Function>() { let _ = f.call1(&c, &js(&json!({"keep": l}))); }
}

// ---- start -------------------------------------------------------------------------------------------------------------------------

#[wasm_bindgen]
pub fn start(base: String, kind: String, threads: u32) {
    console_error_panic_hook::set_once();
    let nav = get(&window(), "navigator");
    let agent = get(&nav, "userAgent").as_string().unwrap_or_default();
    let browser = Browser::of(&agent, get(&nav, "maxTouchPoints").as_f64().unwrap_or(0.) > 1.);
    // the window that measures this device begins with the same everywhere, and keeps nothing (speed.rs)
    let measures = crate::speed::measuring();
    let saved = if measures { crate::speed::choice() } else { kept_choice() };
    with(|a| {
        a.base = base;
        a.kind = kind;
        a.s.threads = threads as usize;
        a.s.memory = get(&nav, "deviceMemory").as_f64().unwrap_or(0.);
        a.s.browser = browser;
        a.s.limit = words::heap_limit(a.s.memory, browser == Browser::Apple);
        a.s.choice = saved;
        a.came = measures;
        a.s.recent = stored(RECENT).filter(|_| !measures).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        a.s.uniform = true;
        a.s.new_address = crate::place::here() == crate::place::Place::Old && stored(ADDRESS).is_none();
        a.s.release = doc().body().and_then(|b| b.get_attribute("data-release")).unwrap_or_default();
        a.s.build = a.base.trim_matches('/').rsplit('/').next().unwrap_or_default().trim_start_matches("v-").to_string();
        a.s.usual = units::starts_with(&get(&nav, "language").as_string().unwrap_or_default());
        a.s.costs = crate::costs::kept(get(&nav, "language").as_string().unwrap_or_default());
        crate::stock_box::load();
        a.s.can_share = can_share(&nav);
        a.s.shelf.base = a.base.clone();
        a.s.shelf.count = el("models").and_then(|e| e.get_attribute("data-objects")).and_then(|n| n.parse().ok()).unwrap_or(0);
    });
    if let Some(w) = window().local_storage().ok().flatten().and_then(|s| s.get_item(DOING).ok().flatten()) { doing(None); with(|a| a.s.notices.push(words::ended_last_time(&w))); }
    recolor();
    let d = doc();
    // several parts are chosen with Ctrl or Shift held
    for k in ["click", "pointerup"] { let c = Closure::wrap(Box::new(|e: web_sys::MouseEvent| with(|a| a.many = e.ctrl_key() || e.meta_key() || e.shift_key())) as Box<dyn Fn(web_sys::MouseEvent)>); let _ = d.add_event_listener_with_callback_and_bool(k, c.as_ref().unchecked_ref(), true); c.forget(); }
    listen(&d, "click", true, |e| if let Some((x, what)) = target(&e, &["BUTTON", "path"]) { act(&what, "", &x) });
    // the strength that is on already: a press brings its values back. For the browser nothing changes with that, so it tells no "change".
    listen(&d, "click", true, |e| if let Some((x, what)) = target(&e, &["INPUT"]) && let Some(id) = what.strip_prefix("strength:") && with(|a| a.s.strength().as_deref() == Some(id) && a.s.told()["changed"] == true) { act(&what, "", &x) });
    // a site: beside this window where there is room, else as the link it is; the words go along, or into the clipboard
    listen(&d, "click", false, |e| if let Some((x, what)) = target(&e, &["A"]) {
        let Some(site) = what.strip_prefix("site:").and_then(|i| crate::take::SITES.get(i.parse::<usize>().ok()?)) else { return };
        let words = with(|a| { a.s.choice.site = site.name.into(); a.s.words.trim().to_string() });
        remember();
        spawn_local(async { sleep(0).await; render() });
        if site.search.is_none() && !words.is_empty() {
            let c = get(&get(&window(), "navigator"), "clipboard");
            if let Ok(f) = get(&c, "writeText").dyn_into::<Function>() { let _ = f.call1(&c, &words.into()); }
        }
        let m: &web_sys::MouseEvent = e.unchecked_ref();
        if room().is_some() && !(m.ctrl_key() || m.meta_key() || m.shift_key()) { m.prevent_default(); beside(&x.get_attribute("href").unwrap_or_default()); }
    });
    listen(&window(), "storage", true, |e| if text(&e, "key") == crate::moving::CAME {
        with(|a| a.came = true);
        with_note(Notice::new(Tone::Info, "Your things came from the old address", "Load this page again to see them here. Until then nothing new is kept.", &[("address:again", "Load again")]));
    });
    // a file or a link out of the clipboard, on the Models page
    listen(&d, "paste", true, |e| {
        if with(|a| a.s.tab != Tab::Models) || typing() { return }
        let c = get(&e, "clipboardData");
        let files: Vec<File> = get(&c, "files").dyn_into::<web_sys::FileList>().map(|l| (0..l.length()).filter_map(|i| l.get(i)).collect()).unwrap_or_default();
        if !files.is_empty() { return arrive(files, String::new()) }
        let t = get(&c, "getData").dyn_into::<Function>().ok().and_then(|f| f.call1(&c, &"text".into()).ok()).and_then(|t| t.as_string()).unwrap_or_default();
        if !t.trim().is_empty() { with(|a| a.s.link = t.trim().into()); render(); take_link(&t) }
    });
    // what was typed before its field was drawn anew is no change for the browser: then the page says so itself, on Enter and when the field is left
    fn said(x: &Element) { if with(|a| !a.typing.is_empty() && a.typing == x.id()) { let how = web_sys::EventInit::new(); how.set_bubbles(true); if let Ok(e) = Event::new_with_event_init_dict("change", &how) { let _ = x.dispatch_event(&e); } } }
    listen(&d, "focusout", true, |e| if let Some((x, _)) = target(&e, &["INPUT"]) { said(&x) });
    listen(&d, "keydown", true, |e| if e.unchecked_ref::<KeyboardEvent>().key() == "Enter" && let Some((x, _)) = target(&e, &["INPUT"]) { let id = x.id(); spawn_local(async move { sleep(0).await; if let Some(x) = el(&id) { said(&x) } }) });
    listen(&d, "change", true, |e| {
        if let Some((x, _)) = target(&e, &["INPUT"]) { with(|a| if a.typing == x.id() { a.typing.clear() }); }
        if let Some(i) = e.unchecked_ref::<Event>().target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()).filter(|i| i.type_() == "file") {
            let l = i.files();
            let v = l.map(|l| (0..l.length()).filter_map(|k| l.get(k)).collect()).unwrap_or_default();
            match i.id().as_str() { "presets" => crate::bundle::take(v), "download" => arrive(v, String::new()), "m-file" => making::picture(v), "stock-file" => crate::stock_box::open_file(v.into_iter().next()), "look-file" => if let Some(f) = v.into_iter().next() { spawn_local(async move { if f.size() > 20_000. { crate::look_box::read_file(&"x".repeat(20_001)) } else if let Ok(t) = JsFuture::from(f.text()).await { crate::look_box::read_file(&t.as_string().unwrap_or_default()) } }) }, _ => open_files(v) }
            i.set_value("");
        } else if let Some((x, what)) = target(&e, &["INPUT", "SELECT", "TEXTAREA"]) {
            let v = if let Some(i) = x.dyn_ref::<HtmlInputElement>() { if i.type_() == "checkbox" { i.checked().to_string() } else { i.value() } } else { words_of(&x) };
            if what.starts_with("m-live:") { making::let_go() } else if !WHILE_TYPING.contains(&what.as_str()) { act(&what, &v, &x) }
        }
    });
    listen(&d, "input", true, |e| if let Some((x, what)) = target(&e, &["INPUT", "TEXTAREA"]) {
        if x.dyn_ref::<HtmlInputElement>().is_some_and(|i| ["text", "search"].contains(&i.type_().as_str())) { with(|a| a.typing = x.id()); }
        let v = words_of(&x);
        // a tool's slider and its text are followed while they are used; in a box in the middle everything typed is noted
        if let Some(k) = what.strip_prefix("x:") {
            let kind = x.dyn_ref::<HtmlInputElement>().map(HtmlInputElement::type_).unwrap_or_default();
            if kind == "range" { slide(&x, &v) }
            if kind == "range" || x.tag_name() == "TEXTAREA" || kind == "text" && x.closest("#dialog").ok().flatten().is_some() { crate::extra::run::act(k, &v, false) }
        }
        else if let Some(k) = what.strip_prefix("drag:") { drag(k, &v) }
        else if let Some(k) = what.strip_prefix("colors:") { crate::colors_box::slide(k, &v) }
        else if x.closest("#tool").ok().flatten().is_some() { slide(&x, &v) } else if let Some(k) = what.strip_prefix("look-live:") { crate::look_box::live(k, &v, false) } else if what.starts_with("m-live:") || WHILE_TYPING.contains(&what.as_str()) { act(&what, &v, &x) }
    });
    for (k, on) in [("pointerdown", true), ("pointerup", false), ("pointercancel", false)] {
        listen(&d, k, true, move |e| {
            let slider = e.unchecked_ref::<Event>().target().and_then(|t| t.dyn_into::<Element>().ok()).is_some_and(|e| matches!(e.id().as_str(), "layer" | "low" | "move"));
            if with(|a| if on { let is = slider; a.sliding |= is; is } else { std::mem::take(&mut a.sliding) }) { hold(on); }
        });
    }
    // a slider that is let go where it was taken says nothing: then the panel goes on by itself
    for k in ["pointerup", "pointercancel"] {
        listen(&d, k, true, |_| if with(|a| a.held) { spawn_local(async { sleep(60).await; if with(|a| std::mem::take(&mut a.held)) { with(|a| a.anew = true); render(); } }) });
    }
    listen(&d, "keydown", false, |e| {
        let e: KeyboardEvent = e.unchecked_into();
        if crate::keys::captured(&e) || crate::curve::key(&e) { e.prevent_default(); e.stop_propagation(); return }
        let ctrl = e.ctrl_key() || e.meta_key();
        // these work where the engine's table does not reach, as long as they have their usual keys
        let usual = |k: &str| with(|a| !a.s.choice.keys.contains_key(k));
        let on_view = doc().active_element().is_some_and(|x| x.id() == "view");
        let done = designing::key(&e) || match e.key().as_str() {
            "o" if ctrl && usual("open_project") => { act("open", "", &doc().document_element().unwrap()); true }
            "Enter" if ctrl => { if with(|a| a.s.sliced()) { save(Save::Print) } else { slice_this() } true }
            // Enter in a search field takes the first of what was found
            // so does a name for a preset
            // the site that was used last looks for the words
            "Enter" if doc().active_element().is_some_and(|x| x.id() == "words") => { let one = |q| doc().query_selector(q).ok().flatten(); if let Some(c) = one(".site.last").or_else(|| one(".site")) { c.unchecked_into::<HtmlElement>().click(); } true }
            "Enter" if doc().active_element().is_some_and(|x| x.id().starts_with("net-") && x.tag_name() == "INPUT") => { act(if with(|a| a.s.net.moving) { "net:moved" } else { "net:pair" }, "", &doc().document_element().unwrap()); true }
            "Enter" if doc().active_element().is_some_and(|x| x.id() == "link") => { act("link", "", &doc().document_element().unwrap()); true }
            "Enter" if matches!(with(|a| a.s.dialog.clone()), Some(Dialog::Extra(..))) && doc().active_element().is_some_and(|x| x.tag_name() == "INPUT") => { if let Ok(Some(b)) = doc().query_selector("#dialog .answers button") { b.unchecked_into::<HtmlElement>().click(); } true }
            "Enter" if doc().active_element().is_some_and(|x| x.id() == "query" && x.tag_name() == "INPUT") => { if let Ok(Some(b)) = doc().query_selector("#hits button") { b.unchecked_into::<HtmlElement>().click(); } true }
            "z" | "Z" if ctrl && !typing() && usual("undo") && usual("redo") => { act(if e.shift_key() { "redo" } else { "undo" }, "", &doc().document_element().unwrap()); true }
            "y" if ctrl && !typing() && usual("redo") => { act("redo", "", &doc().document_element().unwrap()); true }
            "Delete" if !typing() && usual("delete_selected") && with(|a| (a.s.tab == Tab::Design || a.s.mode() != Mode::Easy && a.s.tab == Tab::Prepare) && a.s.dialog.is_none()) => { act("delete", "", &doc().document_element().unwrap()); true }
            "Escape" if with(|a| a.s.dialog.is_none() && !a.s.tool.is_empty()) => { open_tool(""); true }
            _ if crate::keys::pressed(&e) => true,
            _ if on_view && !ctrl => view_key(&e),
            _ => false,
        };
        if done { e.prevent_default() }
    });
    // the dialog can also be closed by the browser (Escape, Back)
    if let Some(x) = el("dialog") {
        listen(&x, "close", true, |_| render());
    }
    designing::start();
    making::start();
    crate::feeding::start();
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
    for (k, n) in [("pointerdown", "down"), ("pointermove", "move"), ("pointerup", "up"), ("pointercancel", "up")] {
        listen(&d, k, true, move |e| { slide_sheet(n, e.unchecked_ref()); crate::curve::pointer(e.unchecked_ref(), n) });
    }
    // while something is typed on a phone, the bars make room for it
    for (k, on) in [("focusin", true), ("focusout", false)] {
        listen(&d, k, true, move |e| {
            let text = e.unchecked_ref::<Event>().target().and_then(|t| t.dyn_into::<Element>().ok()).filter(|t| t.closest("dialog").ok().flatten().is_none()).is_some_and(|t| t.tag_name() == "TEXTAREA" || t.dyn_ref::<HtmlInputElement>().is_some_and(|i| ["text", "search"].contains(&i.type_().as_str())));
            let _ = doc().body().unwrap().toggle_attribute_with_force("data-typing", on && text);
            if with(|a| a.s.phone) { spawn_local(async { sleep(30).await; lay() }); }
        });
    }
    // Safari lays the keyboard over the page and tells it only here; the others make the page smaller themselves
    let seen = get(&window(), "visualViewport");
    if let Some(v) = seen.dyn_ref::<web_sys::EventTarget>() {
        let v2 = seen.clone();
        listen(v, "resize", true, move |_| {
            if !with(|a| a.s.phone) { return }
            let (h, all) = (get(&v2, "height").as_f64().unwrap_or(0.), window().inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(0.));
            let zoomed = get(&v2, "scale").as_f64().unwrap_or(1.) > 1.01;
            let st = doc().body().unwrap().style();
            let _ = if h > 100. && h < all - 80. && !zoomed { st.set_property("height", &format!("{h:.0}px")) } else { st.remove_property("height").map(|_| ()) };
            window().scroll_to_with_x_and_y(0., 0.);
            lay();
            if let Some(e) = doc().active_element().filter(|_| typing()) { let o = web_sys::ScrollIntoViewOptions::new(); o.set_block(web_sys::ScrollLogicalPosition::Center); e.scroll_into_view_with_scroll_into_view_options(&o); }
        });
    }
    let c = Closure::wrap(Box::new(|_: JsValue| if with(|a| a.s.phone) { fades() }) as Box<dyn Fn(JsValue)>);
    let _ = d.add_event_listener_with_callback_and_bool("scroll", c.as_ref().unchecked_ref(), true);   // scrolling is only told on the way down
    c.forget();
    for q in [PHONE, LYING] { if let Ok(Some(m)) = window().match_media(q) { listen(&m, "change", true, |_| screen()); } }
    if let Some(m) = doc().query_selector("main").ok().flatten() {
        let c = Closure::wrap(Box::new(|| if with(|a| a.s.phone) { spawn_local(async { lay() }) }) as Box<dyn FnMut()>);
        if let Ok(o) = web_sys::ResizeObserver::new(c.as_ref().unchecked_ref()) { o.observe(&m); for id in ["tool", "guide"] { if let Some(e) = el(id) { o.observe(&e); } } std::mem::forget(o); }
        c.forget();
    }
    screen();
    for k in ["dragover", "dragleave", "drop"] {
        listen(&d, k, false, move |e| {
            let e: web_sys::DragEvent = e.unchecked_into();
            e.prevent_default();
            let _ = doc().body().unwrap().class_list().toggle_with_force("dragging", k == "dragover");
            if k != "drop" { return }
            let Some(t) = e.data_transfer() else { return };
            let files: Vec<File> = t.files().map(|l| (0..l.length()).filter_map(|i| l.get(i)).collect()).unwrap_or_default();
            // on the Models page it is a download: what is it for? Beside the plate it goes onto the plate
            if !files.is_empty() { return if with(|a| a.s.tab == Tab::Models) { arrive(files, String::new()) } else { open_files(files) } }
            let link = t.get_data("text/uri-list").unwrap_or_default();
            if let Some(l) = link.lines().find(|l| !l.starts_with('#') && !l.trim().is_empty()) { take_link(l) }
        });
    }
    if let Ok(Some(m)) = window().match_media("(prefers-color-scheme: light)") { listen(&m, "change", true, |_| recolor()); }
    // light and dark by the clock: looked at twice a minute, and only when that is chosen
    let c = Closure::wrap(Box::new(|_: JsValue| if with(|a| a.s.choice.shade == "clock") && dark() != with(|a| a.s.look.dark) { recolor() }) as Box<dyn Fn(JsValue)>);
    let _ = window().set_interval_with_callback_and_timeout_and_arguments_0(c.as_ref().unchecked_ref(), 30_000);
    HOLD.with(|h| h.borrow_mut().push(c));
    // installed as an app: files that are opened with it, and what the browser says about installing
    with(|a| { a.s.can_install = !get(&window(), "installer").is_undefined(); });
    // a print on the cable comes out of this page: the browser asks before it goes
    listen(&window(), "beforeunload", false, |e| if crate::cable::busy() { e.unchecked_ref::<Event>().prevent_default(); });
    listen(&d, "visibilitychange", true, |_| if text(&doc(), "visibilityState") == "hidden" { put_away(true); designing::hidden() });
    listen(&d, "installable", true, |_| { with(|a| a.s.can_install = !get(&window(), "installer").is_undefined()); render() });
    let q = get(&window(), "launchQueue");
    if let Ok(f) = get(&q, "setConsumer").dyn_into::<Function>() {
        let c = Closure::wrap(Box::new(|p: JsValue| { let Ok(l) = get(&p, "files").dyn_into::<Array>() else { return }; spawn_local(async move { arrive(files_of(&l).await, String::new()) }) }) as Box<dyn Fn(JsValue)>);
        let _ = f.call1(&q, c.as_ref().unchecked_ref());
        HOLD.with(|h| h.borrow_mut().push(c));
    }
    // a print station: one that is known, or the invitation behind a picture code. The code is taken out of the address at once.
    with(|a| { let n = &mut a.s.net; (n.able, n.place) = (network::able(a.s.browser, &agent), crate::place::here()); });
    net_know(stored(NETWORK).and_then(|t| serde_json::from_str(&t).ok()));
    if let Some((address, code)) = station::wire::read_invitation(&window().location().hash().unwrap_or_default()) {
        with(|a| { let n = &mut a.s.net; (n.way, n.address, n.code) = (To::Station, address, code); a.invited = true; });
        let l = window().location();
        let _ = window().history().and_then(|h| h.replace_state_with_url(&JsValue::NULL, "", Some(&format!("{}{}", l.pathname().unwrap_or_default(), l.search().unwrap_or_default()))));
    }
    let sw = get(&nav, "serviceWorker");
    if let Some(t) = sw.dyn_ref::<web_sys::EventTarget>() { listen(t, "message", true, |e| if get(&get(&e, "data"), "kept").is_truthy() { with(|a| a.s.offline = true); render() }); }
    spawn_local(async {
        let url = with(|a| format!("{}brands.json", a.base));
        let brands = async { let r: web_sys::Response = JsFuture::from(window().fetch_with_str(&url)).await.ok()?.unchecked_into(); JsFuture::from(r.text().ok()?).await.ok()?.as_string() }.await;
        with(|a| a.s.brands = brands.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default());
        if with(|a| a.s.brands.is_empty()) { return never("The page could not be fetched completely", "Check the network and reload.") }
        // the first question can be answered while the engine is on its way
        if with(|a| { let c = &a.s.choice; !a.s.brands.iter().any(|b| b.id == c.brand && b.models.iter().any(|m| m.0 == c.model)) }) { with(|a| a.asked = true); dialog(Some(Dialog::Printer)); }
        if crate::speed::measuring() { crate::speed::begin(); }
        start_engine().await;
    });
}

/// Does the system's menu take print files? Safari does; Chrome only takes pictures, texts and the like.
fn can_share(nav: &JsValue) -> bool {
    let Ok(f) = File::new_with_u8_array_sequence(&Array::of1(&Uint8Array::new_with_length(1)), "print.gcode.3mf") else { return false };
    let what = js(&json!({}));
    let _ = Reflect::set(&what, &"files".into(), &Array::of1(&f));
    !get(nav, "share").is_undefined() && get(nav, "canShare").dyn_into::<Function>().ok().and_then(|c| c.call1(nav, &what).ok()).is_some_and(|r| r.is_truthy())
}
/// is something being typed? Then the keys are for the text
pub(crate) fn typing() -> bool {
    doc().active_element().is_some_and(|e| e.tag_name() == "TEXTAREA" || e.dyn_ref::<HtmlInputElement>().is_some_and(|i| ["text", "search"].contains(&i.type_().as_str())))
}

/// these answer to every letter, the others when the person is done
const WHILE_TYPING: [&str; 23] = ["prints:search", "prints:todo-what", "prints:todo-hours", "stock:search", "stock:new-price", "stock:new-full", "d-text", "net-address", "net-code", "net-key", "query", "layer", "low", "move", "search", "preset-name", "words", "link-text", "shelf-search", "leaflet:name", "leaflet:maker", "leaflet:text", "hold-find"];

/// the control an event belongs to, when it is one of these kinds and can be used
fn target(e: &JsValue, tags: &[&str]) -> Option<(Element, String)> {
    let x = e.unchecked_ref::<Event>().target()?.dyn_into::<Element>().ok()?.closest("[data-do]").ok()??;
    let what = x.get_attribute("data-do")?;
    (tags.contains(&x.tag_name().as_str()) && !x.has_attribute("disabled")).then_some((x, what))
}
