//! Screw threads in the hands of the user: touching a pin or a hole, choosing a size, what fits to it, and what should be known.

use super::*;
use crate::thread::{self, Spec};

/// Something with names to choose from. For `act`: "pick:" and the name.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Pick {
    pub name: &'static str,
    pub options: Vec<&'static str>,
    pub now: usize,
}
const OWN: &str = "Own size";
/// What a nozzle can do: threads from this many nozzle widths of pitch on come out well, and below the second number not at all.
const WELL: f64 = 3.0;
const HARDLY: f64 = 2.4;

impl Inner {
    fn nozzle(&self) -> f64 {
        self.printing.map_or(0.4, |p| p.nozzle)
    }
    /// The row people here buy from.
    fn row(&self) -> &'static [thread::Known] {
        if self.inches() { &thread::INCH } else { &thread::METRIC }
    }

    /// The tool was taken, and this was touched.
    pub(super) fn cut_thread(&mut self, t: &Touch) {
        let found = self.hit(t).and_then(|(body, face, point, _)| {
            let s = &self.state.body(body)?.solid;
            // a flat end or a bevel was meant for the pin or hole it belongs to
            let near = |f: &FaceId| s.faces()[*f as usize].loops.iter().flatten().flat_map(|e| s.edges()[e.0 as usize].faces).collect::<Vec<_>>();
            let (f, r) = std::iter::once(face).chain(near(&face)).find_map(|f| Some((f, thread::round(s, f)?)))?;
            Some((body, FaceRef::of(s, f)?, r, r.frame.to_local(point).z))
        });
        let Some((body, face, round, z)) = found else {
            self.message = Some(Text::new("Threads go onto round pins and into round holes. Touch one of them."));
            return;
        };
        let (d, pitch, length) = round.suits(self.inches());
        let gap = Spec::usual_gap(d, pitch, self.nozzle());
        // only a part of it: from the end that is open, or that was touched
        let lower = match round.open { [true, false] => true, [false, true] => false, _ => z < (round.from + round.to) / 2.0 };
        let on = face.step;
        self.add_dress(What::Thread { body, face, diameter: d.into(), pitch: pitch.into(), gap: gap.into(), length: length.into(), lower });
        // what is repeated already gets it too: the thread belongs before its copies
        if let Some(k) = self.design.steps.iter().position(|s| matches!(&s.what, What::Repeat { of, .. } if *of == on)) {
            let steps = &mut Arc::make_mut(&mut self.design).steps;
            if let Some(new) = steps.pop() { steps.insert(k, new) }
        }
    }

    /// The step that is selected, if it has a thread, with its numbers.
    fn threaded(&self) -> Option<(u32, Spec)> {
        let Selection::Shape(id) = self.selection else { return None };
        match &self.design.step(id)?.what { What::Thread { .. } => {} What::Shape { kind, .. } if kind.has_thread() => {} _ => return None }
        let n = self.numbers();
        let g = |k: &str| n.iter().find(|n| n.0 == k).map_or(0.0, |n| n.1);
        Some((id, Spec { d: g("diameter"), pitch: g("pitch"), gap: g("gap") }))
    }
    /// A size with a name needs no numbers for diameter and pitch.
    pub(super) fn named_thread(&self) -> bool {
        self.threaded().is_some_and(|(_, s)| thread::known(s.d, s.pitch).is_some())
    }
    pub(super) fn pick(&self) -> Option<Pick> {
        let (_, s) = self.threaded()?;
        let other = if self.inches() { &thread::METRIC[..] } else { &thread::INCH[..] };
        let mut options: Vec<&'static str> = self.row().iter().chain(other).map(|k| k.name).collect();
        let now = thread::known(s.d, s.pitch).and_then(|k| options.iter().position(|o| *o == k.name)).unwrap_or(options.len());
        options.push(OWN);
        Some(Pick { name: "Size", options, now })
    }
    pub(super) fn mates(&self) -> Vec<&'static str> {
        let Some((id, s)) = self.threaded() else { return Vec::new() };
        // nobody turns a nut as wide as a hand, and lids are what own sizes are for
        let nut = s.d <= if thread::known(s.d, s.pitch).is_some() { 64.0 } else { 40.0 };
        match self.design.step(id).map(|s| &s.what) {
            Some(What::Thread { .. }) => match self.state.threads.get(&id) { Some(m) if m.hole => vec!["bolt"], Some(_) if nut => vec!["nut", "cap"], Some(_) => vec!["cap"], None => Vec::new() },
            Some(What::Shape { kind: Kind::Bolt, .. }) => if nut { vec!["nut", "cap"] } else { vec!["cap"] },
            Some(What::Shape { kind: Kind::Nut | Kind::Cap, .. }) => vec!["bolt"],
            _ => Vec::new(),
        }
    }

    /// The threads of a part, for the sheet.
    pub(super) fn screws(&self, body: u32) -> Vec<crate::leaf::Screw> {
        let names = self.design.values();
        let values = |n: &Num| match n { Num::Value(v) => *v, Num::Formula { f } => Formula::parse(f).ok().and_then(|f| f.compute(self.design.unit(), |n| names.get(n)?.as_ref().ok().copied()).ok()?.to(formula::Kind::Length, self.design.unit()).ok()).unwrap_or(0.0) };
        self.design.steps.iter().filter(|s| self.owner(s.id) == Some(body)).filter_map(|s| {
            let name = |d: &Num, p: &Num| thread::title(values(d), values(p), self.inches());
            match &s.what {
                What::Thread { diameter, pitch, .. } => { let m = self.state.thread(s.id)?; Some(crate::leaf::Screw { at: m.at, axis: m.axis, name: name(diameter, pitch), radius: m.radius }) }
                What::Shape { kind, sizes, .. } if kind.has_thread() => {
                    let get = |k: &str| sizes.iter().find(|s| s.0 == k).map(|s| &s.1);
                    let (f, _) = self.state.shape(s.id)?;
                    Some(crate::leaf::Screw { at: f.origin, axis: f.z, name: name(get("diameter")?, get("pitch")?), radius: values(get("diameter")?) / 2.0 + 0.3 * values(get("pitch")?) })
                }
                _ => None,
            }
        }).collect()
    }

    pub(super) fn screw_act(&mut self, what: &str) -> bool {
        let Some((id, spec)) = self.threaded() else { return false };
        if let Some(name) = what.strip_prefix("pick:") {
            let (d, pitch) = match thread::named(name) {
                Some(k) => (k.d, k.pitch),
                None if name == OWN => {
                    let pitch = ((spec.d / 12.0 * 2.0).round() / 2.0).clamp(1.0, 6.0);
                    (spec.d, if thread::known(spec.d, pitch).is_some() { pitch + 0.5 } else { pitch })
                }
                None => return true,
            };
            let nozzle = self.nozzle();
            // what was not changed by hand goes along
            let gap = if (spec.gap - Spec::usual_gap(spec.d, spec.pitch, nozzle)).abs() < 1e-6 { Spec::usual_gap(d, pitch, nozzle) } else { spec.gap.min((Spec { d, pitch, gap: 0.0 }.most_gap() * 100.0).floor() / 100.0) };
            self.changing(|x| {
                x.change(id, |w| {
                    set_screw(w, "diameter", d.into());
                    set_screw(w, "pitch", pitch.into());
                    set_screw(w, "gap", gap.into());
                    if let What::Shape { kind: Kind::Nut, sizes, .. } = w && let Some(h) = sizes.iter_mut().find(|s| s.0 == "height") && h.1 == Num::Value(nut_height(spec.d)) { h.1 = nut_height(d).into() }
                });
            });
            return true;
        }
        if what == "other_end" {
            self.changing(|x| { x.change(id, |w| if let What::Thread { lower, .. } = w { *lower = !*lower }); });
            return true;
        }
        let Some(kind) = what.strip_prefix("mate:").and_then(|k| match k { "nut" => Some(Kind::Nut), "cap" => Some(Kind::Cap), "bolt" => Some(Kind::Bolt), _ => None }) else { return false };
        let made = self.state.threads.get(&id);
        let own = self.numbers().into_iter().find(|n| matches!(n.0.as_str(), "height" | "deep")).map(|n| n.1);
        // (a lid sits on the rim before it comes to where the thread runs out)
        let long = made.map(|m| if kind == Kind::Bolt { m.room } else { m.length - 0.5 * spec.pitch }).or(own).unwrap_or(10.0);
        let long = if kind == Kind::Bolt { (long * 2.0).ceil() / 2.0 } else { (long * 2.0).floor() / 2.0 };
        let sizes = [("diameter", spec.d), ("pitch", spec.pitch), ("gap", spec.gap)].into_iter().chain(match kind {
            Kind::Nut => vec![("height", nut_height(spec.d))],
            Kind::Cap => vec![("deep", long.min(4.0 * spec.d)), ("wall", ((1.6 + 0.025 * spec.d) * 5.0).round() / 5.0)],
            _ => vec![("height", long.max(2.0 * spec.pitch).ceil())],
        }).map(|(k, v)| (k.to_string(), Num::Value(v))).collect::<Vec<_>>();
        // beside everything, on the ground
        let wide = match kind { Kind::Cap => spec.d / 2.0 + 5.0, _ => thread::flats(spec.d, spec.pitch) / 2.0 / 0.866 };
        let all = self.state.bodies.iter().map(|b| b.solid.bounds()).reduce(|a, b| a.union(b));
        let place = all.map_or(Place::at(0.0, 0.0), |b| Place::at((b.max.x + wide + 6.0).ceil(), b.center().y.round()));
        // a nut for a thread cut into a part follows that part's thread
        let of = self.design.mates.iter().find(|m| m.0 == id).map_or(id, |m| m.1);
        let mut new = 0;
        self.changing(|x| {
            new = x.add(What::Shape { kind, sizes, text: String::new(), place, how: How::New, body: 0, drawn: None });
            x.mates.push((new, of));
        });
        self.selection = Selection::Shape(new);
        true
    }

    /// What was made for this thread gets its size too; what gets a size of its own does not follow any more.
    pub(super) fn follow_mates(&mut self, before: &Design) {
        if self.design.mates.is_empty() { return }
        let numbers = |d: &Design, id: u32| -> Option<Vec<Num>> {
            Some(match &d.step(id)?.what {
                What::Thread { diameter, pitch, gap, .. } => vec![diameter.clone(), pitch.clone(), gap.clone()],
                What::Shape { sizes, kind, .. } if kind.has_thread() => ["diameter", "pitch", "gap"].iter().map(|k| sizes.iter().find(|s| s.0 == *k).map_or(Num::Value(0.0), |s| s.1.clone())).collect(),
                _ => return None,
            })
        };
        let d = Arc::make_mut(&mut self.design);
        let mut keep = Vec::new();
        for (mate, of) in std::mem::take(&mut d.mates) {
            let (Some(is), Some(want)) = (numbers(d, mate), numbers(d, of)) else { continue };
            if numbers(before, mate).is_some_and(|was| was != is) && is != want { continue }
            if is != want { d.change(mate, |w| for (k, n) in ["diameter", "pitch", "gap"].into_iter().zip(want) { set_screw(w, k, n) }); }
            keep.push((mate, of));
        }
        d.mates = keep;
    }

    pub(super) fn about_thread(&self) -> Vec<Text> {
        let Some((id, s)) = self.threaded() else { return Vec::new() };
        if self.state.note(id).is_some_and(|n| n.left_out) { return Vec::new() }
        let mut out = Vec::new();
        let nozzle = self.nozzle();
        let from = self.row().iter().find(|k| k.pitch >= WELL * nozzle - 1e-9).map_or("M30", |k| k.name);
        let say = |t| Text::new(t).with(format!("{} mm", number(nozzle))).with(from);
        out.push(if s.pitch >= WELL * nozzle - 1e-9 { say("Prints well: with a %1% nozzle that is so from %2% on.") }
            else if s.pitch >= HARDLY * nozzle - 1e-9 { say("Just about printable with a %1% nozzle, in thin layers and slowly. From %2% on it is easy.") }
            else { say("Too fine for a %1% nozzle. Take %2% or larger, or put in a nut one can buy.") });
        out.push(Text::new("The gap is the play between the two threads, half of it on each. Too tight: more. Wobbly: less."));
        if let Some(m) = self.state.threads.get(&id) {
            if !m.stands { out.push(Text::new("It lies on its side. A thread gets cleaner when it stands upright on the plate.")) }
            if m.wall < 0.8 { out.push(Text::new("Only %1% of wall are left behind the thread.").with_length(m.wall)) }
        }
        out
    }
}
fn nut_height(d: f64) -> f64 {
    (thread::nut_height(d) * 10.0).round() / 10.0
}
fn set_screw(w: &mut What, key: &str, to: Num) {
    match w {
        What::Shape { sizes, .. } => match sizes.iter_mut().find(|s| s.0 == key) { Some(s) => s.1 = to, None => sizes.push((key.into(), to)) },
        w => set_dress(w, key, to),
    }
}
