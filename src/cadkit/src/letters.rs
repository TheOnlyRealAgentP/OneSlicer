//! Outlines of letters from a font file, exact curves and all.

use crate::text::Text;
use solidkit::make::{FillRule, Path2, Region, SegmentKind};
use solidkit::{Vec2, vec2};
use std::sync::Arc;
use ttf_parser::{Face, GlyphId, OutlineBuilder};

/// Most letters in one text.
pub const MOST_LETTERS: usize = 200;

/// A font file that was read once to make sure that it is one.
#[derive(Clone)]
pub struct Font(Arc<Vec<u8>>);

struct Outline {
    paths: Vec<Path2>,
    now: Option<Path2>,
    scale: f64,
    at: Vec2,
}

impl Outline {
    fn p(&self, x: f32, y: f32) -> Vec2 {
        vec2(self.at.x + f64::from(x) * self.scale, self.at.y + f64::from(y) * self.scale)
    }
    fn add(&mut self, to: Vec2, kind: SegmentKind) {
        if let Some(p) = self.now.take() {
            self.now = Some(p.to(to, kind));
        }
    }
}

impl OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.close();
        self.now = Some(Path2::new(self.p(x, y)));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.add(self.p(x, y), SegmentKind::Line);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.add(self.p(x, y), SegmentKind::Quad { c: self.p(x1, y1) });
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.add(self.p(x, y), SegmentKind::Cubic { c1: self.p(x1, y1), c2: self.p(x2, y2) });
    }
    fn close(&mut self) {
        self.paths.extend(self.now.take());
    }
}

impl makers::Letters for Font {
    fn line(&self, text: &str, height: f64) -> Option<(Vec<Path2>, f64)> {
        self.line(text, height)
    }
}

impl Font {
    pub fn new(data: Vec<u8>) -> Result<Font, Text> {
        Face::parse(&data, 0).map_err(|_| Text::new("This font can't be read."))?;
        Ok(Font(Arc::new(data)))
    }

    /// One line of text that begins at the origin and stands on the x axis, and its width. None: a letter is missing in the font.
    pub fn line(&self, text: &str, height: f64) -> Option<(Vec<Path2>, f64)> {
        let face = Face::parse(&self.0, 0).ok()?;
        let capital = face.capital_height().filter(|h| *h > 0).map_or_else(|| f64::from(face.units_per_em()) * 0.7, f64::from);
        let scale = height / capital;
        let (mut paths, mut x, mut before) = (Vec::new(), 0.0, None);
        for c in text.chars().filter(|c| !c.is_control()) {
            let g = face.glyph_index(c)?;
            if let Some(b) = before { x += kerning(&face, b, g) * scale }
            before = Some(g);
            let mut o = Outline { paths: Vec::new(), now: None, scale, at: vec2(x, 0.0) };
            face.outline_glyph(g, &mut o);
            o.close();
            paths.extend(o.paths);
            x += f64::from(face.glyph_hor_advance(g).unwrap_or(0)) * scale;
        }
        Some((paths, x))
    }
    /// The text as one outline around the origin. `height` is the height of a capital letter.
    pub fn outline(&self, text: &str, height: f64) -> Result<Region, Text> {
        let face = Face::parse(&self.0, 0).map_err(|_| Text::new("This font can't be read."))?;
        if text.trim().is_empty() {
            return Err(Text::new("Type a text."));
        }
        if text.chars().count() > MOST_LETTERS {
            return Err(Text::new("The text is too long. %1% letters is the limit.").with(MOST_LETTERS));
        }
        let capital = face.capital_height().filter(|h| *h > 0).map_or_else(|| f64::from(face.units_per_em()) * 0.7, f64::from);
        let scale = height / capital;
        let line = f64::from(face.height()) * scale;
        let mut paths = Vec::new();
        for (row, words) in text.lines().enumerate() {
            let mut glyphs: Vec<(GlyphId, f64)> = Vec::new();
            let mut x = 0.0;
            for c in words.chars().filter(|c| !c.is_control()) {
                let Some(g) = face.glyph_index(c) else {
                    return Err(Text::new("The font has no \"%1%\".").with(c));
                };
                if let Some((before, _)) = glyphs.last() {
                    x += kerning(&face, *before, g) * scale;
                }
                glyphs.push((g, x));
                x += f64::from(face.glyph_hor_advance(g).unwrap_or(0)) * scale;
            }
            for (g, at) in glyphs {
                let mut o = Outline { paths: Vec::new(), now: None, scale, at: vec2(at - x / 2.0, -(row as f64) * line) };
                face.outline_glyph(g, &mut o);
                o.close();
                paths.extend(o.paths);
            }
        }
        if paths.is_empty() {
            return Err(Text::new("Type a text."));
        }
        // letters of modern fonts are drawn with strokes that overlap
        let mut region = Region::new(paths);
        region.rule = FillRule::NonZero;
        let rows = text.lines().count() as f64;
        let middle = height / 2.0 - (rows - 1.0) * line / 2.0;
        for p in &mut region.paths {
            shift(p, -middle);
        }
        Ok(region)
    }
}

fn shift(p: &mut Path2, y: f64) {
    p.start.y += y;
    for s in &mut p.segments {
        s.to.y += y;
        match &mut s.kind {
            SegmentKind::Quad { c } => c.y += y,
            SegmentKind::Cubic { c1, c2 } => {
                c1.y += y;
                c2.y += y;
            }
            SegmentKind::Line | SegmentKind::Arc { .. } => {}
        }
    }
}

fn kerning(face: &Face<'_>, a: GlyphId, b: GlyphId) -> f64 {
    let tables = face.tables().kern.into_iter().flat_map(|k| k.subtables);
    tables.filter(|t| t.horizontal && !t.has_cross_stream && !t.variable).filter_map(|t| t.glyphs_kerning(a, b)).map(f64::from).sum()
}
