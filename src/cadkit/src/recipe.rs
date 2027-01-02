//! A maker that is a file: questions, and designs of the design tool whose named sizes the answers fill in. A file holds data only, so one
//! that somebody else made can do nothing but describe a part; what it may contain is capped.
//!
//! The file (JSON):
//! - `id`, `name`, `line`, `words`: how it is found
//! - `questions`: {`key`, `name`, `section`, `kind`, `value`, `min`, `max`, `options`, `when`, `note`, `more`}; kinds: size, count,
//!   slider, choice, switch, text, color
//! - `variants`: {`when`, `design`, `parts`}; the first one whose `when` the answers meet is made. Every question that is a number, a
//!   choice (its place in the list, from 0) or a switch (0 or 1) is a named value of the design under its key; so is `nozzle`.
//!   `parts`: {step of a body: key of a color question, and `only`: a switch that has to be on}; `texts`: {step of a text: key of the
//!   text question whose words it shows}
//! - a question may have `drawings` (a small line drawing, SVG path data in a square of 24, for each of its choices) and `remember` (the
//!   screens keep the answer for each printer)
//! - `says`: {`text`, `lengths`: formulas written into its `%1%` ..., `when`, `draw`: a drawing in a field of 200 x 60}: what there is to
//!   know about the part, said under it
//! - `rules`: {`need`: [a, b], `say`, `when`}: `a` has to be at least `b`, both formulas of the names; else the sentence is shown, with
//!   `%1%` for the length `b`

use crate::design::{Computer, Design, Store};
use crate::formula::Formula;
use crate::session::for_plate;
use crate::text::{Text, number};
use makers::form::{Field, Kind, Values, When};
use makers::{Ask, Made, Part, Say};
use serde::Deserialize;

