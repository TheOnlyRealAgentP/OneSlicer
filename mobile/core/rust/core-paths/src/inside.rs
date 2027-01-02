//! No tower: after each change of filament, how much is printed where nobody sees it before the first visible line begins?
use crate::file::File;
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct Change {
    pub line: usize,
    pub z: f64,
    pub from: u16,
    pub to: u16,
    /// mm³ printed inside before the first visible line, by kind of line
    pub inside: BTreeMap<String, f64>,
    /// mm³ pushed out without moving, or beside the parts: the printer's own purge, a tower
    pub elsewhere: f64,
    /// the first visible line, 0: none until the next change
    pub visible: usize,
}
impl Change {
    pub fn hidden(&self) -> f64 { self.inside.values().sum() }
}

/// What one sees from outside. Inner walls count as hidden: another wall is in front of them.
fn seen(role: &str) -> bool { ["Outer wall", "Overhang wall", "Top surface", "Bottom surface", "Bridge", "Ironing"].contains(&role) }
fn beside(role: &str) -> bool { role.contains("tower") || role.contains("Skirt") || role.contains("Brim") || role.contains("Custom") || role.contains("Undefined") }

pub fn changes(f: &File, area: f64) -> Vec<Change> {
    let mut out: Vec<Change> = vec![];
    let mut tool = None;
    // since the change; a pull-back that comes out again is no purge
    let mut pulled = 0f64;
    for m in &f.moves {
        if tool != Some(m.tool) {
            if let Some(from) = tool { out.push(Change { line: m.line, z: m.layer, from, to: m.tool, inside: BTreeMap::new(), elsewhere: 0., visible: 0 }) }
            tool = Some(m.tool);
            pulled = 0.;
        }
        let Some(c) = out.last_mut().filter(|c| c.visible == 0) else { continue };
        if m.e < 0. { pulled -= m.e; continue }
        if m.length <= 0. {
            let back = m.e.min(pulled);
            pulled -= back;
            c.elsewhere += (m.e - back) * area;
            continue;
        }
        if m.e == 0. { continue }
        let role = f.role(m);
        if beside(role) { c.elsewhere += m.e * area } else if seen(role) { c.visible = m.line } else { *c.inside.entry(role.to_string()).or_default() += m.e * area }
    }
    out
}
