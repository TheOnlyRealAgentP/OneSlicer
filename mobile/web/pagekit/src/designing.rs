//! What a press in the design tool does, and how the page keeps in step with the engine. What there is to see is in `design.rs`. A part of `page`
//! (declared there), so that it may use its helpers.
use super::*;
use crate::{design::{self, Design, Keys}, paper::{self, Place}};

type P3 = [f64; 3];
/// The open design between visits: its files in a box of the browser's storage.
const BOX: &str = "oneslicer-design";
/// The engine stopped while the design tool was open: what was designed is not opened by itself again.
const STOPPED: &str = "oneslicer-web.design-stopped";
const FOLDERS: [&str; 2] = ["/data/design", "/data/design2"];
/// how far each lesson is; the file lies beside the folder (cadkit: Prepare)
const LESSONS: &str = "lessons";

/// Pro: the answer to the question how a model is prepared, when it shall not be asked again.
const PREPARE: &str = "oneslicer-web.design-prepare";
/// A model that waits for that answer: a file with the sheet and lesson it was chosen for, or a part of the plate.
enum Waits {
    File(File, i64, i64),
    Part(usize, Value),
}

/// The letters are a large file: they are fetched when a design has the first text in it.
#[derive(Clone, Copy, Default, PartialEq)]
enum Letters {
    #[default]
    Away,
    Coming,
    Here,
    /// asked for again with the next text
    Missing,
}

/// What nobody sees of the open tool.
#[derive(Default)]
struct Desk {
    /// it is open; every opening has its number, so that what waited for an older one ends
    open: bool,
    round: u32,
    /// wakes the one that asks, and whether something is new that it has not asked for
    wake: Option<Function>,
    news: bool,
    /// the last scene, and whether the tool has finished and that scene is in the picture
    scene: i64,
    finished: bool,
    /// the view has to be fitted to what is shown, as soon as that is there
    fit: bool,
    early: bool,
    /// the box around everything, and whether all of it was in sight before the last command
    all: Option<(P3, P3)>,
    sight: Option<bool>,
    /// the sheet and the lesson, for what comes later than it was asked for (cadkit: Session::open_for)
    sheet: i64,
    stage: i64,
    /// commands that are on their way
    sent: u32,
    /// the engine has the letters and the design of last time
    prepared: bool,
    /// the unit it was told
    told: Option<bool>,
    letters: Letters,
    /// what is in the browser's storage (nothing: not looked yet), and how often something changed
    kept: Option<Vec<String>>,
    changes: u32,
    put_away: u32,
    keeping: bool,
    /// the design of last time waits for the person to say so; which folder is used
    waits: bool,
    second: bool,
    /// it was said that there is no room to keep it
    no_room: bool,
    /// the sheet of paper whose lines are here, and how it lies in the picture (nothing: as large as fits)
    leaf: i64,
    place: Option<Place>,
    /// fingers on it, how far they went, and whether there were two
    fingers: Vec<(i32, f64, f64)>,
    far: f64,
    two: bool,
    model: Option<Waits>,
    /// what of the picture is free: left, top, right, bottom in shares of it
    free: [f64; 4],
}
thread_local! { static DESK: RefCell<Desk> = RefCell::new(Desk::default()); }
fn desk<R>(f: impl FnOnce(&mut Desk) -> R) -> R {
    DESK.with(|d| f(&mut d.borrow_mut()))
}
fn state<R>(f: impl FnOnce(&mut Design) -> R) -> R {
    with(|a| f(&mut a.s.design))
}
fn here() -> bool {
    with(|a| a.s.tab == Tab::Design && a.s.phase == Phase::Ready)
}
/// Something could not be done: said over the picture, until the next one or a press on its cross.
fn trouble(e: &str) {
    if e == "stopped" { return }   // the engine was started again, and that is said already
    let (first, rest) = e.split_once(". ").map_or((e, ""), |(a, b)| (a, b));
    with(|a| { a.s.notices.retain(|n| n.tone != Tone::Bad); a.s.notices.push(Notice::new(Tone::Bad, first, rest, &[])); });
    render();
}

// ---- in step with the engine -----------------------------------------------------------------------------------------------------------------------