/// The most a maker file may be.
pub const MOST_BYTES: usize = 2 << 20;
const MOST_QUESTIONS: usize = 60;
const MOST_VARIANTS: usize = 24;
const MOST_STEPS: usize = 400;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    format: u32,
    id: String,
    name: String,
    line: String,
    #[serde(default)]
    words: Vec<String>,
    questions: Vec<Question>,
    variants: Vec<Variant>,
    #[serde(default)]
    rules: Vec<Rule>,
    #[serde(default)]
    says: Vec<Says>,
    #[serde(default)]
    settings: std::collections::BTreeMap<String, String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Question {
    key: String,
    name: String,
    /// of a slider: "°"
    #[serde(default)]
    unit: String,
    #[serde(default)]
    section: String,
    kind: String,
    value: String,
    #[serde(default)]
    min: f64,
    #[serde(default)]
    max: f64,
    #[serde(default)]
    options: Vec<(String, String)>,
    #[serde(default)]
    when: Vec<(String, Vec<String>)>,
    #[serde(default)]
    note: String,
    #[serde(default)]
    more: bool,
    #[serde(default)]
    drawings: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    remember: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Says {
    text: String,
    #[serde(default)]
    lengths: Vec<String>,
    #[serde(default)]
    when: Vec<(String, Vec<String>)>,
    #[serde(default)]
    draw: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Variant {
    #[serde(default)]
    when: Vec<(String, Vec<String>)>,
    design: Design,
    #[serde(default)]
    parts: Vec<PartOf>,
    #[serde(default)]
    texts: Vec<(u32, String)>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PartOf {
    body: u32,
    name: String,
    #[serde(default)]
    color: String,
    #[serde(default)]
    only: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    need: (String, String),
    say: String,
    #[serde(default)]
    when: Vec<(String, Vec<String>)>,
}

/// A maker that was read from a file. What the screens are shown lives as long as the program does, like that of the built-in ones, so each
/// file is read once.
pub struct Recipe {
    pub id: &'static str,
    pub name: &'static str,
    pub line: &'static str,
    pub words: &'static [&'static str],
    pub fields: &'static [Field],
    variants: Vec<(&'static [When], Design, Vec<PartOf>, Vec<(u32, String)>)>,
    rules: Vec<(&'static [When], Formula, Formula, &'static str)>,
    settings: Vec<(&'static str, String)>,
    says: Vec<(&'static [When], &'static str, Vec<Formula>, String)>,
    drawings: Vec<(&'static str, Vec<(String, String)>)>,
    remembered: Vec<&'static str>,
}

fn keep(s: &str) -> &'static str {
    Box::leak(s.to_owned().into_boxed_str())
}
fn conditions(w: &[(String, Vec<String>)]) -> &'static [When] {
    Box::leak(w.iter().map(|(k, v)| -> When { (keep(k), Box::leak(v.iter().map(|x| keep(x)).collect::<Vec<_>>().into_boxed_slice())) }).collect::<Vec<_>>().into_boxed_slice())
}
fn wrong(why: &str) -> Text {
    Text::new("This maker file can't be used: %1%.").with(why)
}
fn plain_name(s: &str) -> bool {
    !s.is_empty() && s.len() <= 40 && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

impl Recipe {
    pub fn read(data: &[u8]) -> Result<Recipe, Text> {
        if data.len() > MOST_BYTES { return Err(wrong("it is too large")) }
        let f: File = serde_json::from_slice(data).map_err(|_| wrong("it is not a maker file"))?;
        if f.format != 1 { return Err(wrong("it is of a newer program")) }
        if !plain_name(&f.id) || f.name.is_empty() { return Err(wrong("it has no name")) }
        if f.questions.len() > MOST_QUESTIONS || f.variants.is_empty() || f.variants.len() > MOST_VARIANTS || f.variants.iter().any(|v| v.design.steps.len() > MOST_STEPS) {
            return Err(wrong("it is too large"));
        }
        let mut fields = Vec::new();
        for q in &f.questions {
            if !plain_name(&q.key) || fields.iter().any(|x: &Field| x.key == q.key) { return Err(wrong("two questions have one name")) }
            let range = || if q.min.is_finite() && q.max.is_finite() && q.min < q.max { Ok((q.min, q.max)) } else { Err(wrong("a question has no range")) };
            let kind = match q.kind.as_str() {
                "size" => { let (a, b) = range()?; Kind::Size(a, b) }
                "slider" => { let (a, b) = range()?; Kind::Slider(a, b, keep(&q.unit)) }
                "count" => { let (a, b) = range()?; Kind::Count(a.max(0.0) as u32, b.max(0.0) as u32) }
                "choice" if !q.options.is_empty() && q.options.len() <= 40 => Kind::Choice(Box::leak(q.options.iter().map(|(a, b)| (keep(a), keep(b))).collect::<Vec<_>>().into_boxed_slice())),
                "switch" => Kind::Switch,
                "text" => Kind::Text(if q.max >= 1.0 { q.max.min(200.0) as usize } else { 40 }),
                "color" => Kind::Color,
                _ => return Err(wrong("it asks a kind of question that is not known")),
            };
            let mut x = Field::new(keep(&q.section), keep(&q.key), keep(&q.name), kind, keep(&q.value)).note(keep(&q.note)).when(conditions(&q.when));
            if q.more { x = x.more() }
            fields.push(x);
        }
        let mut rules = Vec::new();
        for r in &f.rules {
            let parse = |s: &str| Formula::parse(s).map_err(|_| wrong("a rule can't be read"));
            rules.push((conditions(&r.when), parse(&r.need.0)?, parse(&r.need.1)?, keep(&r.say)));
        }
        // path data only: letters and numbers of a drawing, nothing a page could take for more
        let drawing = |d: &str| d.len() <= 2000 && d.chars().all(|c| "MmLlHhVvCcSsQqTtAaZz0123456789.,- ".contains(c));
        let (mut drawings, mut remembered, mut says) = (Vec::new(), Vec::new(), Vec::new());
        for (q, x) in f.questions.iter().zip(&fields) {
            if !q.drawings.is_empty() {
                if !q.drawings.values().all(|d| drawing(d)) { return Err(wrong("a drawing can't be read")) }
                drawings.push((x.key, q.drawings.iter().map(|(k, d)| (k.clone(), d.clone())).collect()));
            }
            if q.remember { remembered.push(x.key) }
        }
        for s in f.says.iter().take(20) {
            if !drawing(&s.draw) { return Err(wrong("a drawing can't be read")) }
            let lengths = s.lengths.iter().map(|l| Formula::parse(l).map_err(|_| wrong("a rule can't be read"))).collect::<Result<Vec<_>, _>>()?;
            says.push((conditions(&s.when), keep(&s.text), lengths, s.draw.clone()));
        }
        Ok(Recipe {
            says, drawings, remembered,
            id: keep(&f.id), name: keep(&f.name), line: keep(&f.line),
            words: Box::leak(f.words.iter().take(30).map(|w| keep(w)).collect::<Vec<_>>().into_boxed_slice()),
            fields: Box::leak(fields.into_boxed_slice()),
            variants: f.variants.into_iter().map(|v| (conditions(&v.when), v.design, v.parts, v.texts)).collect(),
            rules,
            settings: f.settings.iter().map(|(k, v)| (keep(k), v.clone())).collect(),
        })
    }

    /// The small drawings of the choices of a question.
    pub fn drawings(&self, key: &str) -> &[(String, String)] {
        self.drawings.iter().find(|d| d.0 == key).map_or(&[], |d| &d.1)
    }
    /// Is the answer to this question kept for each printer?
    pub fn remembers(&self, key: &str) -> bool {
        self.remembered.contains(&key)
    }
    /// What there is to say with these answers, and the drawings that go with it.
    pub fn says(&self, values: &Values, nozzle: f64) -> (Vec<Say>, Vec<&str>) {
        let Ok((d, _)) = self.design(values, nozzle) else { return Default::default() };
        let names = d.values();
        let of = |n: &str| names.get(n)?.as_ref().ok().copied();
        let (mut said, mut drawn) = (Vec::new(), Vec::new());
        for (when, text, lengths, draw) in &self.says {
            if !when.iter().all(|(k, these)| these.contains(&values.text(k))) { continue }
            let mut s = Say::new(text);
            for l in lengths { if let Ok(q) = l.compute(d.unit(), of) { s = s.with_length(q.value) } }
            said.push(s);
            if !draw.is_empty() { drawn.push(draw.as_str()) }
        }
        (said, drawn)
    }
    /// The design of the chosen variant with the answers in its named sizes.
    pub fn design(&self, values: &Values, nozzle: f64) -> Result<(Design, usize), Text> {
        let met = |w: &[When]| w.iter().all(|(k, these)| these.contains(&values.text(k)));
        let (n, (_, design, _, texts)) = self.variants.iter().enumerate().find(|(_, v)| met(v.0)).ok_or_else(|| wrong("nothing of it fits these answers"))?;
        let mut d = design.clone();
        let mut set = |key: &str, text: String| match d.names.iter_mut().find(|x| x.0 == key) {
            Some(x) => x.1 = text,
            None => d.names.push((key.into(), text)),
        };
        set("nozzle", format!("{} mm", number(nozzle)));
        for f in self.fields {
            match f.kind {
                Kind::Size(..) => set(f.key, format!("{} mm", number(values.number(f.key)))),
                Kind::Slider(..) | Kind::Count(..) => set(f.key, number(values.number(f.key))),
                Kind::Choice(l) => set(f.key, l.iter().position(|x| x.0 == values.text(f.key)).unwrap_or(0).to_string()),
                Kind::Switch => set(f.key, u8::from(values.on(f.key)).to_string()),
                Kind::Text(_) | Kind::Secret(_) | Kind::Color | Kind::Curve(_) => {}
            }
        }
        for (step, key) in texts {
            let words = values.text(key).trim().to_string();
            if words.is_empty() { return Err(Text::new("Write something first.")) }
            d.change(*step, |w| if let crate::design::What::Shape { text, .. } = w { *text = words });
        }
        Ok((d, n))
    }
    fn check(&self, values: &Values, d: &Design) -> Result<(), Say> {
        let names = d.values();
        let of = |n: &str| names.get(n)?.as_ref().ok().copied();
        for (when, a, b, say) in &self.rules {
            if !when.iter().all(|(k, these)| these.contains(&values.text(k))) { continue }
            let (Ok(a), Ok(b)) = (a.compute(d.unit(), of), b.compute(d.unit(), of)) else { continue };
            if a.value < b.value - 1e-9 { return Err(Say::new(say).with_length(b.value)) }
        }
        Ok(())
    }

    /// `computer` keeps the results of the steps, so that after one change only what follows it is computed again.
    pub fn make(&self, ask: &Ask, computer: &mut Computer, store: &Store) -> Result<Made, Say> {
        let say = |t: Text| Say { msg: t.msg, args: t.args };
        let (design, n) = self.design(ask.values, ask.printer.nozzle).map_err(say)?;
        self.check(ask.values, &design)?;
        let state = computer.compute(&design, store, ask.job).ok_or_else(|| Say::new(makers::CANCELED))?;
        if let Some(note) = state.notes.iter().find(|x| x.left_out) { return Err(say(note.text.clone())) }
        let parts = for_plate(&state, &design, &store.models).map_err(say)?;
        let about = &self.variants[n].2;
        let parts = parts.into_iter().map(|p| {
            let own = about.iter().find(|a| a.body == p.body);
            let color = own.filter(|a| !a.color.is_empty() && (a.only.is_empty() || ask.values.on(&a.only))).map(|a| ask.values.color(&a.color));
            // its edges are those of the faces of the part, as the design tool draws them
            let drawn = state.bodies.iter().find(|b| b.id == p.body).and_then(|b| b.solid.picture(&solidkit::Draw { detail: None, crease: 30.0 }, ask.job).ok());
            Part { name: own.map_or(p.name, |a| a.name.clone()), mesh: makers::mesh::Mesh { pos: p.mesh.positions, tri: p.mesh.triangles }, glow: None, color, drawn }
        }).collect();
        Ok(Made { parts, solid: false, settings: self.settings.clone(), changes: Vec::new(), notes: self.says(ask.values, ask.printer.nozzle).0 })
    }
}

/// The makers that come with the program as files.
pub fn built_in() -> &'static [Recipe] {
    static ALL: std::sync::OnceLock<Vec<Recipe>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| BUILT_IN.iter().map(|data| Recipe::read(data).unwrap_or_else(|e| panic!("a maker of the program: {e}"))).collect())
}
const BUILT_IN: [&[u8]; 19] = [
    include_bytes!("../../../resources/makers/recipes/box_lid.json"),
    include_bytes!("../../../resources/makers/recipes/name_letters.json"),
    include_bytes!("../../../resources/makers/recipes/organizer.json"),
    include_bytes!("../../../resources/makers/recipes/ornament.json"),
    include_bytes!("../../../resources/makers/recipes/token.json"),
    include_bytes!("../../../resources/makers/recipes/photo_frame.json"),
    include_bytes!("../../../resources/makers/recipes/jar_maker.json"),
    include_bytes!("../../../resources/makers/recipes/name_sign_maker.json"),
    include_bytes!("../../../resources/makers/recipes/coaster_maker.json"),
    include_bytes!("../../../resources/makers/recipes/cable_clip_maker.json"),
    include_bytes!("../../../resources/makers/recipes/shelf_bracket_maker.json"),
    include_bytes!("../../../resources/makers/recipes/phone_stand_maker.json"),
    include_bytes!("../../../resources/makers/recipes/planter_maker.json"),
    include_bytes!("../../../resources/makers/recipes/ruler_maker.json"),
    include_bytes!("../../../resources/makers/recipes/dice_maker.json"),
    include_bytes!("../../../resources/makers/recipes/hinge_maker.json"),
    include_bytes!("../../../resources/makers/recipes/knob_maker.json"),
    include_bytes!("../../../resources/makers/recipes/hose_adapter_maker.json"),
    include_bytes!("../../../resources/makers/recipes/washer_maker.json"),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn file(extra: &str) -> String {
        format!(r#"{{"format":1,"id":"a","name":"A","line":"l","questions":[{{"key":"w","name":"W","kind":"size","value":"10","min":5,"max":50}}],"variants":[{{"design":{{"title":"A","inches":false,"steps":[],"next":1}}}}]{extra}}}"#)
    }

    #[test]
    fn what_is_no_maker_file_is_said_so() {
        assert!(Recipe::read(file("").as_bytes()).is_ok());
        for bad in ["", "{}", "nonsense", &file(r#","run":"rm""#), &file("").replace("\"format\":1", "\"format\":2"), &file("").replace("\"min\":5", "\"min\":500"), &file("").replace("\"id\":\"a\"", "\"id\":\"../x\"")] {
            assert!(Recipe::read(bad.as_bytes()).is_err(), "{bad}");
        }
        assert!(Recipe::read(&vec![b' '; MOST_BYTES + 1]).is_err());
    }

    #[test]
    fn answers_are_named_sizes_and_rules_are_said() {
        let r = Recipe::read(file(r#","rules":[{"need":["w","20 * nozzle + 4"],"say":"At least %1%."}]"#).as_bytes()).unwrap();
        let mut v = Values::new(r.fields);
        let (d, _) = r.design(&v, 0.4).unwrap();
        assert_eq!(d.names.iter().find(|n| n.0 == "w").unwrap().1, "10 mm");
        assert_eq!(r.check(&v, &d).unwrap_err().msg, "At least %1%.");
        v.set("w", "12").unwrap();
        assert!(r.check(&v, &r.design(&v, 0.4).unwrap().0).is_ok());
    }
}
