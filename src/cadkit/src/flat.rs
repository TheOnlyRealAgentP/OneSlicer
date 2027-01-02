//! Drawings from DXF and SVG files, and files made from drawings.

use super::pen::PenTool;
use super::*;
use crate::prims::{MOST, Prims};
use crate::sheet::{Paper, Sheet};
use crate::sketch::{Shape as Line, Sketch};
use crate::{dxf, svg};

/// Larger files are no drawings one could work with.
const LARGE: usize = 60 << 20;

/// What was read: the drawing around the middle of its box, how much was left out, and whether its unit is known.
fn read(data: &[u8]) -> Result<(Sketch, usize, bool), Text> {
    if data.len() > LARGE { return Err(Text::new("This file is too large for a drawing.")) }
    if data.starts_with(b"AutoCAD Binary DXF") { return Err(Text::new("This is a binary DXF file. Save it as an ASCII DXF, or as an SVG, and open that.")) }
    if data.starts_with(&[0x1f, 0x8b]) { return Err(Text::new("This file is compressed. Save it as a plain SVG and open that.")) }
    if data.starts_with(b"AC10") { return Err(Text::new("DWG is a closed format. Save it as DXF and open that.")) }
    let text = String::from_utf8_lossy(data);
    let nothing = || Text::new("This is not a file with a drawing. It can be a DXF or an SVG file.");
    let (prims, left_out, known) = if text.contains("<svg") || text.contains(":svg") { let r = svg::read(&text).ok_or_else(nothing)?; (r.prims, r.left_out, true) } else { let r = dxf::read(&text).ok_or_else(nothing)?; (r.prims, r.left_out, r.unit_known) };
    if prims.too_many { return Err(Text::new("This drawing has more than %1% lines. That is too much to work with here.").with(MOST)) }
    let Some((low, high)) = Prims::bounds(&prims) else {
        return Err(if left_out > 0 { Text::new("There are no lines in this file, only things like texts and pictures. Turn them into paths in the program they come from.") } else { Text::new("There are no lines in this file.") });
    };
    // around the middle, on whole hundredths, so sizes stay as they are in the file
    let m = (low + high) * -0.5;
    let s = prims.into_sketch(solidkit::vec2(snap(m.x, 0.01), snap(m.y, 0.01)));
    if s.curves.is_empty() || !s.is_sound() { return Err(nothing()) }
    Ok((s, left_out, known))
}

impl Session {
    /// Opens a DXF or SVG file as a drawing on the ground, on the sheet it was chosen for. False: the user has gone on.
    pub fn open_drawing(&self, ticket: Ticket, name: &str, data: &[u8]) -> Result<bool, Text> {
        let (sketch, left_out, known) = read(data)?;
        let _sheets = self.0.sheets();
        if !self.wanted_here(ticket, name) { return Ok(false) }
        self.edit(|i| {
            i.close_drawing();
            let (first, mut step) = (i.design.steps.is_empty(), 0);
            let title = plain_name(name).to_string();
            i.changing(|d| { step = d.add(What::Draw { on: None, plane: Plane::default(), sketch }); if first && d.title.is_empty() { d.title = title } });
            i.open_drawing(step, PenTool::Move);
            i.guess_unit(!known);
            i.message = match (known, left_out) {
                (true, 0) => None,
                (true, n) => Some(left(n)),
                (false, 0) => Some(Text::new("The file does not say its unit. Millimeters were taken.")),
                (false, _) => Some(Text::new("The file does not say its unit, so millimeters were taken. Texts and other things without an outline were left out.")),
            };
        });
        Ok(true)
    }
    pub fn say(&self, t: Text) {
        self.edit(|i| i.message = Some(t));
    }
    /// The open drawing, or the one what is selected was made from, or the only one, as a file: "dxf", "svg" or "pdf". A PDF
    /// has the real size; the second value says so when the usual paper was too small for it.
    pub fn drawing_file(&self, kind: &str, paper: Paper) -> Result<(Vec<u8>, Option<Text>), Text> {
        self.settle(std::time::Duration::from_secs(60));
        let i = self.0.lock();
        let id = i.drawing_at_hand().ok_or(Text::new("Open the drawing first."))?;
        let Some(What::Draw { sketch, .. }) = i.design.step(id).map(|s| &s.what) else { return Err(Text::new("Open the drawing first.")) };
        if sketch.curves.is_empty() { return Err(Text::new("There is nothing in this drawing yet.")) }
        // what formulas and rules made of it counts, not how it was drawn
        let sketch = i.state.drawings.get(&id).filter(|_| i.computed == i.wanted).map_or(sketch, |d| &d.sketch);
        let s = Sheet::of(sketch, &i.design.title);
        Ok(match kind {
            "dxf" => (s.dxf().into_bytes(), None),
            "svg" => (s.svg().into_bytes(), None),
            "pdf" => { let ((w, h), usual) = s.page(paper); (s.pdf(paper, None), (!usual).then(|| Text::new("The drawing is larger than the paper, so the page is %1% x %2%. Printed at 100 percent it has the real size.").with_length(w.ceil()).with_length(h.ceil()))) }
            _ => return Err(Text::new("There is no file of this kind.")),
        })
    }
}
fn left(n: usize) -> Text {
    if n == 1 { Text::new("One thing without an outline, like a text, was left out.") } else { Text::new("%1% things without an outline, like texts, were left out.").with(n) }
}