/// The tab was opened or left, or the engine is here now: called whenever the page is drawn.
pub(super) fn follow() {
    let (is, open) = (here(), desk(|d| d.open));
    // the switch for mm and inches was used
    if is && open && desk(|d| d.told).is_some_and(|t| t != inches()) { changed() }
    if is == open { return }
    if let Some(e) = el("view") {
        let _ = e.set_attribute("aria-label", &format!("{}. Arrow keys turn the view, plus and minus zoom, Home shows everything.", if is { "The part you design" } else { "The plate with the model" }));
    }
    let round = desk(|d| { d.open = is; d.round += 1; d.fit = true; d.finished = false; d.round });
    if is { return spawn_local(stay(round)) }
    changed();
    state(|d| { d.keys = None; d.combining = false; });
    look(json!({"do": "design", "on": false}));
    whole_view();
    // (a maker has the view for itself from now on)
    if with(|a| a.s.phase == Phase::Ready && a.s.tab != Tab::Make) { spawn_local(async { let _ = call("cad.view", json!({"on": false})).await; look(json!({"do": "redraw"})); }); }
}
/// The engine is gone, and the design tool with it. What was designed is in the browser's storage.
pub(super) fn gone() {
    if desk(|d| d.open) && let Ok(Some(st)) = window().local_storage() { let _ = st.set_item(STOPPED, "1"); }
    desk(|d| *d = Desk { round: d.round + 1, ..Default::default() });
    state(|d| *d = Design::default());
}
pub(super) fn still() -> bool { desk(|d| d.finished && d.sent == 0) }
pub(super) fn order(v: Value) { desk(|d| d.finished = false); send(v) }
/// The engine says that something is new.
pub(super) fn changed() {
    if let Some(f) = desk(|d| { d.news = true; d.wake.take() }) { let _ = f.call0(&JsValue::NULL); }
}
/// Nothing depends on a message that comes at the right moment: the page asks until the tool is finished and its latest scene is in the picture.
/// News only make it faster.
async fn stay(round: u32) {
    look(json!({"do": "design", "on": true, "scale": size().2}));
    if let Err(e) = begin().await { trouble(&e) }
    look(json!({"do": "view", "name": "bench"}));
    let mut wait = 100;
    while desk(|d| d.round == round) {
        if ask_it(json!({"do": "show"})).await.is_err() { desk(|d| d.finished = false) }
        agree().await;
        if desk(|d| d.round != round) { return }
        let finished = desk(|d| d.finished);
        if !desk(|d| std::mem::take(&mut d.news)) {
            let p = Promise::new(&mut |ok, _| {
                if !finished { let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(&ok, wait); }
                desk(|d| d.wake = Some(ok));
            });
            let _ = JsFuture::from(p).await;
            desk(|d| d.news = false);
        }
        wait = if finished { 100 } else { (wait * 3 / 2).min(if state(|d| d.v["busy"].is_object()) { 250 } else { 1000 }) };
    }
}
async fn begin() -> Result<(), String> {
    call("cad.view", json!({"on": true})).await?;
    prepare().await?;
    agree().await;
    lessons().await;
    // what the part would be printed with: hollowing says what it saves
    spawn_local(async { let _ = call("cad.print_with", json!({})).await; });
    Ok(())
}
/// The letters, and the design that was open last. Before anything else is opened: it would take its place.
async fn prepare() -> Result<(), String> {
    if desk(|d| std::mem::replace(&mut d.prepared, true)) { return Ok(()) }
    let ended = stored(STOPPED).is_some();
    let there = !super::came() && take_back(!ended).await;
    let r = ready().await;
    if r.is_err() { desk(|d| d.prepared = false) }
    if ended && !there { answered() }
    if ended && there {
        desk(|d| d.waits = true);
        with_note(Notice::new(Tone::Warn, "Your last design is not open", "The engine stopped while it was. It is still kept in this browser, until you begin another one.", &[("d-again", "Open it")]));
    }
    r
}
fn folder() -> &'static str {
    FOLDERS[usize::from(desk(|d| d.second))]
}
async fn ready() -> Result<(), String> {
    ask_it(json!({"do": "prepare", "font": "/res/fonts/HarmonyOS_Sans_SC_Regular.ttf", "folder": folder()})).await
}
async fn lessons() {
    if let Ok(l) = call("cad.call", json!({"do": "lessons"})).await { state(|d| d.lessons = l.as_array().cloned().unwrap_or_default()); }
}
/// The letters for a maker. True: they are here now and were not before.
pub(super) async fn fetch_letters() -> Result<bool, String> {
    match desk(|d| d.letters) {
        Letters::Coming => return Ok(false),
        Letters::Here if desk(|d| d.prepared) => return Ok(false),
        Letters::Here => {}
        _ => {
            desk(|d| d.letters = Letters::Coming);
            let r = ask(vec![("type", "pack".into()), ("name", "letters".into())], None).await;
            desk(|d| d.letters = if r.is_ok() { Letters::Here } else { Letters::Missing });
            r.map_err(|e| if e == "stopped" { e } else { "The letters could not be fetched. Is there a network?".into() })?;
            with(|a| a.packs.push("letters".into()));
        }
    }
    // the engine is told where they are
    if desk(|d| d.prepared) { ready().await? } else { prepare().await? }
    Ok(true)
}
/// Fetches the letters once; everything that has a text is then made with them.
fn letters() {
    if desk(|d| matches!(d.letters, Letters::Coming | Letters::Here)) { return }
    desk(|d| d.letters = Letters::Coming);
    state(|d| d.doing = Some("Fetching the letters".into()));
    spawn_local(async {
        let r = ask(vec![("type", "pack".into()), ("name", "letters".into())], None).await;
        state(|d| d.doing = None);
        match r {
            Ok(_) => {
                desk(|d| d.letters = Letters::Here);
                with(|a| a.packs.push("letters".into()));   // kept for a visit without a network
                if let Err(e) = ready().await { trouble(&e) }
                changed();
            }
            Err(e) => { desk(|d| d.letters = Letters::Missing); if e != "stopped" { trouble("The letters could not be fetched. Is there a network?") } }
        }
        render();
    });
}

// ---- kept between visits ---------------------------------------------------------------------------------------------------------------------------

