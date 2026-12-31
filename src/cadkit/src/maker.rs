//! The desk of the makers (crate `makers`): which one is open, what was chosen, the picture, and what was made last. The screens send what is pressed and
//! show what comes back, as with the design tool; the 3D view shows what was made in the place of the design.
//!
//! What was typed is only here, in memory, until the maker is closed. Texts, passwords and contacts are never kept, and are in no message.
use crate::formula::{self, Formula};
use crate::text::{Text, number};
use crate::view::{Layer, Scene, Tint};
use crate::weigh::Printing;
use makers::{Ask, Made, Maker, Printer, Say, form::{Field, Kind, Values, plain}, picture::Picture};
use serde_json::{Value, json};
use solidkit::Job;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard};

/// The number of what was asked for last. Whoever works on an older one stops.
static LATEST: AtomicU64 = AtomicU64::new(0);
/// Scenes of the makers have numbers that the design tool never comes to.
const SCENES: u64 = 1 << 48;

struct Desk {
    /// tells it from the one that was open before
    sheet: u64,
    maker: &'static Maker,
    values: Values,
    /// as it came, and turned as it was asked for
    came: Option<Arc<Picture>>,
    picture: Option<Arc<Picture>>,
    name: String,
    turned: (u8, bool),
    crop: [f64; 4],
    /// changes with every picture and turn, so that the screens know when to fetch it again
    pictures: u64,
    made: Option<Arc<Made>>,
    wrong: Option<Text>,
    /// something was changed since it was made
    stale: bool,
    /// it is seen with light behind it, if it is made for that
    light: bool,
}
#[derive(Default)]
struct Room {
    desk: Option<Desk>,
    scene: Arc<Scene>,
    number: u64,
    sheets: u64,
    printing: Option<Printing>,
}
fn room() -> MutexGuard<'static, Room> {
    static ROOM: std::sync::OnceLock<Mutex<Room>> = std::sync::OnceLock::new();
    // (one that fell over left nothing half done: everything is put in place at the end)
    ROOM.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

fn text(s: Say) -> Text {
    Text { msg: s.msg, args: s.args }
}

/// All makers, for the shelf.
pub fn list() -> Value {
    makers::ALL.iter().map(|m| json!({ "id": m.id, "name": m.name, "line": m.line, "words": m.words, "picture": m.sample.is_some() })).collect()
}
pub fn is_open() -> bool {
    room().desk.is_some()
}
pub fn set_printing(p: Printing) {
    let mut r = room();
    r.printing = Some(p).filter(Printing::is_sound);
    if let Some(d) = &mut r.desk { d.stale = true }
}
/// The number of what is wanted now: said beside the line of commands, so that work on an older one stops at once.
pub fn hurry(number: u64) {
    LATEST.fetch_max(number, SeqCst);
}

pub fn open(id: &str) -> Result<(), Text> {
    let maker = makers::maker(id).ok_or(Text::new("There is no maker of that name."))?;
    let mut r = room();
    // the same picture for another maker: nobody wants to choose it twice
    let old = r.desk.take();
    r.sheets += 1;
    let mut d = Desk { sheet: r.sheets, maker, values: Values::new(maker.fields), came: None, picture: None, name: String::new(), turned: (0, false), crop: [0.0, 0.0, 1.0, 1.0], pictures: old.as_ref().map_or(0, |o| o.pictures) + 1, made: None, wrong: None, stale: true, light: true };
    if let Some(o) = old.filter(|_| maker.sample.is_some()) { (d.came, d.picture, d.name, d.turned, d.crop) = (o.came, o.picture, o.name, o.turned, o.crop) }
    // who has several filaments prints two colors with two of them
    if r.printing.is_some_and(|p| p.filaments > 1) { let _ = d.values.set("colors", "parts"); }
    r.desk = Some(d);
    r.show(Scene::default());
    Ok(())
}
/// Everything about it is forgotten.
pub fn close() {
    let mut r = room();
    r.desk = None;
    r.show(Scene::default());
}

impl Room {
    fn show(&mut self, s: Scene) {
        self.scene = Arc::new(s);
        self.number += 1;
    }
    fn desk(&mut self) -> Result<&mut Desk, Text> {
        self.desk.as_mut().ok_or(Text::new("No maker is open."))
    }
}