impl Inner {
    /// Drawings nothing is made of: they stay in the picture, and a touch goes on with them.
    pub(super) fn loose(&self) -> Vec<u32> {
        let used = |id: u32| self.design.steps.iter().any(|s| matches!(&s.what, What::Shape { drawn: Some(d), .. } if d.draw == id));
        let open = self.pen.as_ref().map(|p| p.step);
        self.design.steps.iter().filter(|s| matches!(s.what, What::Draw { .. }) && Some(s.id) != open && !used(s.id)).map(|s| s.id).collect()
    }
    pub(super) fn loose_lines(&self) -> Vec<LooseLine> {
        self.loose().iter().filter_map(|id| self.state.drawings.get(id)).flat_map(|d| d.sketch.curves.iter().map(|c| LooseLine { points: d.sketch.line_of(c.id).into_iter().map(|q| p3(d.frame.to_world(solidkit::vec3(q.x, q.y, 0.0))).map(|v| snap(v, 1e-4))).collect(), help: c.help })).collect()
    }
    /// The box around the drawings that are to be seen, with the open one.
    pub(super) fn drawings_box(&self) -> solidkit::Box3 {
        let mut all = self.loose();
        all.extend(self.pen.as_ref().map(|p| p.step));
        solidkit::Box3::of(all.iter().filter_map(|id| self.state.drawings.get(id)).filter_map(|d| {
            let (l, h) = Sheet::of(&d.sketch, "").bounds()?;
            Some([(l.x, l.y), (h.x, l.y), (h.x, h.y), (l.x, h.y)].map(|(x, y)| d.frame.to_world(solidkit::vec3(x, y, 0.0))))
        }).flatten())
    }
    /// The loose drawing that is touched, when no part is in front of it: one of its lines, or an area of it.
    pub(super) fn touched_drawing(&self, t: &Touch, behind: Option<Vec3>) -> Option<u32> {
        let far = behind.map(|p| (p - t.from).dot(t.dir) / t.dir.dot(t.dir));
        self.loose().into_iter().filter_map(|id| {
            let d = self.state.drawings.get(&id)?;
            let p = t.on_plane(d.frame.origin, d.frame.z)?;
            let way = (p - t.from).dot(t.dir) / t.dir.dot(t.dir);
            if far.is_some_and(|f| way > f + 1e-3 * f.abs().max(1.0)) { return None }
            let q = d.frame.to_local(p);
            let q = solidkit::vec2(q.x, q.y);
            let near = d.sketch.curves.iter().any(|c| d.sketch.nearest(c.id, q).is_some_and(|n| (n - q).length() < REACH * t.mm));
            (near || d.areas.iter().any(|a| a.contains(q))).then_some((id, way))
        }).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0)
    }
    pub(super) fn drawing_at_hand(&self) -> Option<u32> {
        if let Some(p) = &self.pen { return Some(p.step) }
        if let Selection::Shape(id) = self.selection && let Some(d) = self.drawing_of(id) { return Some(d) }
        let mut all = self.design.steps.iter().filter(|s| matches!(s.what, What::Draw { .. }));
        match (all.next(), all.next()) { (Some(s), None) => Some(s.id), _ => None }
    }
    /// The drawing 25.4 times as large: its file was in inches and did not say so.
    pub(super) fn from_inches(&mut self) {
        let Some(mut s) = self.sketch().cloned() else { return };
        for p in &mut s.points { p.at = p.at.map(|v| v * 25.4) }
        for c in &mut s.curves { if let Line::Circle { radius, .. } = &mut c.shape { *radius *= 25.4 } }
        self.message = None;
        if s.is_sound() { self.change_sketch(s) } else { self.message = Some(Text::new("That would be too large.")) }
    }
}
