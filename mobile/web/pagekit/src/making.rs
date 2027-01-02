//! What a press in a maker does, and how the page keeps in step with the engine. What there is to see is in `maker.rs`. A part of `page` (declared there),
//! so that it may use its helpers. Nothing of what is typed is kept or written anywhere.
use super::*;
use super::gallery;
use crate::maker::{self, Make};

/// What nobody sees of the open maker.
#[derive(Default)]
struct Bench {
    open: bool,
    /// every opening has its number, so that what waited for an older one ends
    round: u32,
    /// counts what is asked for; the engine stops working on an older one
    wanted: u64,
    /// the size the view was set to
    seen: Vec<f64>,
    /// the frame of the picture is dragged: which sides, where from, and how the frame was
    frame: Option<Frame>,
}
#[derive(Clone, Copy)]
struct Frame {
    id: i32,
    sides: [bool; 4],
    from: (f64, f64),
    was: [f64; 4],
    now: [f64; 4],
}
thread_local! { static BENCH: RefCell<Bench> = RefCell::new(Bench::default()); }
fn bench<R>(f: impl FnOnce(&mut Bench) -> R) -> R {
    BENCH.with(|d| f(&mut d.borrow_mut()))
}
fn state<R>(f: impl FnOnce(&mut Make) -> R) -> R {
    with(|a| f(&mut a.s.make))
}
pub(super) fn here() -> bool {
    with(|a| a.s.tab == Tab::Make && a.s.phase == Phase::Ready)
}
fn trouble(e: &str) {
    if e == "stopped" { return }
    let (first, rest) = e.split_once(". ").unwrap_or((e, ""));
    with(|a| { a.s.notices.retain(|n| n.tone != Tone::Bad); a.s.notices.push(Notice::new(Tone::Bad, first, rest, &[])); });
    render();
}

/// The maker was left for another workspace: everything about it is forgotten. Called whenever the page is drawn.
pub(super) fn follow() {
    if !bench(|b| b.open) || here() { return }
    bench(|b| { b.open = false; b.round += 1; });
    state(|m| *m = Make::default());
    look(json!({"do": "design", "on": false}));
    designing::whole_view();
    let designs = with(|a| a.s.tab == Tab::Design);
    if with(|a| a.s.phase == Phase::Ready) { spawn_local(async move { let _ = call("cad.call", json!({"do": "make_close"})).await; if !designs { let _ = call("cad.view", json!({"on": false})).await; } look(json!({"do": "redraw"})); }); }
}
/// The engine is gone.
pub(super) fn gone() {
    bench(|b| { b.open = false; b.round += 1; });
    state(|m| *m = Make::default());
}

async fn open(id: String) -> Result<(), String> {
    with(|a| a.s.make = Make { working: Some("One moment".into()), ..Default::default() });
    show_tab(Tab::Make);
    let round = bench(|b| { b.open = true; b.round += 1; b.seen.clear(); b.round });
    look(json!({"do": "design", "on": true, "scale": size().2}));
    call("cad.view", json!({"on": true})).await?;
    units().await?;
    // what it is printed with. While something else is worked on the maker does not wait for that
    let (told, late) = (Promise::new(&mut |ok, _| spawn_local(async move { let _ = call("cad.print_with", json!({})).await; let _ = ok.call0(&JsValue::NULL); })), Promise::new(&mut |ok, _| { let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(&ok, 500); }));
    let _ = JsFuture::from(Promise::race(&Array::of2(&told, &late))).await;
    let v = call("cad.call", json!({"do": "make_open", "id": id})).await?;
    if bench(|b| b.round != round) { return Ok(()) }
    state(|m| m.working = None);
    look(json!({"do": "view", "name": "bench"}));
    // what was chosen for this printer the last time
    let kept: Vec<(String, String)> = v["fields"].as_array().into_iter().flatten().filter(|f| f["remember"] == true).filter_map(|f| {
        let key = f["key"].as_str()?;
        recall(&id, key).filter(|x| Some(x.as_str()) != f["value"].as_str()).map(|x| (key.to_string(), x))
    }).collect();
    take(v).await;
    for (key, value) in kept { take(call("cad.call", json!({"do": "make_set", "key": key, "value": value})).await?).await; }
    changed();
    Ok(())
}
/// Where an answer that is kept for the printer lies.
fn kept_at(maker: &str, key: &str) -> String {
    let printer = with(|a| a.s.choice.model.clone());
    format!("oneslicer.maker.{maker}.{key}.{printer}")
}
fn recall(maker: &str, key: &str) -> Option<String> {
    window().local_storage().ok().flatten()?.get_item(&kept_at(maker, key)).ok().flatten()
}
fn note(key: &str, value: &str) {
    let Some(maker) = state(|m| m.v["fields"].as_array().into_iter().flatten().any(|f| f["key"] == key && f["remember"] == true).then(|| m.v["maker"]["id"].as_str().unwrap_or("").to_string())) else { return };
    if let Ok(Some(s)) = window().local_storage() { let _ = s.set_item(&kept_at(&maker, key), value); }
}
async fn units() -> Result<(), String> {
    call("cad.call", json!({"do": "units", "inches": with(|a| a.s.unit() == Unit::Inch)})).await.map(|_| ())
}