/// The design of last time was opened, or another one was begun: nothing is asked about it any more.
fn answered() {
    desk(|d| d.waits = false);
    with(|a| a.s.notices.retain(|n| !n.fixes.iter().any(|f| f.0 == "d-again")));
    if let Ok(Some(st)) = window().local_storage() { let _ = st.remove_item(STOPPED); }
}
fn at_box(name: &str) -> Array {
    Array::of1(&format!("./design/{name}").into())
}
/// Puts the files of the last visit where the design tool looks for them. True when a design was among them. `whole`: with the design, else only
/// how far the lessons are.
async fn take_back(whole: bool) -> bool {
    let Some(b) = box_of(BOX).await else { return false };
    let keys: Vec<String> = later(&b, "keys", &Array::new()).await.and_then(|l| l.dyn_into::<Array>().ok()).map(|l| l.iter().filter_map(|r| text(&r, "url").rsplit_once("/design/").map(|x| x.1.to_string())).collect()).unwrap_or_default();
    let there = keys.iter().any(|k| k == "design.json");
    desk(|d| d.kept = Some(keys.clone()));
    let files = Object::new();
    for k in keys {
        if !whole && k != LESSONS { continue }
        let Some(r) = later(&b, "match", &at_box(&k)).await.and_then(|r| r.dyn_into::<web_sys::Response>().ok()) else { continue };
        let Some(p) = r.array_buffer().ok() else { continue };
        let Ok(data) = JsFuture::from(p).await else { continue };
        let name = if k == LESSONS { format!("{}.lessons", folder()) } else { format!("{}/{k}", folder()) };
        let _ = Reflect::set(&files, &name.trim_start_matches('/').into(), &Uint8Array::new(&data));
    }
    let _ = ask(vec![("type", "files".into()), ("root", "".into()), ("files", files.into())], None).await;
    there
}
/// Something changed: a moment later it is put away.
fn keep_soon() {
    let n = desk(|d| { d.changes += 1; d.changes });
    spawn_local(async move { sleep(1200).await; if desk(|d| d.changes == n) { keep().await } });
}
/// The page goes out of sight and may not come back: what is not put away yet is put away now.
pub(super) fn hidden() {
    if desk(|d| d.changes != d.put_away) { spawn_local(keep()) }
}
async fn keep() {
    if !desk(|d| d.prepared) { return }
    // one after the other
    if desk(|d| std::mem::replace(&mut d.keeping, true)) { return keep_soon() }
    let n = desk(|d| d.changes);
    put_away_now().await;
    desk(|d| { d.keeping = false; d.put_away = n; });
}
async fn put_away_now() {
    if super::came() { return }
    // the last design is not written over before the person has begun another one
    if desk(|d| d.waits) { if state(|d| d.v["empty"] != false || !d.v["lesson"].is_null()) { return } answered(); }
    let Some(b) = box_of(BOX).await else { return };
    let had = desk(|d| d.kept.clone().unwrap_or_default());
    let have: Vec<&String> = had.iter().filter(|k| *k != "design.json").collect();
    let Ok(all) = ask(vec![("type", "folder".into()), ("root", folder().into()), ("have", js(&json!(have)))], None).await else { return };
    let mut now: Vec<String> = Object::keys(all.unchecked_ref::<Object>()).iter().filter_map(|k| k.as_string()).collect();
    let mut new: Vec<(String, JsValue)> = now.iter().map(|k| (k.clone(), get(&all, k))).filter(|x| !x.1.is_null()).collect();
    if let Ok(l) = ask(vec![("type", "read".into()), ("path", format!("{}.lessons", folder()).into())], None).await { now.push(LESSONS.into()); new.push((LESSONS.into(), l)); }
    // the models first: a design without its models would be worth nothing
    new.sort_by_key(|x| x.0 == "design.json");
    for (k, data) in new {
        let to = at_box(&k);
        if let Ok(r) = web_sys::Response::new_with_opt_buffer_source(Some(data.unchecked_ref())) { to.push(&r); }
        if later(&b, "put", &to).await.is_none() {
            if !desk(|d| std::mem::replace(&mut d.no_room, true)) { with_note(Notice::new(Tone::Warn, "This browser has no room to keep your design", "It is there until you close the page. Put it on the plate and save the project to keep it.", &[])); }
            return;
        }
    }
    for k in had.iter().filter(|k| !now.contains(k)) { later(&b, "delete", &at_box(k)).await; }
    desk(|d| d.kept = Some(now));
}
/// "Open it": the design that was open when the engine stopped.
async fn again() -> Result<(), String> {
    if !desk(|d| d.waits) { return Ok(()) }
    answered();
    desk(|d| d.second = true);
    take_back(true).await;
    desk(|d| d.fit = true);
    ready().await
}

/// It shows and reads sizes in the unit of the page. It only looks at the design through it: no step to undo. The lessons say their sizes in mm.
fn inches() -> bool {
    with(|a| a.s.unit() == Unit::Inch && a.s.design.v["lesson"].is_null())
}
async fn agree() {
    let inches = inches();
    if desk(|d| d.told == Some(inches)) { return }
    if call("cad.call", json!({"do": "units", "inches": inches})).await.is_ok() { desk(|d| d.told = Some(inches)); let _ = ask_it(json!({"do": "show"})).await; }
}
async fn ask_it(command: Value) -> Result<(), String> {
    let v = call("cad.call", command).await?;
    if v.is_object() { take(v); }
    Ok(())
}
fn send(command: Value) {
    desk(|d| {
        d.sent += 1;
        if d.sight.is_none() { d.sight = d.all.and_then(|(l, h)| state(|s| design::in_sight(s, l, h))); }
    });
    spawn_local(async move {
        let r = ask_it(command).await;
        desk(|d| d.sent -= 1);
        if let Err(e) = r { trouble(&e) }
        changed();
    });
}