/// What somebody typed, as the makers know it: millimeters, whatever the screens show.
fn typed(f: &Field, value: &str, inches: bool) -> Result<String, Text> {
    let kind = match f.kind { Kind::Size(..) => formula::Kind::Length, Kind::Slider(..) | Kind::Count(..) => formula::Kind::Plain, _ => return Ok(value.into()) };
    let unit = if inches { formula::Unit::Inch } else { formula::Unit::Millimeter };
    let v = Formula::parse(value).and_then(|x| x.compute(unit, |_| None)).map_err(|p| p.text)?.to(kind, unit)?;
    let (least, most) = match f.kind { Kind::Size(a, b) | Kind::Slider(a, b, _) => (a, b), Kind::Count(a, b) => (f64::from(a), f64::from(b)), _ => return Ok(value.into()) };
    // (1/64 in below a limit is meant to be the limit)
    if v < least - 0.02 || v > most + 0.02 {
        let t = Text::new("%1% has to be between %2% and %3%.").with(f.name);
        return Err(if kind == formula::Kind::Length { t.with_length(least).with_length(most) } else { t.with(number(least)).with(number(most)) });
    }
    Ok(v.to_string())
}
pub fn set(key: &str, value: &str, inches: bool) -> Result<(), Text> {
    let mut r = room();
    let d = r.desk()?;
    let f = d.maker.fields.iter().find(|f| f.key == key).ok_or(Text::new("There is nothing of that name."))?;
    d.values.set(key, &typed(f, value, inches)?).map_err(text)?;
    d.stale = true;
    Ok(())
}
pub fn crop(to: [f64; 4]) -> Result<(), Text> {
    let mut r = room();
    let d = r.desk()?;
    let mut t = makers::tone::Tone::default();
    t.cut(to);
    d.crop = t.crop;
    d.stale = true;
    Ok(())
}
/// "left", "right" or "mirror".
pub fn turn(how: &str) -> Result<(), Text> {
    let mut r = room();
    let d = r.desk()?;
    let Some(came) = d.came.clone() else { return Ok(()) };
    let [a, b, c, e] = d.crop;
    // what was cut out stays cut out
    (d.turned, d.crop) = match how {
        "left" => ((turned(d.turned, 3), d.turned.1), [b, 1.0 - c, e, 1.0 - a]),
        "right" => ((turned(d.turned, 1), d.turned.1), [1.0 - e, a, 1.0 - b, c]),
        // mirrored as it is seen now: the quarters that were made before go the other way
        _ => (((4 - d.turned.0) % 4, !d.turned.1), [1.0 - c, b, 1.0 - a, e]),
    };
    d.picture = Some(Arc::new((*came).clone().turned(d.turned.0, d.turned.1)));
    d.pictures += 1;
    d.stale = true;
    Ok(())
}
fn turned(now: (u8, bool), by: u8) -> u8 {
    (now.0 + by) % 4
}
/// A picture, from the bytes of its file.
pub fn take_picture(data: &[u8], name: &str) -> Result<(), Text> {
    put_picture(Picture::open(data).map_err(text)?, name)
}
/// The picture everybody can try it with.
pub fn take_sample() -> Result<(), Text> {
    let f = room().desk()?.maker.sample.ok_or(Text::new("There is nothing of that name."))?;
    put_picture(f(), "")
}
fn put_picture(p: Picture, name: &str) -> Result<(), Text> {
    let p = Arc::new(p);
    let mut r = room();
    let d = r.desk()?;
    (d.came, d.picture, d.name, d.turned, d.crop) = (Some(p.clone()), Some(p), name.into(), (0, false), [0.0, 0.0, 1.0, 1.0]);
    d.pictures += 1;
    d.stale = true;
    Ok(())
}
/// The picture for the screen, as PNG in the letters of a web address.
pub fn small() -> Value {
    let (p, n) = { let r = room(); let Some(d) = &r.desk else { return Value::Null }; (d.picture.clone(), d.pictures) };
    match p { Some(p) => json!({ "number": n, "png": base64(&p.small_png(480)), "w": p.w, "h": p.h }), None => json!({ "number": n }) }
}
fn base64(b: &[u8]) -> String {
    const L: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(b.len() * 4 / 3 + 4);
    for c in b.chunks(3) {
        let v = u32::from(c[0]) << 16 | u32::from(*c.get(1).unwrap_or(&0)) << 8 | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 { o.push(if i <= c.len() { L[(v >> (18 - 6 * i)) as usize & 63] as char } else { '=' }) }
    }
    o
}

