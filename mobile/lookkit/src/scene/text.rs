//! The millimeters along the edges of the plate, lying on the ground beside it, and the quiet axes in its corner.
use super::Spec;
use super::math::*;
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Stroke, Transform};
use ttf_parser::{Face, OutlineBuilder, Tag};

static FONT: &[u8] = include_bytes!("../../../app/ui/src/commonMain/composeResources/font/plex_sans.ttf");

struct Pen {
    path: PathBuilder,
    k: f32,
    x: f32,
    y: f32,
}

impl OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.path.move_to(self.x + x * self.k, self.y - y * self.k);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.path.line_to(self.x + x * self.k, self.y - y * self.k);
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.path.quad_to(self.x + a * self.k, self.y - b * self.k, self.x + x * self.k, self.y - y * self.k);
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.path.cubic_to(self.x + a * self.k, self.y - b * self.k, self.x + c * self.k, self.y - d * self.k, self.x + x * self.k, self.y - y * self.k);
    }
    fn close(&mut self) {
        self.path.close();
    }
}

/// the outline of a text, its baseline starting at x, y (pixels, y down), and its width
fn outline(s: &str, size: f32, x: f32, y: f32) -> (Option<tiny_skia::Path>, f32) {
    let mut face = Face::parse(FONT, 0).expect("the font of the screens");
    let _ = face.set_variation(Tag::from_bytes(b"wght"), 500.);
    let k = size / face.units_per_em() as f32;
    let mut pen = Pen { path: PathBuilder::new(), k, x, y };
    for c in s.chars() {
        if let Some(g) = face.glyph_index(c) {
            face.outline_glyph(g, &mut pen);
            pen.x += face.glyph_hor_advance(g).unwrap_or(0) as f32 * k;
        }
    }
    let w = pen.x - x;
    (pen.path.finish(), w)
}

/// a word lying on the ground, as a mask
pub struct Stamp {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    img: Pixmap,
}

const FINE: f32 = 14.; // pixels a millimeter

impl Stamp {
    fn new(s: &str, mm: f32, right: Option<f32>, center: Option<f32>, y: f32) -> Stamp {
        let (_, w) = outline(s, mm, 0., 0.);
        let x = right.map(|r| r - w).or(center.map(|c| c - w / 2.)).unwrap_or(0.);
        let (pw, ph) = (((w + 1.) * FINE).ceil(), (mm * 1.1 * FINE).ceil());
        let mut img = Pixmap::new(pw as u32, ph as u32).expect("a small picture");
        if let (Some(p), _) = outline(s, mm * FINE, 0.5 * FINE, mm * 0.85 * FINE) {
            img.fill_path(&p, &Paint { anti_alias: true, ..Paint::default() }, FillRule::Winding, Transform::identity(), None);
        }
        Stamp { x: x - 0.5, y, w: pw / FINE, h: ph / FINE, img }
    }
    /// how much ink there is at a place on the ground (0..1)
    pub fn at(&self, x: f32, y: f32) -> f32 {
        let (u, v) = ((x - self.x) * FINE - 0.5, (self.y + self.h - y) * FINE - 0.5);
        if u < 0. || v < 0. || u >= self.img.width() as f32 - 1. || v >= self.img.height() as f32 - 1. {
            return 0.;
        }
        let (i, j) = (u as usize, v as usize);
        let (fu, fv) = (u - i as f32, v - j as f32);
        let g = |i: usize, j: usize| self.img.data()[(j * self.img.width() as usize + i) * 4 + 3] as f32 / 255.;
        (g(i, j) * (1. - fu) + g(i + 1, j) * fu) * (1. - fv) + (g(i, j + 1) * (1. - fu) + g(i + 1, j + 1) * fu) * fv
    }
    pub fn near(&self, x: f32, y: f32, by: f32) -> bool {
        x > self.x - by && x < self.x + self.w + by && y > self.y - by && y < self.y + self.h + by
    }
}

pub fn edge_numbers(plate: [f32; 2], margin: f32) -> Vec<Stamp> {
    let size = (plate[0].max(plate[1]) * 0.030).clamp(4., 9.);
    let mut out = vec![];
    let steps = |len: f32| (0..=(len / 50.) as i32).map(|i| i * 50);
    for i in steps(plate[0]) {
        out.push(Stamp::new(&i.to_string(), size, None, Some(i as f32), -margin - 1.5 - size * 1.1));
    }
    for i in steps(plate[1]).filter(|i| *i > 0) {
        out.push(Stamp::new(&i.to_string(), size, Some(-margin - 2.5), None, i as f32 - size * 0.62));
    }
    out
}

/// three thin lines in the corner of the plate, or in the middle of the work plane
pub fn axes(spec: &Spec, cam: &Camera, colors: &[V; 3], out: &mut [u8]) {
    let size = tiny_skia::IntSize::from_wh(spec.width, spec.height).expect("checked");
    let Some(mut img) = tiny_skia::PixmapMut::from_bytes(out, size.width(), size.height()) else { return };
    let designing = spec.plate[0] <= 0.;
    let l = if designing { 0. } else { spec.plate[0].max(spec.plate[1]) * 0.09 };
    if l == 0. {
        return;
    }
    let o = cam.project(v(0., 0., 0.));
    for (dir, c, name) in [(v(1., 0., 0.), colors[0], "X"), (v(0., 1., 0.), colors[1], "Y"), (v(0., 0., 1.), colors[2], "Z")] {
        let e = cam.project(dir * l);
        let (dx, dy) = (e.0 - o.0, e.1 - o.1);
        if len2(dx, dy) < 4. {
            continue;
        }
        let mut paint = Paint { anti_alias: true, ..Paint::default() };
        let s = |x: f32| crate::color::to_srgb(x as f64);
        paint.set_color_rgba8(s(c.x), s(c.y), s(c.z), 255);
        let mut b = PathBuilder::new();
        b.move_to(o.0, o.1);
        b.line_to(e.0, e.1);
        if let Some(p) = b.finish() {
            img.stroke_path(&p, &paint, &Stroke { width: 1.5 * spec.density, ..Stroke::default() }, Transform::identity(), None);
        }
        let fs = 12. * spec.density;
        let (_, w) = outline(name, fs, 0., 0.);
        let n = len2(dx, dy);
        let (tx, ty) = (e.0 + dx / n * fs * 0.75, e.1 + dy / n * fs * 0.75);
        if let (Some(p), _) = outline(name, fs, tx - w / 2., ty + fs * 0.35) {
            img.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
        }
    }
}