/// The engine said how it is now.
fn take(v: Value) {
    let (was, now) = state(|d| {
        let was = std::mem::replace(&mut d.v, v.clone());
        // a size that is typed belongs to something that may be gone
        if d.keys.as_ref().is_some_and(|k| !v["values"].as_array().is_some_and(|l| l.iter().any(|x| x["key"] == k.key.as_str()))) { d.keys = None; }
        (was, v)
    });
    // one draws looking straight at the paper, and looks at the part again afterwards
    let paper = |v: &Value| v["pen"].is_object().then(|| v["pen"]["out"].clone());
    if paper(&was) != paper(&now) { straight(); desk(|d| d.fit = true); }
    // a model is on its way, or a lesson took the stage or left it
    if now["busy"]["can_cancel"] == true && now["busy"]["opens"] == true || was["lesson"]["id"] != now["lesson"]["id"] { desk(|d| d.fit = true); }
    // rules are for those who asked for more than the simplest mode
    let more = with(|a| a.s.mode() != Mode::Easy);
    if now["many"].as_bool().is_some_and(|m| m != more) { send(json!({"do": "pen_more", "on": more})); }
    if now["lesson"]["at"] != was["lesson"]["at"] || now["lesson"]["id"] != was["lesson"]["id"] { say(&design::spoken(&now)); if now["lesson"].is_null() { spawn_local(async { lessons().await; render() }) } }
    if now["settled"] == true && (now["scene"] != was["scene"] || now["title"] != was["title"] || now["lesson"] != was["lesson"]) { keep_soon() }
    // a text without letters: they are fetched now, once
    if desk(|d| d.letters == Letters::Away) && now["steps"].as_array().is_some_and(|l| l.iter().any(|x| x["note"]["msg"] == "The letters are not there.")) { letters() }
    let all = design::bounds(&now);
    let fit = desk(|d| {
        d.sheet = d.sheet.max(now["sheet"].as_i64().unwrap_or(0));
        d.stage = now["stage"].as_i64().unwrap_or(0);
        let settled = now["settled"] == true;
        d.scene = now["scene"].as_i64().unwrap_or(0);
        d.finished = settled && now["drawn"].as_i64() == Some(d.scene);
        // a model on its way, or a part with many steps, can be seen before it is done: the view goes there once
        if !settled { let now = d.fit && !d.early && now["looks"] == true; if now { (d.early, d.all) = (true, all) } return now }
        d.early = false;
        let empty = d.all.is_none();
        d.all = all;
        // it has grown out of the picture, or going back led from an empty sheet to another part: the view follows. Who looks at a detail keeps it
        // (a tool that waits for a touch is not done yet)
        if now["armed"].is_null() {
            if (d.sight == Some(true) || empty) && all.and_then(|(l, h)| state(|s| design::in_sight(s, l, h))) == Some(false) { d.fit = true; }
            d.sight = None;
        }
        std::mem::take(&mut d.fit)
    });
    let leaf = now["leaf"]["number"].as_i64().unwrap_or(-1);
    if now["leaf"]["paper"] != was["leaf"]["paper"] { desk(|d| d.place = None) }
    if leaf < 0 { desk(|d| d.leaf = -1); state(|d| d.paper = Value::Null) }
    else if desk(|d| std::mem::replace(&mut d.leaf, leaf)) != leaf {
        // the lines are many, so they are fetched only when they are others
        spawn_local(async { match call("cad.call", json!({"do": "paper_lines"})).await { Ok(v) => { state(|d| d.paper = v); render(); lay_paper() } Err(_) => desk(|d| d.leaf = -1) } });
    }
    if fit && here() { look(json!({"do": "zoom_to", "name": "all"})); }
    else if desk(|d| !d.finished) { look(json!({"do": "redraw"})); }   // the 3D view draws only when it is told to
    if with(|a| a.s.guide.is_some()) { guide_look() }
    if with(|a| a.s.tab == Tab::Design) { render(); measure(); area("marks", with(|a| design::scene(&a.s))); lay_paper(); }
    // something else is shown now: its panel begins at its top
    let what = |v: &Value| (v["which"].clone(), v["selected"].clone(), v["pen"].is_object(), v["leaf"].is_object(), v["lesson"]["id"].clone());
    if what(&was) != what(&now) && let Some(e) = el("side").filter(|_| with(|a| a.s.tab == Tab::Design)) { e.set_scroll_top(0); mark(); }
}
/// Straight at the drawing that is open, else as one looks at a part.
fn straight() {
    let out = state(|d| d.v["pen"]["out"].as_array().map(|l| l.iter().filter_map(Value::as_f64).map(|x| x.to_string()).collect::<Vec<_>>().join(" ")));
    look(json!({"do": "view", "name": out.map_or("bench".to_string(), |o| format!("along {o}"))}));
}
/// Nothing lies over the picture any more.
pub(super) fn whole_view() {
    desk(|d| d.free = [0.; 4]);
    look(json!({"do": "free", "x": 0, "y": 0, "r": 0, "b": 0}));
}
/// How far down the tools and the sentence below them reach, and which part of the picture is free.
pub(super) fn measure() {
    let Some(from) = el("stage").map(|e| e.get_bounding_client_rect()) else { return };
    let phone = with(|a| a.s.phone);
    let edge = |q: &str| doc().query_selector(q).ok().flatten().map(|e| e.get_bounding_client_rect());
    // on a phone the tools are at the lower edge
    let above = edge(if phone { "#head" } else { ".designs" }).map_or(0., |r| r.bottom() - from.top()).max(0.);
    let below = edge(".designs").filter(|_| phone).map_or(from.height(), |r| r.top() - from.top());
    state(|d| d.top = edge(".told").map_or(0., |r| r.bottom() - from.top()).max(above) + 6.);
    if !(here() && !state(|d| d.v["leaf"].is_object()) || making::here()) || from.width() < 1. { return }
    // with a line for the sentence, whether it is there or not: the picture must not jump with it
    let (t, b) = (above + if below - above > 220. { 54. } else { 4. }, below - 8.);
    let free = if b - t > 60. { [0., t / from.height(), 1., b / from.height()] } else { [0.; 4] };
    if desk(|d| d.free.iter().zip(free).all(|(a, b)| (a - b).abs() < 0.004)) { return }
    desk(|d| d.free = free);
    look(json!({"do": "free", "x": free[0], "y": free[1], "r": free[2], "b": free[3]}));
}
/// Where the picture is seen from now: only what lies over it is drawn anew.
pub(super) fn camera(v: &Value) {
    let Some(e) = el("view") else { return };
    let (was, room) = state(|d| (design::straight(d), d.room));
    state(|d| {
        d.cam = v.as_array().map(|l| l.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
        d.room = (f64::from(e.client_width()), f64::from(e.client_height()));
    });
    // turned away from a drawing: there is a way back now, or none is needed any more
    // (and the box for a number stays inside when the keys of a phone take their room)
    if here() && (was != state(|d| design::straight(d)) || room != state(|d| d.room)) { area("over", with(|a| view::over(&a.s))) }
    measure();
    lay_paper();
    if here() { area("marks", with(|a| design::scene(&a.s))); }
}

// ---- presses ---------------------------------------------------------------------------------------------------------------------------------------

/// What a press does. False: it was not meant for the design tool.
pub(super) fn act(what: &str, value: &str, from: &Element) -> bool {
    let Some(what) = what.strip_prefix("d-") else {
        if !here() { return false }
        match what {
            "undo" | "redo" => send(json!({"do": what})),
            "delete" => remove(),
            "open" => choose(),
            _ => return false,
        }
        return true;
    };
    let (what, rest) = what.split_once(':').unwrap_or((what, ""));
    let was = state(|d| (std::mem::take(&mut d.combining), if matches!(what, "typed" | "keys-set") { None } else { d.keys.take() }));
    match what {
        "tool" => match rest {
            "open" => choose(),
            "draw" => send(json!({"do": "draw"})),
            // the second press on the same tool puts it away
            "combine" => state(|d| d.combining = !was.0),
            t if state(|d| d.v["armed"] == t) => send(json!({"do": "disarm"})),
            "text" if desk(|d| matches!(d.letters, Letters::Away | Letters::Missing)) => { letters(); send(json!({"do": "arm", "kind": "text"})) }
            t => { if state(|d| d.v["empty"] == true) { desk(|d| d.fit = true) } send(json!({"do": "arm", "kind": t})) }
        },
        "combine" => send(json!({"do": "combine", "op": rest})),
        "pen" => send(json!({"do": "pen", "tool": rest})),
        "act" => send(json!({"do": "act", "what": rest})),
        "undo" | "redo" | "disarm" | "cancel_open" | "lesson_next" | "lesson_leave" => send(json!({"do": what})),
        "lesson" => { desk(|d| d.fit = true); let at = state(|d| d.lessons.iter().find(|l| l["id"] == rest).map_or(0, |l| { let n = l["at"].as_u64().unwrap_or(0); if n as usize >= l["steps"].as_array().map_or(0, Vec::len) { 0 } else { n } })); send(json!({"do": "lesson", "id": rest, "at": at})) }
        "again" => { spawn_local(async { if let Err(e) = again().await { trouble(&e) } changed(); }) }
        "straight" => straight(),
        "set" => set(rest, value),
        "name" => send(json!({"do": "name", "name": rest, "value": value})),
        "text" => send(json!({"do": "text", "value": value})),
        "how" => send(json!({"do": "how", "how": rest})),
        "edge" => send(json!({"do": "act", "what": rest})),
        "select" => if let Ok(n) = rest.parse::<u64>() { send(json!({"do": "select", "step": n})) },
        "compare" => send(json!({"do": "compare", "on": rest == "on"})),
        "section" => send(crate::cut_open::command(rest, value)),
        // calls overtake each other: the number says which sheet is meant (cadkit: Session::new_sheet)
        "new" => { state(|d| d.along.clear()); send(json!({"do": "new", "sheet": desk(|d| { d.sheet += 1; d.sheet })})) }
        "save" => save_as("save_drawing", rest),
        "paper" => send(json!({"do": "paper_open", "letter": letter(), "material": with(|a| a.s.slots().first().and_then(|f| f["type"].as_str().map(str::to_string)).unwrap_or_default()), "date": today()})),
        "paper_close" => send(json!({"do": "paper_close"})),
        "paper_save" => save_as("paper_save", rest),
        "paper_set" => { let (k, v) = match rest.split_once(':') { Some((k, v)) => (k, v), None => (rest, match value { "true" => "on", "false" => "off", v => v }) }; send(json!({"do": "paper_set", "key": k, "value": v})) }
        "paper_fit" => { desk(|d| d.place = None); lay_paper() }
        "paper_closer" | "paper_farther" => { let r = state(|d| d.room); zoom_paper(if what == "paper_closer" { 1.5 } else { 1. / 1.5 }, (r.0 / 2., r.1 / 2.), (0., 0.)) }
        "edit" => edit(),
        "ready" => { let (k, v) = match rest.split_once(':') { Some(x) => x, None => (rest, value) }; state(|d| d.ready.choose(k, v)) }
        "ready-go" => {
            let (how, remember) = state(|d| (d.ready.how(), d.ready.remember));
            if remember && let Ok(Some(st)) = window().local_storage() { let _ = st.set_item(PREPARE, &how.to_string()); }
            state(|d| d.settled = remember);
            dialog(None);
            if let Some(m) = desk(|d| d.model.take()) { bring_in(m, how) }
        }
        "ask-again" => { if let Ok(Some(st)) = window().local_storage() { let _ = st.remove_item(PREPARE); } state(|d| d.settled = false) }
        "object" => object(rest.to_string()),
        "print" => print(false),
        "original" => print(true),
        // the box over a size
        "keys" => if was.1.as_ref().is_none_or(|k| k.key != rest) { type_in(rest, from) },
        "keys-set" => {
            let typed = el("d-key").map(|e| e.unchecked_into::<HtmlInputElement>().value()).unwrap_or_default();
            if let Some(k) = state(|d| d.keys.take()) { set(&k.key, &typed) }
        }
        _ => {}
    }
    render();
    true
}
/// A size, when it is another one than it was.
fn set(key: &str, value: &str) {
    let value = value.trim();
    let same = state(|d| d.v["values"].as_array().is_some_and(|l| l.iter().any(|x| x["key"] == key && x["value"] == value && x["formula"].is_null())));
    if value.is_empty() || same { return with(|a| a.anew = true) }
    send(json!({"do": "set", "key": key, "value": value}));
}
fn type_in(key: &str, tag: &Element) {
    let (r, s) = (tag.get_bounding_client_rect(), el("stage").map(|e| e.get_bounding_client_rect()));
    let at = s.map_or((0., 0.), |s| (r.left() + r.width() / 2. - s.left(), r.top() + r.height() / 2. - s.top()));
    state(|d| d.keys = Some(Keys { key: key.into(), at }));
    render();
    if let Some(i) = el("d-key").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) { let _ = i.focus(); i.select(); }
}
fn remove() {
    let what = state(|d| if d.v["pen"]["picked"] == true { "take" } else if d.v["pen"].is_object() || !d.v["actions"].as_array().is_some_and(|l| l.iter().any(|a| a == "remove")) { "" } else { "remove" });
    if !what.is_empty() { send(json!({"do": "act", "what": what})) }
}
/// The keys that mean something here; the others are the page's.
pub(super) fn key(e: &KeyboardEvent) -> bool {
    if !here() || with(|a| a.s.dialog.is_some()) { return false }
    match e.key().as_str() {
        "Enter" if doc().active_element().is_some_and(|x| x.id() == "d-key") => { act("d-keys-set", "", &doc().document_element().unwrap()); if let Some(v) = el("view") { let _ = v.unchecked_into::<HtmlElement>().focus(); } true }
        "Escape" => escape(),
        _ => false,
    }
}
/// Leaves what was begun, else lets go of what is selected. The part stays as it is.
fn escape() -> bool {
    if state(|d| d.keys.take().is_some() || std::mem::take(&mut d.combining)) { render(); if let Some(v) = el("view") { let _ = v.unchecked_into::<HtmlElement>().focus(); } return true }
    if typing() { return false }
    if state(|d| d.v["leaf"].is_object()) { send(json!({"do": "paper_close"})); return true }
    let what = state(|d| {
        let v = &d.v;
        if v["pen"].is_object() { (v["pen"]["tool"] != "move").then(|| json!({"do": "pen", "tool": "move"})) }
        else if v["armed"].is_string() { Some(json!({"do": "disarm"})) }
        else { (!matches!(v["selected"].as_str(), None | Some("none"))).then(|| json!({"do": "act", "what": "deselect"})) }
    });
    let Some(what) = what else { return false };
    send(what);
    true
}
/// A press on the picture: the engine finds out what is there.
pub(super) fn touched() {
    if state(|d| d.keys.take().is_some() | std::mem::take(&mut d.combining)) { render() }
    if desk(|d| d.sight.is_none()) { desk(|d| d.sight = d.all.and_then(|(l, h)| state(|s| design::in_sight(s, l, h)))); }
    changed();
}

