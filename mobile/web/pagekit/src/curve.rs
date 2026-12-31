//! How a gradient of two materials goes over the height: the share of the first one as a line, with points that are moved, added and taken out. The
//! engine makes the line between the points round (`mixed.curve`), here and in the print.
use crate::{draw::icon, extra::strings, words::number};
use serde_json::{Value, json};
use std::fmt::Write;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knot {
    /// how far up, and the share of the first material there: 0 to 1
    pub x: f64,
    pub y: f64,
    /// how steep the line comes and goes, when a file says so; by itself the engine finds it
    pub steep: [Option<f64>; 2],
}
/// Each material keeps at least this share: less cannot be printed evenly.
const LEAST: f64 = 0.1;
/// Points are not nearer to each other than this.
const APART: f64 = 0.01;
fn two(v: f64) -> f64 { (v * 100.).round() / 100. }

/// The line of a recipe. Without one of its own it goes evenly from nearly all to nearly nothing, or the other way.
pub fn read(v: &Value) -> Vec<Knot> {
    let l: Vec<Knot> = v["curve"].as_array().into_iter().flatten().filter_map(|p| Some(Knot { x: p[0].as_f64()?, y: p[1].as_f64()?, steep: [p[2].as_f64(), p[3].as_f64()] })).collect();
    if l.len() > 1 { return l }
    let y = if v["direction"] == 1 { [LEAST, 1. - LEAST] } else { [1. - LEAST, LEAST] };
    vec![Knot { x: 0., y: y[0], steep: [None; 2] }, Knot { x: 1., y: y[1], steep: [None; 2] }]
}
pub fn write(l: &[Knot]) -> Value { l.iter().map(|k| json!([k.x, k.y, k.steep[0], k.steep[1]])).collect() }
/// The two materials change places.
pub fn turned(l: &[Knot]) -> Vec<Knot> { l.iter().map(|k| Knot { x: k.x, y: two(1. - k.y), steep: k.steep.map(|s| s.map(|s| -s)) }).collect() }
/// The first and the last stay where they are, on the plate and at the top; the others stay between their neighbors.
pub fn moved(l: &[Knot], i: usize, x: f64, y: f64) -> Vec<Knot> {
    let mut l = l.to_vec();
    if i >= l.len() { return l }
    let x = if i == 0 || i + 1 == l.len() { l[i].x } else { let (a, b) = (l[i - 1].x + APART, l[i + 1].x - APART); if a > b { l[i].x } else { two(x).clamp(a, b) } };
    l[i] = Knot { x, y: two(y).clamp(LEAST, 1. - LEAST), steep: [None; 2] };
    l
}
/// One more point, and which one it is. Nothing where there is no room.
pub fn added(l: &[Knot], x: f64, y: f64) -> Option<(Vec<Knot>, usize)> {
    let x = two(x);
    let i = l.iter().position(|k| k.x > x)?;
    if i == 0 || x - l[i - 1].x < APART * 1.5 || l[i].x - x < APART * 1.5 { return None }
    let mut l = l.to_vec();
    l.insert(i, Knot { x, y: two(y).clamp(LEAST, 1. - LEAST), steep: [None; 2] });
    Some((l, i))
}
pub fn without(l: &[Knot], i: usize) -> Vec<Knot> {
    l.iter().enumerate().filter(|(k, _)| *k != i || i == 0 || i + 1 == l.len()).map(|x| *x.1).collect()
}
/// The middle of the widest gap.
pub fn room(l: &[Knot]) -> f64 {
    // the lowest of several that are as wide
    l.windows(2).rev().max_by(|a, b| (a[1].x - a[0].x).total_cmp(&(b[1].x - b[0].x))).map_or(0.5, |w| (w[0].x + w[1].x) / 2.)
}
/// The share at a height: from the engine's samples, or straight between the points until they are here.
pub fn at(v: &Value, x: f64) -> f64 {
    let ys: Vec<f64> = v["ys"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
    let l: Vec<(f64, f64)> = if ys.len() > 1 { ys.iter().enumerate().map(|(i, y)| (i as f64 / (ys.len() - 1) as f64, *y)).collect() } else { read(v).iter().map(|k| (k.x, k.y)).collect() };
    let i = l.iter().position(|p| p.0 >= x).unwrap_or(l.len() - 1).max(1);
    let (a, b) = (l[i - 1], l[i]);
    if b.0 > a.0 { a.1 + (b.1 - a.1) * ((x - a.0) / (b.0 - a.0)).clamp(0., 1.) } else { b.1 }
}
fn line(v: &Value) -> String {
    let mut o = String::new();
    for i in 0..=60 { let x = i as f64 / 60.; let _ = write!(o, "{}{:.2},{:.2}", if i == 0 { "M" } else { "L" }, x * 100., 100. - at(v, x) * 100.); }
    o
}
fn area(v: &Value) -> String { line(v) + "L100,100L0,100Z" }
fn percent(v: f64) -> String { number(v * 100., 0) }
fn label(k: &Knot, i: usize) -> String { format!("Point {}: at {} % of the height {} % of the first material", i + 1, percent(k.x), percent(k.y)) }
fn place(k: &Knot) -> String { format!("left:{:.2}%;top:{:.2}%", k.x * 100., 100. - k.y * 100.) }
/// The colors over the height, as a background.
pub fn ramp(v: &Value) -> Option<String> {
    let l: Vec<String> = strings(&v["ramp"]).into_iter().filter(|c| c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit())).collect();
    (!l.is_empty()).then(|| format!("linear-gradient(90deg, {})", l.join(", ")))
}