/// Makes it with what is chosen now, unless something newer was asked for meanwhile. The screens can go on asking other things while it works.
pub fn build(number: u64, font: Option<&crate::letters::Font>) {
    hurry(number);
    let (sheet, maker, values, picture, crop, printer) = {
        let r = room();
        let Some(d) = &r.desk else { return };
        // letters may have come since it was tried the last time: a page fetches them only when somebody types a word
        let letters = font.is_some() && d.wrong.as_ref().is_some_and(|w| w.msg == makers::NO_LETTERS);
        if !d.stale && !letters { return }
        (d.sheet, d.maker, d.values.clone(), d.picture.clone(), d.crop, Printer { nozzle: r.printing.map_or(0.4, |p| p.nozzle) })
    };
    let job = Job::new();
    let old = || LATEST.load(SeqCst) != number;
    let made = std::thread::scope(|s| {
        // where there are threads, one of them watches whether something newer came
        let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let watch = cfg!(not(all(target_family = "wasm", not(target_feature = "atomics")))).then(|| {
            let (job, done) = (job.clone(), done.clone());
            std::thread::Builder::new().name("maker".into()).spawn_scoped(s, move || while !done.load(SeqCst) { if LATEST.load(SeqCst) != number { job.cancel() } std::thread::sleep(std::time::Duration::from_millis(15)) })
        });
        let r = (maker.make)(&Ask { values: &values, picture: picture.as_deref(), crop, letters: font.map(|f| f as &dyn makers::Letters), printer, job: &job });
        done.store(true, SeqCst);
        drop(watch);
        r
    });
    if old() { return }
    let light = room().desk.as_ref().is_some_and(|d| d.light);
    let scene = made.as_ref().map(|m| scene_of(m, light)).unwrap_or_default();
    let mut r = room();
    let Some(d) = r.desk.as_mut().filter(|d| d.sheet == sheet) else { return };
    if old() { return }
    match made {
        Ok(m) => (d.made, d.wrong) = (Some(Arc::new(m)), None),
        Err(e) => (d.made, d.wrong) = (None, Some(text(e))),
    }
    d.stale = false;
    r.show(scene);
}

fn scene_of(m: &Made, light: bool) -> Scene {
    static EACH: AtomicU64 = AtomicU64::new(1);
    Scene { layers: m.parts.iter().enumerate().map(|(i, p)| {
        let (picture, whose) = p.mesh.picture(30.0);
        let glow = p.glow.as_ref().filter(|_| light).map_or_else(Vec::new, |g| whose.iter().map(|c| g[*c as usize]).collect());
        Layer { body: i as u32 + 1, lines: Arc::new(if glow.is_empty() { picture.lines.clone() } else { Vec::new() }), picture: Arc::new(picture), marked: Vec::new(), geometry: SCENES + EACH.fetch_add(1, SeqCst), tint: Tint::Part, color: p.color, glow }
    }).collect(), ghost: Vec::new() }
}
/// With light behind it, or in the light of the room.
pub fn light(on: bool) -> Result<(), Text> {
    let made = { let mut r = room(); let d = r.desk()?; d.light = on; d.made.clone() };
    if let Some(m) = made { let s = scene_of(&m, on); room().show(s) }
    Ok(())
}

/// What was made, for the plate.
pub fn made() -> Result<Arc<Made>, Text> {
    let mut r = room();
    let d = r.desk()?;
    d.made.clone().filter(|_| !d.stale).ok_or_else(|| d.wrong.clone().unwrap_or(Text::new("It is not finished yet.")))
}
pub fn done() -> Result<Value, Text> {
    let m = made()?;
    let name = room().desk()?.maker.name;
    Ok(json!({ "name": name, "settings": m.settings.iter().map(|(k, v)| (k.to_string(), json!(v))).collect::<serde_json::Map<_, _>>(),
        "changes": m.changes.iter().map(|(z, c)| json!([z, format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])])).collect::<Vec<_>>() }))
}
pub fn scene() -> Option<(u64, Arc<Scene>)> {
    let r = room();
    r.desk.as_ref().map(|_| (SCENES + r.number, r.scene.clone()))
}
/// The box around it.
pub fn bounds() -> Option<([f64; 3], [f64; 3])> {
    let made = room().desk.as_ref()?.made.clone()?;
    made.parts.iter().filter_map(|p| p.mesh.bounds()).reduce(|(l, h), (a, b)| (std::array::from_fn(|i| l[i].min(a[i])), std::array::from_fn(|i| h[i].max(b[i]))))
}