// ---- to the plate, and files ------------------------------------------------------------------------------------------------------------------------

/// The part goes onto the plate, in the place of the one it was before. `original`: the model as it came.
fn print(original: bool) {
    job("Putting it on the plate", async move {
        crate::leaflet::fresh().await;
        // sizes that were typed a moment ago belong to it
        for _ in 0..500 { if desk(|d| d.sent == 0) { break } sleep(20).await; }
        let r = call("cad.print", json!({"original": original})).await?;
        refresh().await?;
        with(|a| a.changes += 1);
        show_tab(Tab::Prepare);
        look(json!({"do": "zoom_to", "name": "all", "room": 0.75}));
        if let Some(n) = design::lost(&r) { with_note(n) }
        say("The part is on the plate");
        // a lesson is over when its part is on the plate; the design from before comes back
        end_lesson().await
    });
}
fn choose() {
    if let Some(f) = el("design-file") { f.unchecked_into::<HtmlElement>().click(); }
}
/// Files that were chosen or dropped while the design tool is open: the first one goes straight into the open design.
pub(super) fn open(files: Vec<File>) {
    let Some(f) = files.into_iter().next() else { return };
    let name = f.name();
    let ending = name.rsplit_once('.').map_or("", |x| x.1).to_lowercase();
    if ending == "zip" { return with_note(Notice::new(Tone::Info, "Open the ZIP file on the plate first", "Under Prepare. From there each part of it can be changed here, with Edit.", &[])) }
    if !matches!(ending.as_str(), "dxf" | "svg") { if can_open(vec![f.clone()]).is_empty() { return render() } }
    else if f.size() < 1. { return with_note(Notice::new(Tone::Bad, "The file is empty", format!("{name} has no content."), &[])) }
    let (sheet, stage) = desk(|d| (d.sheet, d.stage));
    // a drawing needs no preparing
    if matches!(ending.as_str(), "dxf" | "svg") { desk(|d| d.fit = true); return read_in(f, sheet, stage, json!({})) }
    prepared(&name, 0, Waits::File(f, sheet, stage));
}
/// Easy and Intermediate prepare a model without a word, Pro asks what to do.
fn prepared(name: &str, triangles: u64, m: Waits) {
    if with(|a| a.s.mode() != Mode::Pro) { return bring_in(m, json!({})) }
    if let Some(how) = stored(PREPARE).and_then(|t| serde_json::from_str(&t).ok()) { state(|d| d.settled = true); return bring_in(m, how) }
    state(|d| d.ready = design::Ready { name: name.into(), triangles, file: matches!(m, Waits::File(..)), ..Default::default() });
    desk(|d| d.model = Some(m));
    dialog(Some(Dialog::Prepare));
}
fn bring_in(m: Waits, how: Value) {
    match m { Waits::File(f, sheet, stage) => read_in(f, sheet, stage, how), Waits::Part(n, o) => change(n, o, how) }
}
fn read_in(f: File, sheet: i64, stage: i64, mut how: Value) {
    let name = f.name();
    let ending = name.rsplit_once('.').map_or("", |x| x.1).to_lowercase();
    state(|d| d.doing = Some(format!("Opening {name}")));
    render();
    spawn_local(async move {
        // the engine tells what kind it is by the ending
        let path = format!("/in/design.{ending}");
        for (k, v) in [("path", json!(path)), ("name", json!(name)), ("sheet", json!(sheet)), ("stage", json!(stage))] { how[k] = v; }
        let r = async {
            let mut b = JsFuture::from(f.array_buffer()).await.map_err(|_| format!("{name} could not be read."))?;
            // STEP is read by a program of its own, as on the plate; nothing comes when it was canceled there
            if crate::step::is(&name) {
                let m = crate::step::meshes(&name, b, &f).await;
                with(|a| a.s.busy = None);
                match m? { Some(m) => b = m, None => return Ok(None) }
            }
            ask(vec![("type", "write".into()), ("path", path.as_str().into()), ("data", b.clone())], Some(b)).await?;
            call("cad.open_file", how).await.map(Some)
        }.await;
        let _ = ask(vec![("type", "remove".into()), ("path", path.into())], None).await;
        state(|d| d.doing = None);
        match r { Ok(Some(v)) => take(v), Ok(None) => render(), Err(e) => trouble(&e) }
        with(|a| a.done += 1);
        changed();
        render();
    });
}
fn next_sheet() -> i64 {
    desk(|d| { d.sheet += 1; d.sheet })
}
/// A lesson is over when another part is opened.
async fn end_lesson() -> Result<(), String> {
    let l = state(|d| d.v["lesson"].clone());
    if !l.is_object() { return Ok(()) }
    let last = l["at"].as_u64().unwrap_or(0) + 1 >= l["of"].as_u64().unwrap_or(0);
    ask_it(json!({"do": if last { "lesson_next" } else { "lesson_leave" }})).await
}
/// A part of the plate comes here to be changed; "Print this" puts it back in its place.
fn edit() {
    let one = with(|a| design::to_edit(&a.s));
    let Some((n, o)) = one else { return with_note(Notice::new(Tone::Info, "Which part shall be changed?", "Choose one, then press Edit.", &[])) };
    prepared(o["name"].as_str().unwrap_or("The part"), o["facets"].as_u64().unwrap_or(0), Waits::Part(n, o.clone()));
}
fn change(n: usize, o: Value, mut how: Value) {
    job("Opening it in the design tool", async move {
        prepare().await?;
        end_lesson().await?;
        state(|d| d.along = design::goes_along(&o));
        (how["sheet"], how["obj"]) = (next_sheet().into(), n.into());
        let v = call("cad.edit", how).await?;
        desk(|d| d.fit = true);
        show_tab(Tab::Design);
        if v.is_object() { take(v) }
        Ok(())
    });
}
/// A design that comes as it is (a maker's), in the design tool.
pub(super) async fn open_design(about: Value) -> Result<(), String> {
    // (the tool gets ready first: else what it kept from the last time would come over this)
    prepare().await?;
    end_lesson().await?;
    state(|d| d.along.clear());
    desk(|d| d.fit = true);
    ask_it(json!({"do": "object", "design": about["design"], "sheet": next_sheet()})).await?;
    show_tab(Tab::Design);
    guide_look();
    Ok(())
}
/// "Change it": a useful object as a design with its steps.
fn object(id: String) {
    let Some((entry, _)) = with(|a| learn::object(&a.s, &id)) else { return };
    let Some(file) = entry["design"].as_str().map(str::to_string) else { return };
    // what was typed on its card goes along
    let typed = match with(|a| if a.s.sizes.open == id { crate::sizes::about(&entry, &a.s.sizes, a.s.unit()) } else { Ok(None) }) { Ok(q) => q, Err(w) => { with(|a| a.s.sizes.said = w); return render() } };
    job("Opening it in the design tool", async move {
        let url = with(|a| format!("{}{file}", a.base));
        let got = async { let r: web_sys::Response = JsFuture::from(window().fetch_with_str(&url)).await.ok()?.unchecked_into(); if !r.ok() { return None } JsFuture::from(r.array_buffer().ok()?).await.ok() }.await.ok_or("The design could not be fetched. Is there a network?")?;
        let path = "/in/object.json";
        ask(vec![("type", "write".into()), ("path", path.into()), ("data", got.clone())], Some(got)).await?;
        prepare().await?;
        end_lesson().await?;
        state(|d| d.along.clear());
        desk(|d| d.fit = true);
        let mut q = json!({"do": "object", "path": path, "sheet": next_sheet()});
        if let Some(t) = typed { for k in ["sizes", "texts"] { q[k] = t[k].clone(); } }
        let r = ask_it(q).await;
        let _ = ask(vec![("type", "remove".into()), ("path", path.into())], None).await;
        r?;
        show_tab(Tab::Design);
        guide_look();
        Ok(())
    });
}

