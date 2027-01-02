//! The editor for a surface that is unwrapped (`UVEditorPane.kt`): the pieces of the surface laid flat over the texture, to be moved, turned, sized,
//! joined and cut. What happens is decided by the engine (`texdisp.uv`); the page draws what it answers and passes the pointer on.
//! One finger is the left button, two move and enlarge the picture, a long press is the right button and turns a piece.
use crate::{draw::icon, extra::*, state::State, units, words::escape as esc};
use std::fmt::Write;

/// the engine's numbers of what the buttons do
const FRAME: u8 = 0;
const SNAP: u8 = 1;
const AVERAGE: u8 = 2;
const CUT: u8 = 3;
const JOIN: u8 = 5;
const UNJOIN: u8 = 6;
const UNWRAP: u8 = 7;
const ANGLE: u8 = 8;
const CONNECT: u8 = 9;
const SELECT: u8 = 10;
const SEAMS: u8 = 11;
const PATH: u8 = 12;
const CLEAR_SEAMS: u8 = 13;
const CLEAR_EDITS: u8 = 14;
const BACKGROUND: u8 = 15;
const CLOSE: u8 = 17;

fn tool(id: &str, does: &str, name: &str, on: Option<bool>, can: bool) -> String {
    let tip = TIPS.iter().find(|t| t.0 == id).map_or(String::new(), |t| format!(r#" title="{}""#, t.1));
    format!(r#"<button id="uv-{id}" data-do="x:uv:{does}"{tip}{}{}>{}</button>"#, on.map_or(String::new(), |b| format!(r#" aria-pressed="{b}""#)), if can { "" } else { " disabled" }, esc(name))
}
/// The program's own words on what is not plain from the name.
const TIPS: [(&str, &str); 11] = [
    ("connect", "Lay the unwrap out as a connected net: pieces that share an edge are unfolded next to each other"),
    ("seams", "Click edges on the model to cut the unwrap along them"), ("path", "Click a start point and then an end point instead of every edge"), ("clear-seams", "Remove every seam marked on this layer"),
    ("average", "Give every island the same texel density"), ("cut", "Split the selected island across its long axis"), ("join", "Unfold the selected island onto its nearest neighbour along their shared edge"),
    ("unjoin", "Send the selected island back to its own packed position"), ("clear-edits", "Discard all manual vertex and edge moves"), ("snap", "Stick islands together when dragging one against another"),
    ("add", "A press adds to what is chosen, like Shift"),
];

/// What stands over the drawing.
pub fn head(s: &State) -> String {
    let p = &s.info["uv"];
    let (layer, islands, picked) = (b(p, "has_layer"), b(p, "has_islands"), p["selected"].as_i64().unwrap_or(-1) >= 0);
    let mut o = format!(r#"<header><b>{}</b>{}<button class="quiet square" id="uv-close" data-do="x:uv:cmd:{CLOSE}" aria-label="Close the UV editor" title="Close">{}</button></header>"#,
        if layer { esc(t(p, "layer_name")) } else { "No layer mapped with Unwrap".into() }, if layer { format!("<small>{} tile</small>", units::said(f(p, "tile_mm"), s.unit(), 1)) } else { String::new() }, icon("close"));
    let group = |name: &str, what: &str| format!(r#"<div role="group" aria-label="{name}">{what}</div>"#);
    let mut a = String::new();
    let _ = write!(a, r#"<button id="uv-unwrap" class="{}" data-do="x:uv:cmd:{UNWRAP}"{}>Unwrap</button>"#, if b(p, "stale") || !b(p, "unwrapped") { "due" } else { "" }, if layer { "" } else { " disabled" });
    let angle = f(p, "seam_angle").round();
    let _ = write!(a, r#"<span class="uv-angle">Seam angle{}<output id="uv-angle">{angle}&#176;</output>{}</span>"#, tool("less", &format!("cmd:{ANGLE}:{}", (angle - 5.).max(5.)), "\u{2212}", None, layer && angle > 5.), tool("more", &format!("cmd:{ANGLE}:{}", (angle + 5.).min(90.)), "+", None, layer && angle < 90.));
    a += &tool("connect", &format!("cmd:{CONNECT}:{}", u8::from(!b(p, "connect"))), "Connect islands", Some(b(p, "connect")), layer);
    let ground = p["background"].as_i64().unwrap_or(0);
    let grounds: String = ["Height", "Checker", "Distortion"].iter().enumerate().map(|(i, n)| tool(&format!("bg-{i}"), &format!("cmd:{BACKGROUND}:{i}"), n, Some(ground == i as i64), layer)).collect();
    let mode = p["select_mode"].as_i64().unwrap_or(0);
    let modes: String = ["Island", "Vertex", "Edge"].iter().enumerate().map(|(i, n)| tool(&format!("mode-{i}"), &format!("cmd:{SELECT}:{i}"), n, Some(mode == i as i64), islands)).collect();
    let marks = b(p, "mark_seams");
    let seams = tool("seams", &format!("cmd:{SEAMS}:{}", u8::from(!marks)), "Mark seams", Some(marks), layer)
        + &tool("path", &format!("cmd:{PATH}:{}", u8::from(!b(p, "seam_path"))), "Path", Some(b(p, "seam_path")), layer && marks)
        + &tool("clear-seams", &format!("cmd:{CLEAR_SEAMS}"), "Clear seams", None, layer && b(p, "has_seams"));
    let own = tool("add", "add", "Add", Some(s.texture.add), islands)
        + &tool("turn", "key:82", "Rotate", None, islands && picked && mode == 0)
        + &tool("size", "key:83", "Scale", None, islands && picked && mode == 0)
        + &tool("average", &format!("cmd:{AVERAGE}"), "Average scale", None, islands)
        + &tool("cut", &format!("cmd:{CUT}"), "Cut", None, islands && picked)
        + &tool("join", &format!("cmd:{JOIN}"), "Join", None, islands && picked)
        + &tool("unjoin", &format!("cmd:{UNJOIN}"), "Unjoin", None, islands && picked)
        + &tool("clear-edits", &format!("cmd:{CLEAR_EDITS}"), "Clear UV edits", None, layer && b(p, "has_uv_edits"));
    let look = tool("snap", &format!("cmd:{SNAP}"), "Snap", Some(b(p, "snap")), islands) + &tool("frame", &format!("cmd:{FRAME}"), "Frame all", None, islands);
    let _ = write!(o, r#"<div class="uv-bar">{}{}{}{}{}{}</div>"#, group("Unwrap", &a), group("Behind it", &grounds), group("What a press chooses", &modes), group("Seams", &seams), group("The chosen piece", &own), group("View", &look));
    o
}
pub fn foot(s: &State) -> String {
    format!("<span>{}</span><small>{}</small>", esc(s.texture.uv["status"].as_str().unwrap_or("")), esc(t(&s.info["uv"], "stats")))
}

/// How far apart the lines of the grid are: between 4 and 40 in the picture.
pub fn grid(half: f64) -> f64 {
    let (span, mut step) = (2. * half, 1.);
    while step > 0.01 && span / step > 40. { step *= 2. }
    while span / step < 4. { step *= 0.5 }
    step
}
/// The wheel of the program's mouse for two fingers that went from one distance to another.
pub fn wheel(from: f64, to: f64) -> f64 {
    120. * (to / from).ln() / -(0.9f64.ln())
}

#[cfg(target_arch = "wasm32")]
pub mod run {
    use super::*;
    use crate::page::*;
    use serde_json::{Value, json};
    use std::{cell::RefCell, collections::VecDeque};
    use wasm_bindgen::{JsCast, JsValue};
    use web_sys::{CanvasRenderingContext2d as Pen, HtmlCanvasElement, Path2d, PointerEvent, WheelEvent};

    const GROUND: &str = "#292929";
    const OUTSIDE: &str = "rgb(41 41 41 / .72)";
    const GRID: &str = "rgb(255 255 255 / .08)";
    const HALO: &str = "#0f0f12";
    const TILE: &str = "#b3b3b8";
    const WIRE: &str = "rgb(255 255 255 / .3)";
    const WIRE_SHADOW: &str = "rgb(0 0 0 / .35)";
    const BOUNDARY: &str = "#ededf0";
    const HOVER: &str = "#b8faed";
    const HOVER_FILL: &str = "rgb(255 255 255 / .12)";
    const CHOSEN_FILL: &str = "rgb(38 217 191 / .24)";
    const CHOSEN_WIRE: &str = "rgb(140 255 235 / .55)";
    const CHOSEN: &str = "#29e6c7";
    const DIAL: &str = "rgb(255 217 51 / .9)";

    /// What the engine told last, and what the fingers are doing.
    #[derive(Default)]
    struct Pane {
        /// which lists of triangles these are
        shape: u64,
        tris: Vec<[usize; 3]>,
        island: Vec<i64>,
        edges: Vec<[usize; 2]>,
        /// the picture behind it: which one, and the picture
        ground: (i64, String),
        picture: Option<JsValue>,
        /// orders to the engine, one after the other; only the last of several moves is kept
        waiting: VecDeque<Value>,
        sending: bool,
        fingers: Vec<(i32, f64, f64)>,
        /// 0: left button, 1: two fingers, 2: right button
        way: u8,
        moved: f64,
        press: u32,
        size: (f64, f64),
        /// what stands over and under the drawing
        head: String,
        foot: String,
    }
    thread_local! { static PANE: RefCell<Pane> = RefCell::default(); }
    fn pane<R>(f: impl FnOnce(&mut Pane) -> R) -> R { PANE.with_borrow_mut(f) }
    fn canvas() -> Option<HtmlCanvasElement> { el("uv-canvas")?.dyn_into().ok() }

    /// The editor is there exactly as long as the engine has it open and the tool is in sight.
    pub fn follow() {
        let open = with(|a| a.s.tool == crate::texture::TOOL && a.s.tab == crate::state::Tab::Prepare && a.s.info["uv"].is_object());
        let there = el("uv");
        if !open {
            if let Some(e) = there { e.remove(); pane(|p| *p = Pane::default()); with(|a| a.s.texture.uv = Value::Null); }
            return
        }
        if there.is_none() {
            let e = doc().create_element("section").unwrap();
            e.set_id("uv");
            let _ = e.set_attribute("aria-label", "UV editor");
            e.set_inner_html(r#"<div id="uv-head"></div><canvas id="uv-canvas" tabindex="0" role="img" aria-label="The unwrapped surface over the texture. Drag a piece to move it."></canvas><p id="uv-foot"></p>"#);
            let _ = el("stage").unwrap().append_child(&e);
            listen_all(&canvas().unwrap());
        }
        words();
        let html = with(|a| head(&a.s));
        if pane(|p| p.head != html) {
            let e = el("uv-head").unwrap();
            // the row of buttons stays where it was moved to, and the button that was pressed keeps the focus
            let (left, focus) = (e.query_selector(".uv-bar").ok().flatten().map(|b| b.scroll_left()), doc().active_element().filter(|f| e.contains(Some(f))).map(|f| f.id()));
            e.set_inner_html(&html);
            if let (Some(l), Some(b)) = (left, e.query_selector(".uv-bar").ok().flatten()) { b.set_scroll_left(l); }
            if let Some(f) = focus.and_then(|f| el(&f)) { let _ = f.unchecked_into::<web_sys::HtmlElement>().focus(); }
            pane(|p| p.head = html);
        }
        let c = canvas().unwrap();
        let now = (f64::from(c.client_width()), f64::from(c.client_height()));
        if now.0 > 1. && pane(|p| std::mem::replace(&mut p.size, now) != now) { send(json!({})); }
    }
    fn words() {
        let h = with(|a| foot(&a.s));
        if pane(|p| p.foot != h) { if let Some(e) = el("uv-foot") { e.set_inner_html(&h); } pane(|p| p.foot = h); }
    }
    /// The engine did something with the tool: the drawing is asked for again.
    pub fn anew() {
        if pane(|p| p.size.0 > 1.) { send(json!({})); }
    }

    fn send(q: Value) {
        let go = pane(|p| {
            let moves = |v: &Value| v["event"] == "move";
            if moves(&q) && p.waiting.back().is_some_and(moves) || q == json!({}) && p.waiting.back() == Some(&q) { p.waiting.pop_back(); }
            p.waiting.push_back(q);
            !std::mem::replace(&mut p.sending, true)
        });
        if !go { return }
        wasm_bindgen_futures::spawn_local(async {
            while let Some(mut q) = pane(|p| p.waiting.pop_front()) {
                let (w, h, have) = pane(|p| (p.size.0, p.size.1, p.shape));
                q["w"] = json!(w as i64);
                q["h"] = json!(h as i64);
                q["have"] = json!(have);
                let quiet = q["event"] == "move" && q["held"] != true;
                match call_beside("texdisp.uv", q).await {
                    Ok(st) => took(st, quiet).await,
                    Err(e) => { web_sys::console::warn_1(&e.into()); break }
                }
            }
            pane(|p| p.sending = false);
        });
    }
    /// What the engine answers: the box and the drawing follow it. `quiet`: only the pointer went over it.
    async fn took(mut st: Value, quiet: bool) {
        let v = st["uv_view"].take();
        let known = with(|a| a.s.tool == crate::texture::TOOL && !a.s.info.is_null());
        if !known { return }
        if v["same"] == false {
            let whole = |k: &str| -> Vec<usize> { v[k].as_array().into_iter().flatten().map(|n| n.as_u64().unwrap_or(0) as usize).collect() };
            let (t, e) = (whole("tris"), whole("boundary"));
            pane(|p| {
                p.shape = v["shape"].as_u64().unwrap_or(0);
                p.tris = t.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
                p.edges = e.chunks_exact(2).map(|c| [c[0], c[1]]).collect();
                p.island = v["vertex_island"].as_array().into_iter().flatten().map(|n| n.as_i64().unwrap_or(-1)).collect();
            });
        }
        let ground = (v["bg_revision"].as_i64().unwrap_or(0), v["background"].as_str().unwrap_or("").to_string());
        if v.is_object() && pane(|p| p.ground != ground) {
            let picture = if ground.1.is_empty() { None } else { crate::texture::run::picture(&ground.1).await };
            pane(|p| { p.ground = ground; p.picture = picture; });
        }
        with(|a| { a.s.texture.uv = v; if !quiet { a.s.info = st; } });
        draw();
        if quiet { words() }
        else { look(json!({"do": "redraw"})); render(); }
    }

    fn event(kind: &str, x: f64, y: f64, more: Value) {
        let mut q = json!({"event": kind, "x": x, "y": y, "shift": with(|a| a.s.texture.add)});
        if let Some(m) = more.as_object() { for (k, v) in m { q[k] = v.clone(); } }
        send(q);
    }
    fn listen_all(c: &HtmlCanvasElement) {
        for k in ["pointerdown", "pointermove", "pointerup", "pointercancel"] {
            listen(c, k, false, move |e| pointer(k, e.unchecked_ref()));
        }
        listen(c, "contextmenu", false, |e| e.unchecked_ref::<web_sys::Event>().prevent_default());
        listen(c, "wheel", false, |e| {
            let e: &WheelEvent = e.unchecked_ref();
            e.prevent_default();
            event("wheel", f64::from(e.offset_x()), f64::from(e.offset_y()), json!({"wheel": -e.delta_y().signum() * (e.delta_y().abs()).min(120.)}));
        });
        listen(c, "keydown", false, |e| {
            let e: &web_sys::KeyboardEvent = e.unchecked_ref();
            if e.ctrl_key() || e.meta_key() || e.alt_key() { return }
            let code = match e.key().as_str() { "r" | "R" => 82, "s" | "S" => 83, "f" | "F" | "Home" => 70, "Enter" => 13, "Escape" => 27, _ => return };
            // Escape ends what the hand is doing; when nothing is held it is the page's
            if code == 27 && with(|a| a.s.texture.uv["modal"] != true) { return }
            e.prevent_default();
            e.stop_propagation();
            send(json!({"key": code}));
        });
    }
    fn pointer(kind: &str, e: &PointerEvent) {
        let (x, y, id) = (f64::from(e.offset_x()), f64::from(e.offset_y()), e.pointer_id());
        let touch = e.pointer_type() == "touch";
        let add = |v: Value| { let mut v = v; if e.shift_key() { v["shift"] = json!(true); } if e.ctrl_key() { v["ctrl"] = json!(true); } v };
        match kind {
            "pointerdown" => {
                let c = canvas().unwrap();
                let _ = c.set_pointer_capture(id);
                let _ = c.focus_with_options(&{ let o = web_sys::FocusOptions::new(); o.set_prevent_scroll(true); o });
                e.prevent_default();
                let n = pane(|p| { p.fingers.retain(|f| f.0 != id); p.fingers.push((id, x, y)); if p.fingers.len() == 1 { p.moved = 0.; p.press += 1; } p.fingers.len() });
                if n == 1 {
                    pane(|p| p.way = if e.button() == 2 { 2 } else if e.button() == 1 { 1 } else { 0 });
                    event(["down", "mdown", "rdown"][pane(|p| p.way) as usize], x, y, add(json!({})));
                    if touch { stays(x, y); }
                } else if n == 2 {
                    // the press of the first finger is taken back: two move the picture
                    let (cx, cy, way) = pane(|p| (mid(&p.fingers).0, mid(&p.fingers).1, std::mem::replace(&mut p.way, 1)));
                    if way != 1 { event(if way == 2 { "rup" } else { "up" }, x, y, json!({})); }
                    event("mdown", cx, cy, json!({}));
                }
            }
            "pointermove" => {
                if pane(|p| p.fingers.is_empty()) { if !touch { event("move", x, y, add(json!({"held": false}))); } return }
                let (before, now, way) = pane(|p| {
                    let before = p.fingers.clone();
                    if let Some(f) = p.fingers.iter_mut().find(|f| f.0 == id) { p.moved += (x - f.1).hypot(y - f.2); f.1 = x; f.2 = y; }
                    (before, p.fingers.clone(), p.way)
                });
                if now.len() >= 2 {
                    let (c, from, to) = (mid(&now), gap(&before), gap(&now));
                    event("move", c.0, c.1, json!({"held": false}));
                    if from > 0. && to > 0. && (to / from - 1.).abs() > 0.002 { event("wheel", c.0, c.1, json!({"wheel": wheel(from, to)})); }
                } else if way != 1 || !touch { event("move", x, y, add(json!({"held": way == 0}))); }
            }
            _ => {
                let (last, way) = pane(|p| { let n = p.fingers.len(); p.fingers.retain(|f| f.0 != id); p.press += 1; (n == 1, p.way) });
                if last { event(["up", "mup", "rup"][way as usize], x, y, add(json!({}))); }
                else if pane(|p| p.fingers.len() == 1) { event("mup", x, y, json!({})); pane(|p| p.way = 1); }
            }
        }
    }
    fn mid(f: &[(i32, f64, f64)]) -> (f64, f64) { ((f[0].1 + f[1].1) / 2., (f[0].2 + f[1].2) / 2.) }
    fn gap(f: &[(i32, f64, f64)]) -> f64 { if f.len() < 2 { 0. } else { (f[0].1 - f[1].1).hypot(f[0].2 - f[1].2) } }
    /// A finger that stays is the right button: it turns the piece under it.
    fn stays(x: f64, y: f64) {
        let n = pane(|p| p.press);
        wasm_bindgen_futures::spawn_local(async move {
            sleep(450).await;
            if !pane(|p| { let ok = p.press == n && p.fingers.len() == 1 && p.moved < 12. && p.way == 0; if ok { p.way = 2; } ok }) { return }
            event("up", x, y, json!({}));
            event("rdown", x, y, json!({}));
        });
    }

    pub fn act(verb: &str, rest: &str) {
        match verb {
            "cmd" => {
                let (n, v) = rest.split_once(':').unwrap_or((rest, "0"));
                send(json!({"cmd": n.parse::<u8>().unwrap_or(0), "value": v.parse::<f64>().unwrap_or(0.)}));
            }
            "key" => { send(json!({"key": rest.parse::<u8>().unwrap_or(0)})); if let Some(c) = canvas() { let _ = c.focus(); } }
            "add" => { with(|a| a.s.texture.add = !a.s.texture.add); render(); }
            _ => {}
        }
    }

    fn draw() {
        let Some(c) = canvas() else { return };
        let k = window().device_pixel_ratio();
        let (w, h) = pane(|p| p.size);
        let (pw, ph) = ((w * k).round() as u32, (h * k).round() as u32);
        if c.width() != pw || c.height() != ph { c.set_width(pw); c.set_height(ph); }
        let Some(g) = c.get_context("2d").ok().flatten().and_then(|g| g.dyn_into::<Pen>().ok()) else { return };
        let _ = g.set_transform(k, 0., 0., k, 0., 0.);
        g.set_fill_style_str(GROUND);
        g.fill_rect(0., 0., w, h);
        with(|a| pane(|p| { let _ = drawing(&g, &a.s.texture.uv, p, (w, h)); }));
    }
    fn drawing(g: &Pen, v: &Value, p: &Pane, (w, h): (f64, f64)) -> Result<(), JsValue> {
        let n = |x: &Value| x.as_f64().unwrap_or(0.);
        if !v["pan"].is_array() { return Ok(()) }
        let (px, py, hw, hh) = (n(&v["pan"][0]), n(&v["pan"][1]), n(&v["half"][0]), n(&v["half"][1]));
        let (at_x, at_y) = (|u: f64| ((u - px) / hw + 1.) * 0.5 * w, |t: f64| ((t - py) / hh + 1.) * 0.5 * h);
        let points: Vec<(f64, f64)> = v["uvs"].as_array().map(|l| l.chunks_exact(2).map(|c| (at_x(n(&c[0])), at_y(n(&c[1])))).collect()).unwrap_or_default();
        let count = v["islands"].as_u64().unwrap_or(0) as usize;
        let numbers = |k: &str| -> Vec<i64> { v[k].as_array().into_iter().flatten().filter_map(Value::as_i64).collect() };
        let (chosen, over) = (numbers("selection"), v["hover_island"].as_i64().unwrap_or(-1));
        let of = |i: usize| p.island.get(i).copied().unwrap_or(-1);
        // the texture on its tiles, every other one mirrored when it repeats like that
        if let Some(b) = &p.picture {
            let ends = |i: usize| (n(&v["bg_lo"][i]).floor() as i64, n(&v["bg_hi"][i]).ceil() as i64);
            let ((x0, x1), (y0, y1)) = (ends(0), ends(1));
            let mirrored = v["mirrored"] == true;
            if (x1 - x0) * (y1 - y0) <= 400 {
                let paint: js_sys::Function = js_sys::Reflect::get(g, &"drawImage".into())?.dyn_into()?;
                for i in x0..x1 { for j in y0..y1 {
                    let (l, r, t, m) = (at_x(i as f64), at_x(i as f64 + 1.), at_y(j as f64), at_y(j as f64 + 1.));
                    let flip = (mirrored && i.rem_euclid(2) == 1, mirrored && j.rem_euclid(2) == 1);
                    g.save();
                    g.translate(if flip.0 { r } else { l }, if flip.1 { m } else { t })?;
                    g.scale(if flip.0 { -1. } else { 1. }, if flip.1 { -1. } else { 1. })?;
                    let a = js_sys::Array::of5(b, &0.into(), &0.into(), &(r - l).max(1.).into(), &(m - t).max(1.).into());
                    paint.apply(g, &a)?;
                    g.restore();
                } }
            }
        }
        // every piece is one path
        let pieces: Vec<Path2d> = (0..count).map(|_| Path2d::new()).collect::<Result<_, _>>()?;
        for t in &p.tris {
            let (Some(a), Some(b), Some(c)) = (points.get(t[0]), points.get(t[1]), points.get(t[2])) else { continue };
            let Some(q) = usize::try_from(of(t[0])).ok().and_then(|i| pieces.get(i)) else { continue };
            q.move_to(a.0, a.1);
            q.line_to(b.0, b.1);
            q.line_to(c.0, c.1);
            q.close_path();
        }
        if count > 0 {
            // beside the pieces the texture is dimmed: the whole picture without them. Triangles may be wound either way, so each is cut out by its own drawing
            let dim = web_sys::OffscreenCanvas::new((w.ceil() as u32).max(1), (h.ceil() as u32).max(1))?;
            let d: Pen = JsValue::from(dim.get_context("2d")?.ok_or("no picture")?).unchecked_into();
            let set = |k: &str, v: &str| js_sys::Reflect::set(&d, &k.into(), &v.into());
            set("fillStyle", OUTSIDE)?;
            d.fill_rect(0., 0., w, h);
            set("globalCompositeOperation", "destination-out")?;
            set("fillStyle", "#000")?;
            for q in &pieces { d.fill_with_path_2d(q); }
            let paint: js_sys::Function = js_sys::Reflect::get(g, &"drawImage".into())?.dyn_into()?;
            paint.apply(g, &js_sys::Array::of5(&dim, &0.into(), &0.into(), &f64::from(dim.width()).into(), &f64::from(dim.height()).into()))?;
        }
        let step = grid(hw.min(hh));
        g.set_stroke_style_str(GRID);
        g.set_line_width(1.);
        g.begin_path();
        for i in ((px - hw) / step).floor() as i64..=((px + hw) / step).ceil() as i64 { let x = at_x(i as f64 * step); g.move_to(x, 0.); g.line_to(x, h); }
        for i in ((py - hh) / step).floor() as i64..=((py + hh) / step).ceil() as i64 { let y = at_y(i as f64 * step); g.move_to(0., y); g.line_to(w, y); }
        g.stroke();
        g.set_line_cap("square");
        let stroke = |q: &Path2d, width: f64, color: &str, halo: f64| {
            g.set_line_width(width + 2. * halo);
            g.set_stroke_style_str(HALO);
            g.stroke_with_path(q);
            g.set_line_width(width);
            g.set_stroke_style_str(color);
            g.stroke_with_path(q);
        };
        let first = Path2d::new()?;
        first.rect(at_x(0.), at_y(0.), at_x(1.) - at_x(0.), at_y(1.) - at_y(0.));
        stroke(&first, 1.5, TILE, 1.);
        let fills = v["fills"].as_array().filter(|l| !l.is_empty());
        for (i, q) in pieces.iter().enumerate() {
            let mine = chosen.contains(&(i as i64));
            if mine { g.set_fill_style_str(CHOSEN_FILL); }
            else if let Some(c) = fills.and_then(|l| l.get(i)) { g.set_fill_style_str(&format!("rgb({:.0} {:.0} {:.0} / {:.3})", n(&c[0]) * 255., n(&c[1]) * 255., n(&c[2]) * 255., n(&c[3]))); }
            else if i as i64 == over { g.set_fill_style_str(HOVER_FILL); } else { continue }
            g.fill_with_path_2d(q);
        }
        g.set_line_width(1.);
        for (i, q) in pieces.iter().enumerate() {
            g.save();
            g.translate(1., 1.)?;
            g.set_stroke_style_str(WIRE_SHADOW);
            g.stroke_with_path(q);
            g.restore();
            g.set_stroke_style_str(if chosen.contains(&(i as i64)) { CHOSEN_WIRE } else { WIRE });
            g.stroke_with_path(q);
        }
        let line = |q: &Path2d, a: i64, b: i64| if let (Some(a), Some(b)) = (usize::try_from(a).ok().and_then(|i| points.get(i)), usize::try_from(b).ok().and_then(|i| points.get(i))) { q.move_to(a.0, a.1); q.line_to(b.0, b.1); };
        let (plain, hovered, mine) = (Path2d::new()?, Path2d::new()?, Path2d::new()?);
        for e in &p.edges { let i = of(e[0]); line(if chosen.contains(&i) { &mine } else if i == over { &hovered } else { &plain }, e[0] as i64, e[1] as i64); }
        stroke(&plain, 1.5, BOUNDARY, 1.25);
        stroke(&hovered, 2.5, HOVER, 1.5);
        stroke(&mine, 3., CHOSEN, 1.75);
        // while a piece is turned: a dial of 15 degrees
        if v["dial"].is_object() {
            let (cx, cy, r) = (at_x(n(&v["dial"]["x"])), at_y(n(&v["dial"]["y"])), 90.);
            let q = Path2d::new()?;
            q.arc(cx, cy, r, 0., std::f64::consts::TAU)?;
            for deg in (0..360).step_by(15) {
                let (a, large) = (f64::from(deg).to_radians(), deg % 90 == 0);
                let (from, to) = if large { (0.8 * r, 1.08 * r) } else { (0.9 * r, r) };
                q.move_to(cx + from * a.cos(), cy + from * a.sin());
                q.line_to(cx + to * a.cos(), cy + to * a.sin());
            }
            let a = n(&v["dial"]["deg"]).to_radians();
            q.move_to(cx, cy);
            q.line_to(cx + 1.12 * r * a.cos(), cy + 1.12 * r * a.sin());
            g.set_line_width(2.);
            g.set_stroke_style_str(DIAL);
            g.stroke_with_path(&q);
        }
        let handle = |i: i64, color: &str, size: f64| if let Some(q) = usize::try_from(i).ok().and_then(|i| points.get(i)) {
            for (c, d) in [(HALO, size + 4.), (color, size)] { g.set_fill_style_str(c); g.fill_rect(q.0 - d / 2., q.1 - d / 2., d, d); }
        };
        let one = |k: &str| v[k].as_i64().unwrap_or(-1);
        match v["mode"].as_i64() {
            Some(1) => {
                let l = numbers("sel_vertices");
                if !l.contains(&one("hover_vertex")) { handle(one("hover_vertex"), HOVER, 7.); }
                if l.is_empty() { handle(one("active_vertex"), CHOSEN, 8.); }
                for i in l { handle(i, CHOSEN, 8.); }
            }
            Some(2) => {
                let pair = |k: &str| { let l = numbers(k); (l.len() == 2 && l[0] >= 0).then(|| (l[0], l[1])) };
                let mut l: Vec<(i64, i64)> = numbers("sel_edges").chunks_exact(2).map(|c| (c[0], c[1])).collect();
                if let Some(e) = pair("hover_edge").filter(|e| !l.contains(e)) { let q = Path2d::new()?; line(&q, e.0, e.1); stroke(&q, 3., HOVER, 2.); }
                if l.is_empty() { l.extend(pair("active_edge")); }
                let q = Path2d::new()?;
                for e in &l { line(&q, e.0, e.1); }
                stroke(&q, 4., CHOSEN, 2.);
                for e in l { handle(e.0, CHOSEN, 6.); handle(e.1, CHOSEN, 6.); }
            }
            _ => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{state::tests::sample, view::tests::sound};
    use serde_json::json;

    #[test]
    fn the_bar_offers_what_can_be_done() {
        let mut s = sample();
        s.info = json!({"uv": {"has_layer": true, "layer_name": "Wood <1>", "tile_mm": 20.0, "seam_angle": 90.0, "unwrapped": true, "stale": true, "has_islands": true, "selected": -1, "select_mode": 0, "background": 1, "stats": "3 islands, 12 faces"}});
        let h = head(&s);
        sound(&h);
        let off = |id: &str| h.contains(&format!(r#"id="uv-{id}""#)) && h.split(&format!(r#"id="uv-{id}""#)).nth(1).unwrap().split('>').next().unwrap().contains("disabled");
        assert!(h.contains("Wood &lt;1&gt;") && h.contains("20 mm tile") && h.contains(r#"class="due""#), "it has to be unwrapped again: {h}");
        assert!(off("more") && !off("less") && off("cut") && off("turn") && off("path") && !off("average"));
        s.info["uv"]["selected"] = json!(2);
        assert!(!head(&s).split(r#"id="uv-turn""#).nth(1).unwrap().split('>').next().unwrap().contains("disabled"));
        s.info["uv"] = json!({"has_layer": false});
        let h = head(&s);
        sound(&h);
        assert!(h.contains("No layer mapped with Unwrap"));
        sound(&foot(&s));
    }
    #[test]
    fn the_grid_stays_readable() {
        for half in [0.01, 0.1, 0.5, 1., 7., 100.] { let n = 2. * half / grid(half); assert!((4. ..=40.).contains(&n), "{half}: {n}"); }
        assert!((wheel(100., 100. / 0.9) - 120.).abs() < 1e-9 && wheel(100., 90.) < 0., "fingers apart: larger, together: smaller");
    }
}
