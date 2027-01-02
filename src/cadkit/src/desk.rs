//! The drawing on paper in the session: opened and closed, chosen, touched, and drawn again whenever the part has changed.

use super::pen::ShownRule;
use super::*;
use crate::area::Piece;
use crate::leaf::{self, Done, Known, Leaf, SCALES, Seat, Size, Views, Way};
use crate::sheet::{Hold, Paper, Pen, Words};
use crate::views::{Mark, MarkShape, is_busy};
use solidkit::{Vec2, vec2};

/// What the page needs besides the design.
pub(super) struct Desk {
    known: Arc<Mutex<Known>>,
    /// the sheet as it was drawn last, and for which state of the design
    done: Option<(u64, Arc<Done>)>,
    /// the sheet that is being drawn, and how far it is in percent
    job: Option<(Job, Arc<AtomicI32>, Instant)>,
    /// lines that were touched for a size
    picks: Vec<(Seat, Mark, MarkShape)>,
    /// the size that was touched
    size: Option<u32>,
    /// hidden lines are drawn, when the user did not say so
    usual_hidden: bool,
    /// counts up with everything the page has to draw again
    number: u64,
    /// the unit its sizes are drawn in
    inches: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct ShownLeaf {
    /// another number whenever the lines have to be fetched again
    pub number: u64,
    pub paper: Paper,
    pub third: bool,
    /// "auto", "1:2" ...
    pub scale: String,
    /// the scale it is drawn in
    pub drawn: String,
    pub scales: Vec<String>,
    pub seats: Vec<Seat>,
    pub hidden: bool,
    pub holes: bool,
    pub cut: bool,
    pub body: u32,
    pub bodies: Vec<(u32, String)>,
    pub material: String,
    pub person: String,
    pub note: String,
    pub date: String,
    pub sizes: Vec<LeafSize>,
    pub offers: Vec<ShownRule>,
    pub said: Option<Text>,
    /// everything is drawn as the design is now
    pub ready: bool,
}
#[derive(Clone, Debug, Serialize)]
pub struct LeafSize {
    pub id: u32,
    pub text: String,
    pub picked: bool,
    /// its line is gone from the part
    pub lost: bool,
}

/// Draws the sheet that is open, again and again, until the session ends; without threads until it is done.
pub(super) fn draw(shared: &Shared) {
    let mut i = shared.lock();
    loop {
        // hollow parts are weighed here too: it takes a moment, and nobody should wait for it
        while !i.ended && !i.sheet_waits() && i.to_weigh().is_none() { if shared.alone { return } i = shared.changed.wait(i).unwrap_or_else(|e| e.into_inner()) }
        if i.ended { return }
        if let Some((p, [before, after])) = i.to_weigh() {
            drop(i);
            let job = Job::with_limits(limits(20));
            let g = catch_unwind(AssertUnwindSafe(|| Some([weigh::grams(&before, &p, &job)?, weigh::grams(&after, &p, &job)?]))).ok().flatten();
            i = shared.lock();
            i.weighed = Some(([before, after], p, g.unwrap_or([f64::NAN; 2])));
            shared.changed.notify_all();
            drop(i);
            (shared.tell)();
            i = shared.lock();
            continue;
        }
        let number = i.computed;
        let (Some(leaf), Some(body)) = (i.design.leaf.clone(), i.leaf_body()) else {
            // there is no part to draw
            if let Some(d) = &mut i.desk { d.done = Some((number, Arc::default())); d.number += 1 }
            continue;
        };
        let solid = i.state.body(body).map(|b| b.solid.clone()).unwrap_or_else(Solid::empty);
        let (title, inches, state) = (i.leaf_title(body), i.inches(), i.state.clone());
        let screws = i.screws(body);
        let (job, percent) = (Job::with_limits(limits(120)), Arc::new(AtomicI32::new(0)));
        let Some(d) = &mut i.desk else { continue };
        d.job = Some((job.clone(), percent.clone(), Instant::now()));
        let known = d.known.clone();
        drop(i);
        drop(state);
        let done = catch_unwind(AssertUnwindSafe(|| {
            let usual = !is_busy(&solid);
            let hidden = leaf.hidden.unwrap_or(usual);
            // (only this thread tells: a helper of a page has nobody to tell)
            let (told, here) = (Mutex::new(Instant::now()), std::thread::current().id());
            let v = Views::of(&leaf, &solid, hidden, &mut known.lock().unwrap_or_else(|e| e.into_inner()), &job, &|p| {
                percent.store((p * 100.0) as i32, Ordering::Relaxed);
                if std::thread::current().id() == here && let Ok(mut told) = told.try_lock() && told.elapsed() > Duration::from_millis(200) { *told = Instant::now(); (shared.tell)() }
            })?;
            let v = Views { screws, ..v };
            Some((usual, leaf::draw(&leaf, &title, inches, &v, hidden)))
        }));
        i = shared.lock();
        let Some(d) = &mut i.desk else { continue };
        d.job = None;
        match done {
            Ok(Some((usual, done))) => {
                d.usual_hidden = usual;
                d.done = Some((number, Arc::new(done)));
                d.inches = inches;
                d.number += 1;
                // the lines may be others now
                d.picks.clear();
            }
            // left: whoever left it says what comes next
            Ok(None) => {}
            Err(_) => { d.done = Some((number, Arc::new(Done { said: Some(Text::new("This part can't be drawn.")), ..Done::default() }))); d.number += 1 }
        }
        shared.changed.notify_all();
        drop(i);
        (shared.tell)();
        i = shared.lock();
    }
}

impl Session {
    /// Opens the drawing on paper; the first time with this paper, and what the part is printed with, when that is known.
    pub fn open_sheet(&self, paper: Paper, material: &str, date: &str) {
        self.edit(|i| {
            i.close_drawing();
            i.selection = Selection::None;
            i.armed = None;
            i.message = None;
            if i.state.bodies.is_empty() { i.message = Some(Text::new("There is no part to draw yet. Start with a shape.")); return }
            let clean = |s: &str, n: usize| s.chars().filter(|c| !c.is_control()).take(n).collect::<String>();
            let mut l = i.design.leaf.clone().unwrap_or_else(|| Leaf { paper, material: clean(material, 40), ..Leaf::default() });
            l.date = clean(date, 20);
            // opening it is not a change one would want to undo
            if i.design.leaf.as_ref() != Some(&l) { Arc::make_mut(&mut i.design).leaf = Some(l); i.want() }
            i.desk = Some(Desk { known: Arc::default(), done: None, job: None, picks: Vec::new(), size: None, usual_hidden: true, number: 0, inches: i.inches() });
        });
    }
    pub fn close_sheet(&self) {
        self.edit(|i| { if let Some((j, ..)) = i.desk.take().and_then(|d| d.job) { j.cancel() } i.message = None });
    }
    /// One of the choices on the page.
    pub fn set_sheet(&self, key: &str, value: &str) -> Result<(), Text> {
        let not = || Text::new("There is no such choice.");
        let on = value == "on";
        let mut wrong = false;
        self.edit(|i| {
            let (hidden, body) = (i.desk.as_ref().is_some_and(|d| d.usual_hidden), i.state.bodies.iter().map(|b| b.id).collect::<Vec<_>>());
            i.changing(|d| {
                let Some(l) = &mut d.leaf else { return };
                let text = |n: usize| value.chars().filter(|c| !c.is_control()).take(n).collect::<String>().trim().to_string();
                match key {
                    "paper" => match value { "a4" => l.paper = Paper::A4, "a3" => l.paper = Paper::A3, "letter" => l.paper = Paper::Letter, "tabloid" => l.paper = Paper::Tabloid, _ => wrong = true },
                    // the usual one of this paper is kept as that, so another paper brings its own
                    "third" => l.third = Some(on).filter(|t| *t != l.paper.third_angle()),
                    "scale" => match value.split_once(':').and_then(|(a, b)| Some((a.trim().parse().ok()?, b.trim().parse().ok()?))) { Some(s) if SCALES.contains(&s) => l.scale = Some(s), None if value == "auto" => l.scale = None, _ => wrong = true },
                    "front" | "side" | "top" | "slanted" => {
                        let seat = match key { "front" => Seat::Front, "side" => Seat::Side, "top" => Seat::Top, _ => Seat::Slanted };
                        l.seats.retain(|s| *s != seat);
                        // one of them always stays
                        if on || l.seats.is_empty() { l.seats.push(seat) }
                        l.seats.sort_unstable();
                    }
                    "hidden" => l.hidden = Some(on).filter(|h| *h != hidden),
                    "holes" => l.holes = on,
                    "cut" => l.cut = on,
                    "body" => match value.parse() { Ok(b) if body.contains(&b) => l.body = b, _ => wrong = true },
                    "material" => l.material = text(40),
                    "person" => l.person = text(40),
                    "note" => l.note = text(80),
                    _ => wrong = true,
                }
            });
        });
        if wrong { Err(not()) } else { Ok(()) }
    }
    /// A touch on the sheet, in millimeters of paper from its lower left corner; `reach`: how far a finger reaches there.
    pub fn touch_sheet(&self, x: f64, y: f64, reach: f64) {
        self.edit(|i| {
            i.message = None;
            let many = i.many;
            let Some(d) = &mut i.desk else { return };
            let Some((_, done)) = &d.done else { return };
            if !many { return }
            let p = vec2(x, y);
            d.number += 1;
            // the text of a size first
            if let Some(s) = done.sizes.iter().filter(|s| (s.1 - p).length() < reach.max(4.0)).min_by(|a, b| (a.1 - p).length().total_cmp(&(b.1 - p).length())) {
                d.size = (d.size != Some(s.0)).then_some(s.0);
                d.picks.clear();
                return;
            }
            d.size = None;
            let off = |s: &MarkShape| match *s {
                MarkShape::Line { a, b } | MarkShape::Axis { a, b } => { let w = b - a; (a + w * ((p - a).dot(w) / w.dot(w).max(1e-12)).clamp(0.0, 1.0) - p).length() }
                // a small circle is meant anywhere inside of it
                MarkShape::Round { center, radius, .. } => { let r = (p - center).length(); if radius < reach { (r - radius).max(0.0) } else { (r - radius).abs() } }
            };
            // of lines on each other the one that is seen
            let best = done.hits.iter().map(|h| (off(&h.mark.shape) + if h.mark.seen { 0.0 } else { 0.3 } + if matches!(h.mark.shape, MarkShape::Axis { .. }) { 0.2 } else { 0.0 }, h)).filter(|h| h.0 < reach).min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((_, h)) = best else { d.picks.clear(); return };
            if let Some(k) = d.picks.iter().position(|q| q.0 == h.seat && q.1.of == h.mark.of) { d.picks.remove(k); return }
            // a size lies in one view, between two things at most
            if d.picks.first().is_some_and(|q| q.0 != h.seat) { d.picks.clear() }
            if d.picks.len() > 1 { d.picks.remove(0); }
            d.picks.push((h.seat, h.mark, h.real));
            if d.picks.len() == 2 && d.offers(false).is_empty() { i.message = Some(Text::new("There is no size between these two: they are not parallel.")) }
        });
    }
    /// The sheet as a file: "pdf" or "dxf".
    pub fn sheet_file(&self, kind: &str) -> Result<Vec<u8>, Text> {
        self.settle(Duration::from_secs(60));
        let i = self.0.lock();
        let (Some(d), Some(l)) = (&i.desk, &i.design.leaf) else { return Err(Text::new("Open the drawing first.")) };
        let Some((_, done)) = d.done.as_ref().filter(|x| x.0 == i.wanted && i.computed == i.wanted) else { return Err(Text::new("The views are still being drawn.")) };
        if done.sheet.lines.is_empty() { return Err(done.said.clone().unwrap_or(Text::new("There is nothing on this sheet."))) }
        match kind { "pdf" => Ok(done.sheet.pdf(l.paper, i.store.font.as_ref())), "dxf" => Ok(done.sheet.dxf().into_bytes()), _ => Err(Text::new("There is no file of this kind.")) }
    }
    /// The lines and texts for the page.
    pub fn sheet_lines(&self) -> serde_json::Value {
        let i = self.0.lock();
        let Some(d) = &i.desk else { return serde_json::Value::Null };
        let r = |v: f64| (v * 100.0).round() / 100.0;
        let flat = |p: &Piece, out: &mut Vec<f64>| for (k, q) in p.line().into_iter().enumerate() { if k > 0 || out.is_empty() { out.extend([r(q.x), r(q.y)]) } };
        let empty = Arc::default();
        let done = d.done.as_ref().map_or(&empty, |x| &x.1);
        // what goes on from where the last one ended is one line, so dashes run through
        let mut lines: Vec<(Pen, Vec<f64>)> = Vec::new();
        let mut end: Option<(Pen, Vec2)> = None;
        for (p, pen) in &done.sheet.lines {
            if end.is_none_or(|e| e.0 != *pen || (e.1 - p.from).length() > 1e-6) { lines.push((*pen, Vec::new())) }
            flat(p, &mut lines.last_mut().expect("just added").1);
            end = Some((*pen, p.to));
        }
        let picked: Vec<Vec<f64>> = d.picks.iter().map(|q| match q.1.shape {
            MarkShape::Line { a, b } | MarkShape::Axis { a, b } => vec![r(a.x), r(a.y), r(b.x), r(b.y)],
            MarkShape::Round { center, radius, .. } => { let e = center + vec2(radius, 0.0); let mut o = Vec::new(); flat(&Piece { curve: 0, from: e, to: e, center, sweep: std::f64::consts::TAU }, &mut o); o }
        }).collect();
        let hold = |w: &Words| match w.hold { Hold::Start => 0, Hold::Middle => 1, Hold::End => 2 };
        let (w, h) = done.sheet.page.unwrap_or_else(|| { let p = i.design.leaf.as_ref().map_or(Paper::A4, |l| l.paper).size(); (p.1, p.0) });
        let marked = d.size.and_then(|s| done.sizes.iter().find(|z| z.0 == s)).map(|z| [r(z.1.x), r(z.1.y)]);
        serde_json::json!({
            "number": d.number, "w": w, "h": h,
            "lines": lines.iter().map(|(p, l)| serde_json::json!([p.layer().to_lowercase(), p.look(true).0, p.look(true).1, l])).collect::<Vec<_>>(),
            "arrows": done.sheet.arrows.iter().map(|a| a.iter().flat_map(|p| [r(p.x), r(p.y)]).collect::<Vec<_>>()).collect::<Vec<_>>(),
            "words": done.sheet.words.iter().map(|w| serde_json::json!({"x": r(w.at.x), "y": r(w.at.y), "h": r(w.height), "text": w.text, "turn": r(w.turn), "hold": hold(w), "small": w.small})).collect::<Vec<_>>(),
            "picked": picked, "size": marked,
        })
    }
}

impl Desk {
    /// The sizes that can be taken from what is picked, with what they would say.
    fn offers(&self, inches: bool) -> Vec<(Way, String)> {
        let n = |v: f64| leaf::number(v, inches);
        match &self.picks[..] {
            [(_, _, MarkShape::Line { a, b })] => vec![(Way::Long, format!("Length {}", n((*b - *a).length())))],
            [(_, _, MarkShape::Round { radius, whole: true, .. })] => vec![(Way::Round, format!("Diameter {}", n(2.0 * radius)))],
            [(_, _, MarkShape::Round { radius, .. })] => vec![(Way::Round, format!("Radius {}", n(*radius)))],
            [(_, _, a), (_, _, b)] => {
                let both = matches!((a, b), (MarkShape::Round { .. }, MarkShape::Round { .. }));
                let v = |w| leaf::between(a, b, w).map(|x| x.0);
                let mut out = Vec::new();
                if both {
                    // only to the side or only up says something else when the two do not stand level or upright
                    let (x, y) = (v(Way::Across), v(Way::Up));
                    if let Some(x) = x { out.push((Way::Across, format!("Distance across {}", n(x)))) }
                    if let Some(y) = y { out.push((Way::Up, format!("Distance up {}", n(y)))) }
                    if let (Some(_), Some(_), Some(d)) = (x, y, v(Way::Apart)) { out.push((Way::Apart, format!("Straight distance {}", n(d)))) }
                } else if let Some(d) = v(Way::Apart) { out.push((Way::Apart, format!("Distance {}", n(d)))) }
                out
            }
            _ => Vec::new(),
        }
    }
}

fn way_name(w: Way) -> &'static str {
    match w { Way::Long => "long", Way::Round => "round", Way::Apart => "apart", Way::Across => "across", Way::Up => "up" }
}