/// The drawing as a file, or the sheet of paper.
fn save_as(what: &'static str, kind: &str) {
    let kind = kind.to_string();
    let title = state(|d| d.v["title"].as_str().filter(|t| !t.is_empty()).unwrap_or("Drawing").replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_"));
    let name = format!("{title}.{kind}");
    let promise = where_to(&name, "Drawing", match kind.as_str() { "pdf" => "application/pdf", "svg" => "image/svg+xml", _ => "image/vnd.dxf" });
    spawn_local(async move {
        let Some(to) = super::answered(promise).await else { return };
        let r = async {
            let path = "/out/drawing";
            call("cad.call", json!({"do": what, "kind": kind, "letter": letter(), "path": path})).await?;
            let data = ask(vec![("type", "read".into()), ("path", path.into()), ("remove", true.into())], None).await?;
            hand_out(to, &data, &name).await
        }.await;
        if let Err(e) = r { trouble(&e) }
    });
}
fn letter() -> bool {
    paper::letter(&text(&get(&window(), "navigator"), "language"))
}
fn today() -> String {
    let d = js_sys::Date::new_0();
    format!("{}-{:02}-{:02}", d.get_full_year(), d.get_month() + 1, d.get_date())
}

// ---- the sheet of paper ------------------------------------------------------------------------------------------------------------------------------

fn sheet_and_room() -> ((f64, f64), (f64, f64)) {
    state(|d| (paper::size(&d.paper), d.room))
}
/// Puts the sheet where it lies now.
fn lay_paper() {
    let Some(m) = el("marks") else { return };
    let open = here() && state(|d| d.v["leaf"].is_object());
    let _ = m.class_list().toggle_with_force("paper", open);
    if !open { return }
    if sheet_and_room().1.0 <= 0. { return }
    let p = place_now();
    let st = m.unchecked_ref::<HtmlElement>().style();
    for (k, v) in [("--k", format!("{:.4}", p.k)), ("--x", format!("{:.1}px", p.x)), ("--y", format!("{:.1}px", p.y))] { let _ = st.set_property(k, &v); }
}
fn place_now() -> Place {
    // below the tools and what is said
    let ((sheet, room), top) = (sheet_and_room(), state(|d| d.top));
    desk(|d| d.place).unwrap_or_else(|| { let p = Place::fit(sheet, (room.0, (room.1 - top).max(80.))); Place { y: p.y + top, ..p } })
}
fn zoom_paper(by: f64, around: (f64, f64), way: (f64, f64)) {
    let (sheet, room) = sheet_and_room();
    let p = place_now().moved(by, around, way, sheet, room);
    desk(|d| d.place = Some(p));
    lay_paper();
}
/// One finger moves the sheet, two or the wheel bring it closer, a touch chooses a line.
pub(super) fn start() {
    let Some(m) = el("marks") else { return };
    let at = |x: f64, y: f64| el("stage").map_or((0., 0.), |s| { let r = s.get_bounding_client_rect(); (x - r.left(), y - r.top()) });
    let on_paper = |e: &JsValue| e.unchecked_ref::<Event>().target().and_then(|t| t.dyn_into::<Element>().ok()).is_some_and(|t| t.closest("#marks.paper").ok().flatten().is_some());
    for (k, n) in [("pointerdown", 0), ("pointermove", 1), ("pointerup", 2), ("pointercancel", 3)] {
        listen(&m, k, true, move |e| {
            if !on_paper(&e) { return }
            let p: &PointerEvent = e.unchecked_ref();
            let (id, q) = (p.pointer_id(), at(f64::from(p.client_x()), f64::from(p.client_y())));
            match n {
                0 => {
                    if let Some(m) = el("marks") { let _ = m.set_pointer_capture(id); }
                    desk(|d| { d.fingers.retain(|f| f.0 != id); if d.fingers.is_empty() { (d.far, d.two) = (0., false); } d.fingers.push((id, q.0, q.1)); d.two |= d.fingers.len() > 1; })
                }
                1 => {
                    let Some((before, now)) = desk(|d| { let before = d.fingers.clone(); let f = d.fingers.iter_mut().find(|f| f.0 == id)?; d.far += (q.0 - f.1).hypot(q.1 - f.2); (f.1, f.2) = q; Some((before, d.fingers.clone())) }) else { return };
                    if !desk(|d| d.two || d.far > 8.) { return }
                    let middle = |l: &[(i32, f64, f64)]| (l.iter().map(|f| f.1).sum::<f64>() / l.len() as f64, l.iter().map(|f| f.2).sum::<f64>() / l.len() as f64);
                    let wide = |l: &[(i32, f64, f64)]| if l.len() > 1 { (l[0].1 - l[1].1).hypot(l[0].2 - l[1].2).max(1.) } else { 1. };
                    let (a, b) = (middle(&before), middle(&now));
                    zoom_paper(wide(&now) / wide(&before), a, (b.0 - a.0, b.1 - a.1));
                }
                _ => {
                    let tap = desk(|d| { let was = d.fingers.iter().any(|f| f.0 == id); d.fingers.retain(|f| f.0 != id); was && n == 2 && d.fingers.is_empty() && !d.two && d.far <= 8. });
                    if tap && with(|a| a.s.mode() != Mode::Easy) { let (x, y, reach) = place_now().on_paper(q, sheet_and_room().0); send(json!({"do": "paper_touch", "x": x, "y": y, "reach": reach})) }
                }
            }
        });
    }
    listen(&m, "wheel", false, move |e| if on_paper(&e) {
        let w: &WheelEvent = e.unchecked_ref();
        w.prevent_default();
        zoom_paper((-w.delta_y() / 600.).exp(), at(f64::from(w.client_x()), f64::from(w.client_y())), (0., 0.));
    });
}