/// One thing was chosen: the engine takes it over, and a moment after the last one it makes the thing anew.
fn tell_it(c: Value) {
    let build = c["do"] != "make_light";
    spawn_local(async move {
        match call("cad.call", c).await {
            Ok(v) => { take(v).await; if build { changed() } }
            Err(e) => { trouble(&e); with(|a| a.anew = true); if let Ok(v) = call("cad.call", json!({"do": "make_show"})).await { take(v).await } }
        }
    });
}
fn changed() {
    let (n, round) = bench(|b| { b.wanted += 1; (b.wanted, b.round) });
    spawn_local(async move {
        sleep(90).await;
        if bench(|b| b.wanted != n || b.round != round) { return }
        // beside the line of commands: what is worked on now is not wanted any more
        let _ = call("make.hurry", json!({"number": n})).await;
        spawn_local(async move { sleep(500).await; if bench(|b| b.wanted == n && b.round == round) && state(|m| m.v["stale"] == true) { state(|m| m.working = Some("Making it".into())); render() } });
        let r = call("cad.call", json!({"do": "make_build", "number": n})).await;
        if bench(|b| b.round != round) { return }
        state(|m| if m.working.as_deref() == Some("Making it") { m.working = None });
        match r { Ok(v) => take(v).await, Err(e) => trouble(&e) }
        with(|a| a.done += 1);
        render();
    });
}
async fn take(v: Value) {
    if !v["maker"].is_object() { return }
    let number = v["picture"]["number"].as_u64().unwrap_or(0);
    if number != state(|m| m.number) {
        let small = if number > 0 { call("cad.call", json!({"do": "make_small"})).await.unwrap_or(Value::Null) } else { Value::Null };
        state(|m| { m.number = number; m.small = small["png"].as_str().map(|p| format!("data:image/png;base64,{p}")).unwrap_or_default(); });
    }
    // letters for the words below a code are fetched once
    if v["wrong"]["msg"] == "The letters are not there." { letters() }
    let size: Vec<f64> = v["size"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
    let new = v["ready"] == true && bench(|b| { let new = b.seen.len() != size.len() || b.seen.iter().zip(&size).any(|(a, b)| (a - b).abs() > 0.12 * a.max(1.)); if new { b.seen = size } new });
    state(|m| m.v = v);
    if !here() { return }
    render();
    designing::measure();
    look(if new { json!({"do": "zoom_to", "name": "all"}) } else { json!({"do": "redraw"}) });
}

fn letters() {
    if state(|m| m.working.is_some()) { return }
    state(|m| m.working = Some("Fetching the letters".into()));
    spawn_local(async {
        let r = designing::fetch_letters().await;
        state(|m| m.working = None);
        match r { Ok(true) => changed(), Ok(false) => {} Err(e) => trouble(&e) }
        render();
    });
}

/// A slider was let go, or a word is typed: its panel may be drawn again.
pub(super) fn let_go() {
    if with(|a| std::mem::take(&mut a.held)) { with(|a| a.anew = true); render() }
}
/// Are these files for the open maker? Everything else that is dropped goes onto the plate, as ever.
pub(super) fn takes(files: &[File]) -> bool {
    here() && state(|m| m.v["maker"]["takes_picture"] == true) && files.first().is_some_and(|f| {
        let (kind, name) = (f.type_(), f.name().to_lowercase());
        kind.starts_with("image/") && !kind.contains("svg") || [".jpg", ".jpeg", ".png", ".webp"].iter().any(|e| name.ends_with(e))
    })
}
/// A press on something of a maker. False: it was not.
pub(super) fn act(what: &str, value: &str, from: &Element) -> bool {
    let Some(what) = what.strip_prefix("m-") else { return false };
    let (what, rest) = what.split_once(':').unwrap_or((what, ""));
    match what {
        "open" => {
            if with(|a| a.s.phase != Phase::Ready) { with_note(Notice::new(Tone::Info, "The engine is on its way", "Try again in a moment.", &[])); return true }
            // (not in the line of jobs: a maker can be opened while the slicer works)
            gallery::used(rest);
            let id = rest.to_string();
            spawn_local(async move { if let Err(e) = open(id).await { state(|m| m.working = None); trouble(&e) } });
        }
        "close" => show_tab(Tab::Models),
        "edit" => job("Opening it in the design tool", async {
            let about = call("cad.call", json!({"do": "make_design"})).await?;
            designing::open_design(about).await?;
            Ok(())
        }),
        "set" => { note(rest, value); tell_it(json!({"do": "make_set", "key": rest, "value": value})) }
        "live" => {
            // a slider that is held stays the one it is: its panel is drawn anew when it is let go
            if from.dyn_ref::<HtmlInputElement>().is_some_and(|i| i.type_() == "range") {
                with(|a| a.held = true);
                if let Some(o) = el(&format!("m-{rest}-now")) { o.set_text_content(Some(&format!("{value} {}", from.get_attribute("data-unit").unwrap_or_default()))) }
            }
            tell_it(json!({"do": "make_set", "key": rest, "value": value}))
        }
        "pick" => if let Some((k, v)) = rest.split_once(':') { note(k, v); tell_it(json!({"do": "make_set", "key": k, "value": v})) },
        "turn" => tell_it(json!({"do": "make_turn", "how": rest})),
        "light" => tell_it(json!({"do": "make_light", "on": state(|m| m.v["light"] != true)})),
        "fit" => { look(json!({"do": "view", "name": "bench"})); look(json!({"do": "zoom_to", "name": "all"})) }
        "sample" => tell_it(json!({"do": "make_sample"})),
        "choose" => if let Some(f) = el("m-file") { f.unchecked_into::<HtmlElement>().click() },
        "print" => job("Putting it on the plate", async {
            let r = call("make.put", json!({})).await?;
            refresh().await?;
            with(|a| a.changes += 1);
            show_tab(Tab::Prepare);
            look(json!({"do": "zoom_to", "name": "all", "room": 0.75}));
            if let Some((title, text)) = maker::said(&r["made"]) { with_note(Notice::new(Tone::Info, title, text, &[])) }
            say("It is on the plate");
            Ok(())
        }),
        _ => {}
    }
    true
}
/// The switch for mm and inches was used while a maker is open.
pub(super) fn units_changed() {
    if here() { spawn_local(async { if units().await.is_ok() && let Ok(v) = call("cad.call", json!({"do": "make_show"})).await { with(|a| a.anew = true); take(v).await } }) }
}

/// A picture that was chosen or dropped. Large ones are made smaller while they are read.
pub(super) fn picture(files: Vec<File>) {
    let Some(f) = files.into_iter().next() else { return };
    if f.size() > 150e6 { return trouble("This picture is too large. Up to 150 MB can be read.") }
    state(|m| m.working = Some("Reading the picture".into()));
    render();
    spawn_local(async move {
        let path = "/in/picture";
        let r = async {
            let b = JsFuture::from(f.array_buffer()).await.map_err(|_| "This picture can't be read.".to_string())?;
            ask(vec![("type", "write".into()), ("path", path.into()), ("data", b.clone())], Some(b)).await?;
            call("cad.call", json!({"do": "make_picture", "path": path, "name": f.name()})).await
        }.await;
        let _ = ask(vec![("type", "remove".into()), ("path", path.into())], None).await;
        state(|m| m.working = None);
        match r { Ok(v) => { take(v).await; changed() } Err(e) => trouble(&e) }
        render();
    });
}

/// A curve is drawn with a finger: the picture of it follows at once, the maker hears of it when the finger is lifted.
fn curves() {
    thread_local!(static HELD: std::cell::RefCell<Option<(i32, Vec<f64>, Option<usize>)>> = const { std::cell::RefCell::new(None) });
    fn pad(p: &PointerEvent) -> Option<(f64, f64)> {
        el("m-curve").map(|c| { let r = c.get_bounding_client_rect(); ((f64::from(p.client_x()) - r.left()) / r.width().max(1.), (f64::from(p.client_y()) - r.top()) / r.height().max(1.)) })
    }
    fn follow(p: &PointerEvent) {
        HELD.with_borrow_mut(|h| {
            let Some((id, values, last)) = h.as_mut().filter(|h| h.0 == p.pointer_id()) else { return };
            let (Some((x, y)), _) = (pad(p), id) else { return };
            *last = Some(crate::maker::drawn_to(values, *last, x, y));
            if let Some(c) = el("m-curve") { c.set_inner_html(&crate::maker::curve(values)) }
        });
    }
    listen(&doc(), "pointerdown", true, |e| {
        let p: &PointerEvent = e.unchecked_ref();
        let Some(c) = p.target().and_then(|t| t.dyn_into::<Element>().ok()).and_then(|t| t.closest("#m-curve").ok().flatten()) else { return };
        let values = crate::maker::places(&c.get_attribute("data-value").unwrap_or_default());
        if values.is_empty() { return }
        let _ = c.set_pointer_capture(p.pointer_id());
        with(|a| a.held = true);
        HELD.set(Some((p.pointer_id(), values, None)));
        follow(p);
    });
    listen(&doc(), "pointermove", true, |e| follow(e.unchecked_ref()));
    for k in ["pointerup", "pointercancel"] {
        listen(&doc(), k, true, |e| {
            let p: &PointerEvent = e.unchecked_ref();
            let Some((_, values, _)) = HELD.with_borrow_mut(|h| h.take_if(|h| h.0 == p.pointer_id())) else { return };
            let Some(key) = el("m-curve").and_then(|c| c.get_attribute("data-key")) else { return };
            let value = values.iter().map(f64::to_string).collect::<Vec<_>>().join(",");
            tell_it(json!({"do": "make_set", "key": key, "value": value}))
        });
    }
}

/// The frame on the picture is dragged: a side, a corner, or all of it. And a picture out of the clipboard.
pub(super) fn start() {
    listen(&doc(), "paste", true, |e| {
        let files: Vec<File> = get(&get(&e, "clipboardData"), "files").dyn_into::<web_sys::FileList>().map(|l| (0..l.length()).filter_map(|i| l.get(i)).collect()).unwrap_or_default();
        if takes(&files) { picture(files) }
    });
    curves();
    let at = |e: &PointerEvent| el("m-crop").map(|c| { let r = c.get_bounding_client_rect(); ((f64::from(e.client_x()) - r.left()) / r.width().max(1.), (f64::from(e.client_y()) - r.top()) / r.height().max(1.), r.width(), r.height()) });
    listen(&doc(), "pointerdown", true, move |e| {
        let p: &PointerEvent = e.unchecked_ref();
        if p.target().and_then(|t| t.dyn_into::<Element>().ok()).is_none_or(|t| t.closest("#m-crop").ok().flatten().is_none()) { return }
        let Some((x, y, w, h)) = at(p) else { return };
        let was: [f64; 4] = state(|m| std::array::from_fn(|i| m.v["picture"]["crop"][i].as_f64().unwrap_or(0.)));
        let [l, t, r, b] = was;
        let near = |d: f64, side: f64| (d * side).abs() < 26.;
        let (beside, below) = (y > t - 26. / h && y < b + 26. / h, x > l - 26. / w && x < r + 26. / w);
        let first = |a: f64, b: f64| a.abs() <= b.abs();
        let sides = [beside && near(x - l, w) && first(x - l, x - r), below && near(y - t, h) && first(y - t, y - b), beside && near(x - r, w) && !first(x - l, x - r), below && near(y - b, h) && !first(y - t, y - b)];
        if !sides.contains(&true) && !(x > l && x < r && y > t && y < b) { return }
        if let Some(c) = el("m-crop") { let _ = c.set_pointer_capture(p.pointer_id()); }
        with(|a| a.held = true);
        bench(|b| b.frame = Some(Frame { id: p.pointer_id(), sides, from: (x, y), was, now: was }));
    });
    listen(&doc(), "pointermove", true, move |e| {
        let p: &PointerEvent = e.unchecked_ref();
        let Some(f) = bench(|b| b.frame).filter(|f| f.id == p.pointer_id()) else { return };
        let Some((x, y, ..)) = at(p) else { return };
        let ([l, t, r, b], dx, dy) = (f.was, x - f.from.0, y - f.from.1);
        let now = if f.sides.contains(&true) {
            [if f.sides[0] { (l + dx).clamp(0., r - 0.05) } else { l }, if f.sides[1] { (t + dy).clamp(0., b - 0.05) } else { t }, if f.sides[2] { (r + dx).clamp(l + 0.05, 1.) } else { r }, if f.sides[3] { (b + dy).clamp(t + 0.05, 1.) } else { b }]
        } else { let (dx, dy) = (dx.clamp(-l, 1. - r), dy.clamp(-t, 1. - b)); [l + dx, t + dy, r + dx, b + dy] };
        bench(|b| if let Some(f) = &mut b.frame { f.now = now });
        if let Some(i) = el("m-frame") { let s = i.unchecked_into::<HtmlElement>().style(); for (k, v) in [("left", now[0]), ("top", now[1]), ("width", now[2] - now[0]), ("height", now[3] - now[1])] { let _ = s.set_property(k, &format!("{:.2}%", v * 100.)); } }
    });
    for k in ["pointerup", "pointercancel"] {
        listen(&doc(), k, true, move |e| {
            let p: &PointerEvent = e.unchecked_ref();
            let Some(f) = bench(|b| b.frame.take_if(|f| f.id == p.pointer_id())) else { return };
            if f.now != f.was { tell_it(json!({"do": "make_crop", "crop": f.now})) }
        });
    }
}