impl Inner {
    fn sheet_waits(&self) -> bool {
        self.desk.as_ref().is_some_and(|d| self.computed == self.wanted && self.drag.is_none() && d.done.as_ref().is_none_or(|x| x.0 != self.computed || d.inches != self.inches()))
    }
    /// Everything is drawn as the design is now, or no sheet is open.
    pub(super) fn sheet_settled(&self) -> bool {
        self.desk.as_ref().is_none_or(|d| d.done.as_ref().is_some_and(|x| x.0 == self.wanted && d.inches == self.inches()))
    }
    fn leaf_body(&self) -> Option<u32> {
        let wish = self.design.leaf.as_ref()?.body;
        self.state.bodies.iter().find(|b| b.id == wish).or(self.state.bodies.first()).map(|b| b.id)
    }
    fn leaf_title(&self, body: u32) -> String {
        let n = self.state.bodies.iter().position(|b| b.id == body).unwrap_or(0) + 1;
        if self.state.bodies.len() < 2 { self.design.title.clone() } else if self.design.title.is_empty() { format!("Part {n}") } else { format!("{} {n}", self.design.title) }
    }
    /// Undo can take the sheet away, too.
    pub(super) fn keep_desk(&mut self) {
        if self.design.leaf.is_none() && let Some((j, ..)) = self.desk.take().and_then(|d| d.job) { j.cancel() }
    }
    /// The part or the sheet has changed: what is being drawn is of no use any more.
    pub(super) fn leave_views(&mut self) {
        if let Some((j, ..)) = self.desk.as_ref().and_then(|d| d.job.as_ref()) { j.cancel() }
    }
    /// The things in `act` that belong to the sheet.
    pub(super) fn desk_act(&mut self, what: &str) -> bool {
        let Some(d) = &mut self.desk else { return false };
        if let Some(way) = what.strip_prefix("size:") {
            let picks = std::mem::take(&mut d.picks);
            d.picks = picks.clone();
            let Some((way, _)) = d.offers(false).into_iter().find(|o| way_name(o.0) == way) else { return true };
            d.picks.clear();
            d.number += 1;
            // the front view may show the part cut open
            let open = d.done.as_ref().and_then(|x| x.1.open.clone());
            let Some(body) = self.leaf_body() else { return true };
            let whole = self.state.body(body).map(|b| b.solid.clone());
            let held = |q: &(Seat, Mark, MarkShape)| leaf::hold(&q.1, match &open { Some(o) if q.0 == Seat::Front => o, _ => whole.as_ref()? });
            let (a, b) = (picks.first().and_then(held), picks.get(1).map(held));
            let (Some(a), true) = (a, b != Some(None)) else { self.message = Some(Text::new("This line can't get a size.")); return true };
            let seat = picks[0].0;
            self.changing(|d| if let Some(l) = &mut d.leaf {
                let new = Size { id: l.next, seat, way, a, b: b.flatten() };
                if !l.sizes.iter().any(|s| s.seat == new.seat && s.way == new.way && s.a == new.a && s.b == new.b) && l.sizes.len() < 200 { l.next += 1; l.sizes.push(new) }
            });
            return true;
        }
        if let Some(id) = what.strip_prefix("unsize:").and_then(|i| i.parse::<u32>().ok()) {
            d.size = None;
            self.changing(|d| if let Some(l) = &mut d.leaf { l.sizes.retain(|s| s.id != id) });
            return true;
        }
        false
    }
    pub(super) fn drawing_views(&self) -> Option<Busy> {
        let (_, percent, since) = self.desk.as_ref()?.job.as_ref()?;
        (since.elapsed() > Duration::from_millis(400)).then(|| Busy { what: Text::new("Drawing the views"), percent: percent.load(Ordering::Relaxed).clamp(0, 99), can_cancel: true, opens: false })
    }
    pub(super) fn shown_leaf(&self) -> Option<ShownLeaf> {
        let (d, l) = (self.desk.as_ref()?, self.design.leaf.as_ref()?);
        let name = |s: (u32, u32)| format!("{}:{}", s.0, s.1);
        let done = d.done.as_ref().map(|x| &x.1);
        let lost = |id: u32| done.is_some_and(|x| x.lost.contains(&id));
        let text = |s: &Size| done.and_then(|x| x.sizes.iter().find(|z| z.0 == s.id)).map_or_else(String::new, |z| z.2.clone());
        let gone = l.sizes.iter().filter(|s| lost(s.id)).count();
        Some(ShownLeaf {
            number: d.number,
            paper: l.paper,
            third: l.third_angle(),
            scale: l.scale.map_or("auto".into(), name),
            drawn: done.filter(|x| x.scale.1 > 0).map_or_else(String::new, |x| name(x.scale)),
            scales: SCALES.iter().map(|s| name(*s)).collect(),
            seats: l.seats.clone(),
            hidden: l.hidden.unwrap_or(d.usual_hidden),
            holes: l.holes,
            cut: l.cut,
            body: self.leaf_body().unwrap_or(0),
            bodies: self.state.bodies.iter().enumerate().map(|(n, b)| (b.id, format!("Part {}", n + 1))).collect(),
            material: l.material.clone(),
            person: l.person.clone(),
            note: l.note.clone(),
            date: l.date.clone(),
            sizes: l.sizes.iter().map(|s| LeafSize { id: s.id, text: text(s), picked: d.size == Some(s.id), lost: lost(s.id) }).collect(),
            offers: d.offers(self.inches()).into_iter().map(|(w, t)| ShownRule { id: way_name(w).into(), name: Text::new("%1%").with(t) }).collect(),
            said: done.and_then(|x| x.said.clone()).or_else(|| (gone > 0).then(|| if gone == 1 { Text::new("One size is not drawn: its line is gone from the part.") } else { Text::new("%1% sizes are not drawn: their lines are gone from the part.").with(gone) })),
            ready: self.sheet_settled(),
        })
    }
}