/// The picture of the line and what can be done with it. `colors`: of the two materials.
pub fn part(v: &Value, colors: [String; 2]) -> String {
    let l = read(v);
    let now = v["knot"].as_u64().map(|i| i as usize).filter(|i| *i < l.len());
    let [first, second] = colors;
    let mut o = format!(r#"<div class="course" id="course"><svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true"><rect width="100" height="100" fill="{second}"/><path id="course-area" d="{}" fill="{first}"/><path class="under" d="{line}"/><path class="over" d="{line}"/></svg>"#, area(v), line = line(v));
    for (i, k) in l.iter().enumerate() { let _ = write!(o, r#"<button class="knot" id="knot-{i}" data-do="mix:knot:{i}" style="{}" aria-pressed="{}" aria-label="{}"></button>"#, place(k), now == Some(i), label(k, i)); }
    o += "</div><p class=\"ends\"><span>On the plate</span><span>At the top</span></p>";
    if let Some(i) = now {
        let ends = i == 0 || i + 1 == l.len();
        let _ = write!(o, r#"<div class="knot-is"><label>Height<span class="num"><input id="knot-at" data-do="mix:at" inputmode="numeric" autocomplete="off" value="{}"{}><small>%</small></span></label><label>First material<span class="num"><input id="knot-share" data-do="mix:part" inputmode="numeric" autocomplete="off" value="{}"><small>%</small></span></label><button class="quiet square" id="knot-del" data-do="mix:unpoint" aria-label="Take this point out"{}>{}</button></div>"#,
            percent(l[i].x), if ends { " disabled" } else { "" }, percent(l[i].y), if ends { " disabled" } else { "" }, icon("trash"));
    } else { o += "<p class=\"q\">Move the points. A press on the line makes a new one.</p>"; }
    let _ = write!(o, r#"<div class="two"><button class="wide" id="mix-point" data-do="mix:point">{}<span>Another point</span></button><button class="wide" id="mix-even" data-do="mix:even"{}><span>Evenly again</span></button></div>"#, icon("plus"), if v["curve"].as_array().is_none_or(Vec::is_empty) { " disabled" } else { "" });
    o
}

/// The orders that change the line. True: it was one of them.
pub fn order(v: &mut Value, verb: &str, i: usize, value: &str) -> bool {
    let l = read(v);
    let now = v["knot"].as_u64().unwrap_or(0) as usize;
    let typed = || value.trim().trim_end_matches('%').trim().replace(',', ".").parse::<f64>().ok().filter(|n| n.is_finite()).map(|n| n / 100.);
    let mut put = |l: &[Knot], i: Option<usize>| { v["curve"] = write(l); v["knot"] = json!(i); };
    match verb {
        "knot" => v["knot"] = json!(i),
        "point" => { let x = room(&l); let y = at(v, x); if let Some((l, i)) = added(&l, x, y) { v["curve"] = write(&l); v["knot"] = json!(i); } }
        "unpoint" => put(&without(&l, now), None),
        "even" => { v["curve"] = json!([]); v["knot"] = Value::Null; }
        "at" => if let (Some(x), Some(k)) = (typed(), l.get(now)) { put(&moved(&l, now, x, k.y), Some(now)) },
        "part" => if let (Some(y), Some(k)) = (typed(), l.get(now)) { put(&moved(&l, now, k.x, y), Some(now)) },
        "turn" => { v["direction"] = json!(1 - v["direction"].as_i64().unwrap_or(0)); if v["curve"].as_array().is_some_and(|c| c.len() > 1) { v["curve"] = write(&turned(&l)); } v["ys"] = Value::Null; }
        _ => return false,
    }
    true
}
/// The arrow keys on a point, one hundredth at a time.
pub fn step(v: &mut Value, i: usize, key: &str) -> bool {
    let l = read(v);
    let Some(k) = l.get(i) else { return false };
    let (dx, dy) = match key { "ArrowLeft" => (-APART, 0.), "ArrowRight" => (APART, 0.), "ArrowUp" => (0., 0.01), "ArrowDown" => (0., -0.01), "Delete" | "Backspace" => { v["curve"] = write(&without(&l, i)); v["knot"] = Value::Null; return true } _ => return false };
    v["curve"] = write(&moved(&l, i, k.x + dx, k.y + dy));
    v["knot"] = json!(i);
    true
}

#[cfg(target_arch = "wasm32")]
pub use on_page::{held, key, paint, pointer};
#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use crate::{mixing::{now, put, show_it}, page::{doc, el, render}};
    use std::cell::Cell;
    use wasm_bindgen::JsCast;
    use web_sys::{Element, HtmlElement, KeyboardEvent, PointerEvent};

    thread_local! { static HELD: Cell<Option<usize>> = const { Cell::new(None) }; }
    /// How near a finger has to come, in points of the screen.
    const NEAR: f64 = 22.;

    /// A point is under the finger or the mouse now: until it is let go only its picture is changed, because a control that goes away in the middle of a
    /// touch takes the touch with it.
    pub fn held() -> bool { HELD.with(|h| h.get().is_some()) }
    pub fn pointer(e: &PointerEvent, what: &str) {
        if what == "down" {
            let on = e.target().and_then(|t| t.dyn_into::<Element>().ok()).and_then(|t| t.closest("#course").ok().flatten());
            let (Some(c), Some(mut v), true) = (on, now(), e.button() == 0 && e.is_primary()) else { return };
            let r = c.get_bounding_client_rect();
            let (x, y) = ((e.client_x() as f64 - r.left()) / r.width(), 1. - (e.client_y() as f64 - r.top()) / r.height());
            let far = |ax: f64, ay: f64| ((ax - x) * r.width()).hypot((ay - y) * r.height());
            let l = read(&v);
            let near = l.iter().enumerate().map(|(i, k)| (i, far(k.x, k.y))).min_by(|a, b| a.1.total_cmp(&b.1)).filter(|n| n.1 <= NEAR).map(|n| n.0);
            let i = near.or_else(|| {
                let there = at(&v, x);
                let (l, i) = added(&l, x, there).filter(|_| far(x, there) <= NEAR)?;
                v["curve"] = write(&l);
                Some(i)
            });
            let Some(i) = i else { return };
            v["knot"] = json!(i);
            HELD.with(|h| h.set(Some(i)));
            show_it(v);
            paint();
            return
        }
        let Some(i) = HELD.with(Cell::get) else { return };
        if what == "up" {
            HELD.with(|h| h.set(None));
            if let Some(v) = now() { put(v); }
            render();
            if let Some(k) = el(&format!("knot-{i}")) { let _ = k.unchecked_into::<HtmlElement>().focus(); }
            return
        }
        let (Some(c), Some(mut v)) = (el("course"), now()) else { return HELD.with(|h| h.set(None)) };
        let r = c.get_bounding_client_rect();
        v["curve"] = write(&moved(&read(&v), i, (e.client_x() as f64 - r.left()) / r.width(), 1. - (e.client_y() as f64 - r.top()) / r.height()));
        put(v);
        paint();
    }
    /// The picture as the recipe is now, without new controls for the old ones.
    pub fn paint() {
        let (Some(v), Some(c)) = (now(), el("course")) else { return };
        for (i, k) in read(&v).iter().enumerate() {
            let b = el(&format!("knot-{i}")).unwrap_or_else(|| {
                let b = doc().create_element("button").unwrap();
                b.set_id(&format!("knot-{i}"));
                b.set_class_name("knot");
                let _ = c.append_child(&b);
                b
            });
            let _ = b.set_attribute("style", &place(k));
            let _ = b.set_attribute("aria-pressed", if v["knot"] == i { "true" } else { "false" });
            let _ = b.set_attribute("aria-label", &label(k, i));
        }
        if let Some(a) = el("course-area") { let _ = a.set_attribute("d", &area(&v)); }
        for q in [".under", ".over"] { if let Ok(Some(l)) = c.query_selector(q) { let _ = l.set_attribute("d", &line(&v)); } }
        if let (Some(r), Ok(Some(m))) = (ramp(&v), doc().query_selector("#dialog .mixture")) { let _ = m.set_attribute("style", &format!("background:{r}")); }
    }
    pub fn key(e: &KeyboardEvent) -> bool {
        let Some(i) = e.target().and_then(|t| t.dyn_into::<Element>().ok()).and_then(|t| t.id().strip_prefix("knot-").and_then(|n| n.parse::<usize>().ok())) else { return false };
        let Some(mut v) = now() else { return false };
        if e.ctrl_key() || e.alt_key() || e.meta_key() || !step(&mut v, i, &e.key()) { return false }
        put(v);
        render();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::tests::sound;

    fn at_all(l: &[Knot]) -> Vec<(f64, f64)> { l.iter().map(|k| (k.x, k.y)).collect() }
    #[test]
    fn points_stay_in_their_order_and_in_their_limits() {
        let l = read(&json!({}));
        assert_eq!(at_all(&l), [(0., 0.9), (1., 0.1)]);
        assert_eq!(at_all(&read(&json!({"direction": 1, "curve": []}))), [(0., 0.1), (1., 0.9)]);
        let (l, i) = added(&l, 0.5, 0.5).unwrap();
        assert_eq!((i, at_all(&l)), (1, vec![(0., 0.9), (0.5, 0.5), (1., 0.1)]));
        for (i, x, y, to) in [(1, 0.3, 0.8, (0.3, 0.8)), (1, -3., 9., (0.01, 0.9)), (1, 7., -1., (0.99, 0.1)), (0, 0.5, 0.5, (0., 0.5)), (2, 0.5, 0.456, (1., 0.46))] { let m = moved(&l, i, x, y); assert_eq!((m[i].x, m[i].y), to); assert!(m.windows(2).all(|w| w[0].x < w[1].x)); }
        assert_eq!((added(&l, 0.5, 0.5), added(&l, 0., 0.5), added(&l, 1., 0.5), added(&l, 0.505, 0.4)), (None, None, None, None));
        assert_eq!((without(&l, 1).len(), without(&l, 0).len(), without(&l, 2).len(), room(&l)), (2, 3, 3, 0.25));
        // as full as it can be: still in order
        let mut l = read(&json!({}));
        while let Some((m, _)) = added(&l, room(&l), 0.4) { l = m; }
        assert!(l.len() > 30 && l.windows(2).all(|w| w[1].x - w[0].x > 0.009));
    }
    #[test]
    fn slopes_of_a_file_are_kept_until_the_point_is_moved() {
        let v = json!({"curve": [[0, 0.2, null, 1.5], [0.4, 0.7, 0.5, -0.5], [1, 0.3, 0, null]]});
        let l = read(&v);
        assert_eq!(write(&l), json!([[0.0, 0.2, null, 1.5], [0.4, 0.7, 0.5, -0.5], [1.0, 0.3, 0.0, null]]));
        let t = turned(&l);
        assert_eq!((t[1].y, t[1].steep), (0.3, [Some(-0.5), Some(0.5)]));
        assert_eq!(moved(&l, 1, 0.5, 0.6)[1].steep, [None, None]);
    }
    #[test]
    fn the_box_and_its_orders() {
        let mut v = json!({"direction": 0, "curve": [], "ys": [0.9, 0.5, 0.1]});
        assert!((at(&v, 0.25) - 0.7).abs() < 1e-9 && (at(&v, 1.) - 0.1).abs() < 1e-9 && at(&v, 0.) == 0.9);
        assert!(order(&mut v, "point", 0, ""));
        assert_eq!((v["curve"][1].clone(), v["knot"].clone()), (json!([0.5, 0.5, null, null]), json!(1)));
        assert!(order(&mut v, "part", 0, "80 %") && order(&mut v, "at", 0, "30"));
        assert_eq!(v["curve"][1], json!([0.3, 0.8, null, null]));
        assert!(order(&mut v, "at", 0, "x") && v["curve"][1][0] == 0.3);
        assert!(step(&mut v, 1, "ArrowUp") && step(&mut v, 1, "ArrowRight") && !step(&mut v, 1, "a") && !step(&mut v, 9, "ArrowUp"));
        assert_eq!(v["curve"][1], json!([0.31, 0.81, null, null]));
        let o = part(&v, ["#FF0000".into(), "#0000FF".into()]);
        sound(&o);
        assert!(o.contains(r#"id="knot-1" data-do="mix:knot:1" style="left:31.00%;top:19.00%" aria-pressed="true""#) && o.matches(r#" d="M0.00,"#).count() == 3);
        assert!(order(&mut v, "turn", 0, ""));
        assert_eq!((v["direction"].clone(), v["curve"][1][1].clone()), (json!(1), json!(0.19)));
        assert!(order(&mut v, "unpoint", 0, "") && v["curve"].as_array().unwrap().len() == 2);
        assert!(order(&mut v, "even", 0, "") && v["curve"] == json!([]) && !order(&mut v, "ok", 0, ""));
        sound(&part(&v, ["#FF0000".into(), "#0000FF".into()]));
        assert_eq!(ramp(&json!({"ramp": ["#FF0000", "red;x", "#0000FF"]})).as_deref(), Some("linear-gradient(90deg, #FF0000, #0000FF)"));
    }
}
