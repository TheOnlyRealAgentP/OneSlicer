//! What can be chosen about a maker, and what was chosen. The screens show the fields as they are described here.
use crate::{Result, Say};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// a length in mm: from, to
    Size(f64, f64),
    /// shown with a slider: from, to, the unit's sign
    Slider(f64, f64, &'static str),
    /// whole numbers
    Count(u32, u32),
    /// one of these: id and name
    Choice(&'static [(&'static str, &'static str)]),
    Switch,
    /// at most so many letters
    Text(usize),
    /// the same, and never kept or shown again
    Secret(usize),
    Color,
    /// a curve drawn with a finger: numbers from 0.1 to 1, one for each place from the bottom up; curves to start with (name, numbers)
    Curve(&'static [(&'static str, &'static str)]),
}

/// A field that is only there when another one has one of these values.
pub type When = (&'static str, &'static [&'static str]);

#[derive(Clone, Copy, Debug)]
pub struct Field {
    pub key: &'static str,
    pub name: &'static str,
    /// a few words below the name, or none
    pub note: &'static str,
    pub kind: Kind,
    /// what it begins with; numbers are written as numbers, a switch as "on" or "off"
    pub begin: &'static str,
    /// the heading it stands below; the fields with the same one follow each other
    pub section: &'static str,
    pub when: &'static [When],
    /// only for those who asked for more than Easy
    pub more: bool,
}
impl Field {
    pub const fn new(section: &'static str, key: &'static str, name: &'static str, kind: Kind, begin: &'static str) -> Field {
        Field { key, name, note: "", kind, begin, section, when: &[], more: false }
    }
    pub const fn note(mut self, note: &'static str) -> Field {
        self.note = note;
        self
    }
    pub const fn when(mut self, when: &'static [When]) -> Field {
        self.when = when;
        self
    }
    pub const fn more(mut self) -> Field {
        self.more = true;
        self
    }
}

/// What was chosen, by key. A key that was never touched has the field's beginning.
#[derive(Clone, Default)]
pub struct Values {
    fields: &'static [Field],
    set: BTreeMap<&'static str, String>,
}
/// (Nothing of it gets into a log.)
impl std::fmt::Debug for Values {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} values", self.set.len())
    }
}

impl Values {
    pub fn new(fields: &'static [Field]) -> Values {
        Values { fields, set: BTreeMap::new() }
    }
    pub fn fields(&self) -> &'static [Field] {
        self.fields
    }
    fn field(&self, key: &str) -> Option<&'static Field> {
        self.fields.iter().find(|f| f.key == key)
    }
    pub fn text(&self, key: &str) -> &str {
        self.set.get(key).map(String::as_str).or_else(|| self.field(key).map(|f| f.begin)).unwrap_or("")
    }
    pub fn number(&self, key: &str) -> f64 {
        self.text(key).parse().unwrap_or(0.0)
    }
    pub fn on(&self, key: &str) -> bool {
        self.text(key) == "on"
    }
    pub fn color(&self, key: &str) -> [u8; 3] {
        color(self.text(key)).unwrap_or([128; 3])
    }
    /// Is this field there with what is chosen now?
    pub fn shows(&self, f: &Field) -> bool {
        f.when.iter().all(|(key, these)| these.contains(&self.text(key)) && self.field(key).is_none_or(|g| self.shows(g)))
    }
    /// Takes a value over, brought into the field's limits. Says what is wrong when it is none.
    pub fn set(&mut self, key: &str, value: &str) -> Result<()> {
        let f = self.field(key).ok_or(Say::new("There is nothing of that name."))?;
        let number = |v: &str| v.trim().replace(',', ".").parse::<f64>().ok().filter(|n| n.is_finite()).ok_or(Say::new("This is no number."));
        let v = match f.kind {
            Kind::Size(a, b) => plain(number(value)?.clamp(a, b), 3),
            Kind::Slider(a, b, _) => plain(number(value)?.clamp(a, b), 2),
            Kind::Count(a, b) => plain(number(value)?.round().clamp(f64::from(a), f64::from(b)), 0),
            Kind::Choice(l) => l.iter().find(|x| x.0 == value).ok_or(Say::new("This can't be chosen."))?.0.to_string(),
            Kind::Switch => if matches!(value, "on" | "true") { "on" } else { "off" }.to_string(),
            Kind::Text(n) | Kind::Secret(n) => value.chars().filter(|c| !c.is_control() || *c == '\n').take(n).collect(),
            Kind::Curve(_) => {
                let list = value.split(',').map(|v| v.trim().parse::<f64>().ok().filter(|n| n.is_finite()).map(|n| plain(n.clamp(0.1, 1.0), 3))).collect::<Option<Vec<_>>>();
                list.filter(|l| l.len() == f.begin.split(',').count()).ok_or(Say::new("This can't be chosen."))?.join(",")
            }
            Kind::Color => { let c = color(value).ok_or(Say::new("This is no color."))?; format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]) }
        };
        self.set.insert(f.key, v);
        Ok(())
    }
}

fn color(t: &str) -> Option<[u8; 3]> {
    let t = t.strip_prefix('#')?;
    if t.len() != 6 || !t.is_ascii() { return None }
    let v = u32::from_str_radix(t, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}
/// A number with at most so many digits after the point.
pub fn plain(v: f64, digits: usize) -> String {
    let t = format!("{v:.digits$}");
    let t = if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.') } else { &t };
    if t == "-0" { "0".into() } else { t.into() }
}