/// Everything the screens show. `inches`: how lengths are written.
pub fn seen(inches: bool) -> Value {
    let around = bounds();
    let r = room();
    let Some(d) = &r.desk else { return json!({ "maker": null, "scene": SCENES + r.number }) };
    let length = |mm: f64| if inches { number(mm / 25.4) } else { number(mm) };
    let unit = if inches { "in" } else { "mm" };
    let fields: Vec<Value> = d.maker.fields.iter().filter(|f| d.values.shows(f)).map(|f| {
        let v = d.values.text(f.key);
        let mut o = json!({ "key": f.key, "name": f.name, "section": f.section, "value": v });
        if !f.note.is_empty() { o["note"] = f.note.into() }
        if f.more { o["more"] = true.into() }
        let (kind, unit, ends) = match f.kind {
            Kind::Size(a, b) => { o["value"] = length(d.values.number(f.key)).into(); ("size", unit, Some((length(a), length(b)))) }
            Kind::Slider(a, b, u) => ("slider", u, Some((plain(a, 2), plain(b, 2)))),
            Kind::Count(a, b) => ("count", "", Some((a.to_string(), b.to_string()))),
            Kind::Choice(l) => { o["options"] = l.iter().map(|x| json!([x.0, x.1])).collect(); ("choice", "", None) }
            Kind::Switch => { o["value"] = (v == "on").into(); ("switch", "", None) }
            Kind::Text(n) => { o["most"] = n.into(); ("text", "", None) }
            Kind::Secret(n) => { o["most"] = n.into(); o["secret"] = true.into(); ("text", "", None) }
            Kind::Color => ("color", "", None),
        };
        o["kind"] = kind.into();
        o["unit"] = unit.into();
        if let Some((a, b)) = ends { o["min"] = a.into(); o["max"] = b.into() }
        o
    }).collect();
    let grams = d.made.as_ref().filter(|m| m.solid).map(|m| m.parts.iter().map(|p| p.mesh.volume()).sum::<f64>() / 1000.0 * r.printing.map_or(1.24, |p| p.density));
    let mut v = json!({
        "maker": { "id": d.maker.id, "name": d.maker.name, "line": d.maker.line, "takes_picture": d.maker.sample.is_some(), "secrets": d.maker.fields.iter().any(|f| matches!(f.kind, Kind::Secret(_)) && d.values.shows(f)) },
        "fields": fields,
        "picture": d.picture.as_ref().map(|p| json!({ "number": d.pictures, "name": d.name, "w": p.w, "h": p.h, "came": [p.came.0, p.came.1], "crop": d.crop })),
        "stale": d.stale, "wrong": d.wrong, "light": d.made.as_ref().is_some_and(|m| m.parts.iter().any(|p| p.glow.is_some())).then_some(d.light),
        "notes": d.made.as_ref().map(|m| m.notes.iter().map(|n| Text { msg: n.msg, args: n.args.clone() }).collect::<Vec<_>>()).unwrap_or_default(),
        "triangles": d.made.as_ref().map_or(0, |m| m.parts.iter().map(|p| p.mesh.tri.len()).sum()), "grams": grams,
        "volume": d.made.as_ref().map_or(0.0, |m| m.parts.iter().map(|p| p.mesh.volume()).sum()),
        "ready": d.made.is_some() && !d.stale, "inches": inches, "scene": SCENES + r.number,
    });
    if let Some((l, h)) = around { v["low"] = json!(l); v["high"] = json!(h); v["size"] = json!([h[0] - l[0], h[1] - l[1], h[2] - l[2]]) }
    crate::text::write_out(&mut v, inches);
    v
}
