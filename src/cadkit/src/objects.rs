//! Ready-made designs with a few sizes that have names, for the shelf of useful objects: built with other values, or opened in the
//! design tool. They are made by `examples/objects.rs`.

use crate::design::{Computer, Design, Store, What};
use crate::formula::{Formula, Unit};
use crate::letters::Font;
use crate::session::{ForPlate, for_plate};
use crate::text::{Text, number};
use solidkit::Job;

/// Gives the named sizes other values, and text steps other words. Lengths in millimeters.
pub fn with_values<'a>(design: &mut Design, sizes: impl IntoIterator<Item = (&'a str, f64)>, texts: impl IntoIterator<Item = (u32, &'a str)>) -> Result<(), Text> {
    for (name, v) in sizes {
        if !v.is_finite() { return Err(Text::new("This number can't be read.")) }
        let Some(n) = design.names.iter_mut().find(|n| n.0 == name) else { return Err(Text::new("There is no size called \"%1%\" here.").with(name)) };
        // (they come in millimeters; angles and numbers have no unit)
        n.1 = if is_length(&n.1) { format!("{} mm", number(v)) } else { number(v) };
    }
    for (step, words) in texts {
        let mut there = false;
        design.change(step, |w| if let What::Shape { text, .. } = w { *text = words.into(); there = true });
        if !there { return Err(Text::new("There is no text to change here.")) }
    }
    Ok(())
}

/// The parts of a design as meshes for the plate, without a design tool. An error in plain words when a step can't be done with
/// these sizes.
pub fn build(design: &Design, font: Option<Font>, job: &Job) -> Result<Vec<ForPlate>, Text> {
    let store = Store { font, ..Store::default() };
    let state = Computer::default().compute(design, &store, job).ok_or_else(|| Text::new("Canceled."))?;
    if let Some(n) = state.notes.iter().find(|n| n.left_out) { return Err(n.text.clone()) }
    for_plate(&state, design, &store.models)
}

fn is_length(source: &str) -> bool {
    Formula::parse(source).is_ok_and(|f| f.compute(Unit::Millimeter, |_| None).is_ok_and(|q| q.power == 1))
}

/// A size that has a name and can be changed.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Named {
    pub name: String,
    /// the same in words
    pub label: String,
    pub value: String,
    /// "mm", "in", or nothing for an angle or a number
    pub unit: &'static str,
}
/// Those that are numbers; the ones that follow from others are not shown.
pub fn named(design: &Design, inches: bool) -> Vec<Named> {
    design.names.iter().filter_map(|(n, v)| {
        let f = Formula::parse(v).ok().filter(|f| f.is_number() || f.is_length())?;
        let q = f.compute(design.unit(), |_| None).ok()?;
        let mut label = design.labels.iter().find(|l| l.0 == *n).map_or_else(|| n.replace('_', " "), |l| l.1.clone());
        if let Some(c) = label.get(..1) { label = c.to_uppercase() + &label[1..] }
        let (value, unit) = if q.power == 1 { if inches { (q.value / 25.4, "in") } else { (q.value, "mm") } } else { (q.value, "") };
        Some(Named { name: n.clone(), label, value: number(value), unit })
    }).collect()
}
/// What is kept when somebody types another value for a named size, who sees inches or millimeters.
pub fn typed(design: &Design, name: &str, typed: &str, inches: bool) -> Result<String, Text> {
    let f = Formula::parse(typed).map_err(|p| p.text)?;
    let names = design.values();
    let of = |n: &str| names.get(n)?.as_ref().ok().copied();
    let seen = if inches { Unit::Inch } else { Unit::Millimeter };
    let q = f.compute(seen, of).map_err(|p| p.text)?;
    let length = design.names.iter().any(|n| n.0 == name && is_length(&n.1));
    if !length { return Ok(typed.trim().into()) }
    q.to(crate::formula::Kind::Length, seen)?;
    // a plain number gets the unit it was meant in
    if q.power == 0 && f.names().next().is_none() { return Ok(format!("{} {}", number(q.value), if inches { "in" } else { "mm" })) }
    Formula::typed_in(typed, seen, design.unit(), of).ok_or_else(|| Text::new("Write the unit behind each length, for example \"%1%\".").with(if inches { "1 in" } else { "1 mm" }))
}
